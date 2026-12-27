// SPDX-License-Identifier: GPL-3.0-or-later
//! Read-only inspection of the windows, applications and desktop environment.

use tessera_backend::inspection::{
    AppDebugInfo, EnvironmentDebugInfo, InspectionFacet, MonitorDebugInfo, RawInspectedWindow,
    RawInspectionSource, TitleVisibility, WindowDebugInfo,
};
use tessera_backend::{BackendError, BackendOperation, InspectionRequest, InspectionScope};
use tessera_core::inspection::group_apps;
use tessera_core::rules::WindowRuleSet;

use super::WindowsUser32Session;
use crate::client::Win32Client;

impl<C: Win32Client + 'static> RawInspectionSource for WindowsUser32Session<C> {
    /// Every window the client lists, titles untouched.
    ///
    /// The client only reports what Tessera manages (`eligibility`): tool windows, cloaked and
    /// shell windows never reach the session, so each listed window is managed and none can be
    /// reported as unmanaged.
    fn raw_windows(&self) -> Result<Vec<RawInspectedWindow>, BackendError> {
        let windows_raw = self
            .client
            .enum_windows()
            .map_err(|err| err.backend_error(BackendOperation::WindowEnumerate))?;
        let layout = self.desktop_layout()?;
        Ok(windows_raw
            .into_iter()
            .filter_map(|win| {
                // The same rule as the snapshot: an unreadable frame leaves the window out.
                let placed = Self::placed_for(&layout, &win)?;
                let frame = Self::frame_of(Some(placed), &win)?;
                let mut snapshot = tessera_core::observed::Window::new(
                    win.hwnd.to_window_id(),
                    // Core output ids are 32 bits: the low half of the stable monitor key, which
                    // a handle reassignment does not change.
                    tessera_core::OutputId::new(placed.output.raw() as u32),
                    self.active_workspace.get(),
                );
                snapshot.observed.frame = Some(frame);
                snapshot.observed.client = Some(frame);
                snapshot.observed.identity.instance = win.class_name.as_str().into();
                snapshot.observed.identity.class = win.class_name.as_str().into();
                snapshot.observed.minimized =
                    tessera_core::observed::Observed::Known(win.is_minimized);
                snapshot.observed.maximized =
                    tessera_core::observed::Observed::Known(win.is_maximized);
                // The client lists only windows the eligibility rule accepts: standard windows
                // with no modal or fixed-size fact of their own; the minimized fact is read.
                Some(RawInspectedWindow {
                    id: win.hwnd.raw(),
                    title: win.title,
                    application_class: win.class_name,
                    application_instance: String::new(),
                    frame,
                    frame_extents: None,
                    pid: Some(win.process_id),
                    snapshot,
                    kind: Some(tessera_core::rules::WindowKind::Standard),
                    traits: tessera_core::rules::WindowTraits {
                        off_screen: win.is_minimized,
                        ..tessera_core::rules::WindowTraits::default()
                    },
                })
            })
            .collect())
    }

    fn raw_environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        let layout = self.desktop_layout()?;
        let debug_monitors = layout
            .placed()
            .iter()
            .map(|p| {
                Ok(MonitorDebugInfo {
                    name: p.monitor.name.clone(),
                    primary: p.monitor.is_primary,
                    frame: p.logical_rect(p.monitor.monitor_rect)?,
                })
            })
            .collect::<Result<Vec<_>, BackendError>>()?;
        let active_window = self
            .client
            .get_foreground_window()
            .map_err(|err| err.backend_error(BackendOperation::WindowFocusRead))?
            .map(|hwnd| hwnd.raw());

        let workspaces = self.known_workspaces();
        // The contract counts desktops from zero; workspace ids start at one.
        let active = self.active_workspace.get();
        let current_desktop = workspaces
            .iter()
            .position(|workspace| *workspace == active)
            .map(|index| index as u32);
        Ok(EnvironmentDebugInfo {
            window_manager: self.client.composition_enabled().then(|| "DWM".to_owned()),
            current_desktop,
            desktop_count: workspaces.len() as u32,
            desktop_names: Self::workspace_names(&workspaces),
            details: Vec::new(),
            active_window,
            monitors: debug_monitors,
        })
    }
}

impl<C: Win32Client + 'static> InspectionFacet for WindowsUser32Session<C> {
    fn windows(
        &self,
        request: InspectionRequest,
        rules: &WindowRuleSet,
    ) -> Result<Vec<WindowDebugInfo>, BackendError> {
        self.evaluate_windows(request, rules)
    }

    fn apps(
        &self,
        scope: InspectionScope,
        rules: &WindowRuleSet,
    ) -> Result<Vec<AppDebugInfo>, BackendError> {
        let windows = self.evaluate_windows(
            InspectionRequest {
                scope,
                titles: TitleVisibility::Redacted,
            },
            rules,
        )?;
        Ok(group_apps(
            windows
                .iter()
                .map(|w| (w.id, w.app_name.as_str(), w.app_name.as_str())),
        ))
    }

    fn environment(&self) -> Result<EnvironmentDebugInfo, BackendError> {
        self.raw_environment()
    }
}
