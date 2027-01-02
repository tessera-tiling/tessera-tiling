// SPDX-License-Identifier: GPL-3.0-or-later
//! The window inventory: one snapshot of windows, outputs and virtual desktops.

use std::collections::{HashMap, HashSet};

use tessera_backend::facets::{
    FrameExtents, Snapshot, WindowFacts, WindowInfo, WindowMetadata, WindowState,
};
use tessera_backend::{BackendError, BackendOperation};
use tessera_core::geometry::Edges;
use tessera_core::observed::{Observed, ParentRelation, Unobserved, WindowMembership};

use super::WindowsUser32Session;
use super::desktops::active_desktop;
use super::geometry::output_info;
use crate::client::Win32Client;
use crate::types::{
    DesktopGuid, DesktopLayout, Hwnd, Win32WindowRecord, disambiguate_monitor_keys,
};

impl<C: Win32Client + 'static> WindowsUser32Session<C> {
    pub(super) fn read_snapshot(&self) -> Result<Snapshot, BackendError> {
        let windows_raw = self
            .client
            .enum_windows()
            .map_err(|err| err.backend_error(BackendOperation::WindowEnumerate))?;

        let monitors_raw = self.cached_or_enum_monitors()?;
        let monitor_id_map = disambiguate_monitor_keys(&monitors_raw);
        let layout = DesktopLayout::new(&monitors_raw)?;
        let outputs = layout.placed().iter().map(output_info).collect::<Vec<_>>();

        // Windows of the other virtual desktops are cloaked, so not enumerated: the foreground
        // window (or any listed one that names a desktop) says which desktop the user is on.
        let foreground = self.client.get_foreground_window().ok().flatten();
        let active = active_desktop(foreground, &windows_raw).map_or_else(
            || self.active_workspace.get(),
            |guid| self.get_or_register_desktop(guid),
        );
        self.active_workspace.set(active);

        // Every desktop with a window, the cloaked ones of the other desktops included; when the
        // system cannot say, no desktop is dropped.
        let desktops = self
            .client
            .window_desktops()
            .ok()
            .filter(|rows| rows.iter().all(|(_, desktop)| desktop.known().is_some()));
        let mut elsewhere = desktops.as_ref().map(|rows| {
            rows.iter()
                .map(|(h, _)| h.to_window_id())
                .collect::<Vec<_>>()
        });
        let live = desktops.map(|other| {
            let mut live: HashSet<DesktopGuid> = other
                .into_iter()
                .filter_map(|(_, d)| d.known().copied().flatten())
                .collect();
            live.extend(
                windows_raw
                    .iter()
                    .filter_map(|win| win.desktop_id.known().copied().flatten()),
            );
            live
        });

        self.prune_fullscreen(&windows_raw.iter().map(|win| win.hwnd).collect::<Vec<_>>());

        let mut windows = Vec::new();
        let mut metadata_map = HashMap::new();

        for win in windows_raw {
            if !win.is_visible {
                continue;
            }
            let window_id = win.hwnd.to_window_id();
            let placed = Self::placed_for(&layout, &win);
            // A window whose frame cannot be read is left out, never given a placeholder frame.
            let Some(rect) = Self::frame_of(placed, &win) else {
                if let Some(ids) = &mut elsewhere {
                    ids.push(window_id);
                }
                continue;
            };
            let native = self.client.window_metadata(win.hwnd);
            let client_rect = native
                .client_rect
                .and_then(|client| placed?.logical_rect(client).ok());
            let extents = client_rect.map(|client| {
                let margins = Edges::from(rect).margins_beyond(Edges::from(client));
                FrameExtents::new(margins.left, margins.right, margins.top, margins.bottom)
            });
            // A pinned window shows on every desktop: `All`, and `sticky`.
            let sticky = sticky_of(win.desktop_id);
            let listed = win
                .desktop_id
                .known()
                .copied()
                .flatten()
                .map(|guid| self.get_or_register_desktop(guid));
            let membership =
                WindowMembership::from_native(Observed::Known(listed.as_slice()), sticky);
            let fullscreen = self.read_fullscreen(
                win.hwnd,
                win.window_rect,
                placed.map(|p| p.monitor.monitor_rect),
            );
            let state = window_state(win.is_minimized, win.is_maximized, fullscreen, sticky);
            let info = WindowInfo {
                window: window_id,
                frame: rect,
                client: client_rect.unwrap_or(rect),
                extents,
                state,
                membership,
                output: monitor_id_map.get(&win.monitor_id).copied(),
            };

            let meta = metadata_of(&win, native);

            metadata_map.insert(window_id, meta);
            windows.push(info);
        }

        *self.metadata_cache.borrow_mut() = metadata_map;

        // No display at all is an error: a stand-in desktop would read like a monitor.
        let screen_rect = layout
            .placed()
            .iter()
            .find(|p| p.monitor.is_primary)
            .or_else(|| layout.placed().first())
            .ok_or_else(|| BackendError::malformed("screen", "the system reports no display"))?
            .logical_frame()?;

        let active_window = foreground.map(Hwnd::to_window_id);

        if let Some(live) = live {
            self.retain_desktops(&live, active);
        }
        let workspaces = self.known_workspaces();

        let mut snapshot = Snapshot {
            screen: screen_rect,
            active_window,
            windows,
            workspace: active,
            elsewhere: tessera_core::observed::Observed::Known(Vec::new()),
            workspace_names: Self::workspace_names(&workspaces),
            workspace_keys: self.workspace_keys(),
            workspaces,
            outputs,
        };

        // A window that hides or shows again between the two lists can be in neither of them, and
        // one that a program hides is in none. The system has a rectangle for it until it closes.
        let mut open = self.open.borrow_mut();
        if let Some(ids) = &mut elsewhere {
            for &id in open.iter() {
                let already_accounted = snapshot.window(id).is_some() || ids.contains(&id);
                let rectangle_readable = !already_accounted
                    && self
                        .client
                        .get_window_rect(Hwnd::from_window_id(id))
                        .is_ok();
                if tessera_backend::events::retention::should_keep_open_window(
                    already_accounted,
                    rectangle_readable,
                ) {
                    ids.push(id);
                }
            }
        }
        snapshot.set_elsewhere(elsewhere);
        if let Some(ids) = snapshot.elsewhere.known() {
            *open = ids.iter().copied().collect();
        }
        open.extend(snapshot.windows.iter().map(|info| info.window));
        // The inventory is whole again: the app waits for this after an invalidation.
        self.pipeline.snapshot_read();
        Ok(snapshot)
    }
}

/// The desktop pinning rule shared by the snapshot and state events: no desktop GUID means
/// pinned (sticky), a GUID means not sticky, an unread desktop stays unread.
pub(super) fn sticky_of(desktop: Observed<Option<DesktopGuid>>) -> Observed<bool> {
    match desktop {
        Observed::Known(guid) => Observed::Known(guid.is_none()),
        Observed::Unknown(why) => Observed::Unknown(why),
    }
}

/// The one construction of a window's state, for the snapshot and the state events: its show
/// state, its fullscreen read and its desktop pinning. The adapter reads no modal flag and no
/// resize border, and off-desktop windows are cloaked out of the inventory instead of being
/// reported off-space.
pub(super) fn window_state(
    iconic: bool,
    maximized: bool,
    fullscreen: Observed<bool>,
    sticky: Observed<bool>,
) -> WindowState {
    WindowState::observed(WindowFacts {
        iconic: Observed::Known(iconic),
        fullscreen,
        maximized: Observed::Known(maximized),
        modal: Observed::Unknown(Unobserved::Unsupported),
        sticky,
        off_space: Observed::Unknown(Unobserved::Unsupported),
        fixed_size: Observed::Unknown(Unobserved::Unsupported),
    })
}

/// What the rule editor reads of a window.
pub(super) fn metadata_of(
    win: &Win32WindowRecord,
    native: crate::types::Win32WindowMetadata,
) -> WindowMetadata {
    WindowMetadata {
        title: win.title.clone(),
        instance: win.class_name.clone(),
        class: win.class_name.clone(),
        // `GW_OWNER`: an owned window is transient for its owner; no owner reads as standalone.
        parent: native
            .transient_for
            .map_or(ParentRelation::KnownNone, |owner| {
                ParentRelation::Parent(owner.to_window_id())
            }),
        window_types: native.window_type.into_iter().collect(),
        accepts_input: native.accepts_input,
        minimum_size: native.minimum_size,
        maximum_size: native.maximum_size,
        app_names: Vec::new(),
        pid: (win.process_id != 0).then_some(win.process_id),
        own_process: Observed::Unknown(tessera_core::observed::Unobserved::Unread),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::{DesktopGuid, Hwnd, RawRect, Win32WindowMetadata};
    use tessera_backend::facets::{MaximumClientSize, MinimumClientSize, WindowType};

    #[test]
    fn metadata_uses_the_native_window_facts() {
        let win = Win32WindowRecord {
            hwnd: Hwnd::new(1),
            title: "Dialog".into(),
            class_name: "DialogClass".into(),
            process_id: 7,
            is_visible: true,
            is_minimized: false,
            is_maximized: false,
            window_rect: RawRect::new(0, 0, 100, 100),
            extended_frame_bounds: RawRect::new(0, 0, 100, 100),
            desktop_id: Observed::Known(Some(DesktopGuid::new([1; 16]))),
            monitor_id: 1,
        };
        let metadata = metadata_of(
            &win,
            Win32WindowMetadata {
                client_rect: None,
                transient_for: Some(Hwnd::new(2)),
                window_type: Some(WindowType::Dialog),
                accepts_input: Some(false),
                minimum_size: Some(MinimumClientSize {
                    width: 240,
                    height: 120,
                }),
                maximum_size: Some(MaximumClientSize {
                    width: 525,
                    height: 0,
                }),
            },
        );

        assert_eq!(
            metadata.parent,
            ParentRelation::Parent(Hwnd::new(2).to_window_id())
        );
        assert_eq!(metadata.window_types, [WindowType::Dialog]);
        assert_eq!(metadata.accepts_input, Some(false));
        assert_eq!(metadata.pid, Some(7));
        assert_eq!(
            metadata.minimum_size,
            Some(MinimumClientSize {
                width: 240,
                height: 120,
            })
        );
        assert_eq!(
            metadata.maximum_size,
            Some(MaximumClientSize {
                width: 525,
                height: 0,
            })
        );
    }
}
