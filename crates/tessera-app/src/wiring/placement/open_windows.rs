// SPDX-License-Identifier: GPL-3.0-or-later
//! The open windows the rule editors offer as targets, and the wording of a
//! backend error the editors show.

use crate::wiring::*;
use tessera_backend::{InspectionRequest, InspectionScope, REDACTED_TITLE, TitleVisibility};
use tessera_core::rules::WindowPlacementClass;
use tessera_core::text::WINDOW_LABEL_MAX_CHARS;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, PlacementState};

/// The backend could not report where the unobserved open windows are.
const LOG_OPEN_WINDOWS_SNAPSHOT_FAILED: &str = "log-warning-open-windows-snapshot-failed";

/// The open windows the rule editors offer as targets.
///
/// The list comes from the inspection facet, the source of `tessera debug
/// windows`, so a backend that cannot inspect answers
/// [`OpenWindows::Unsupported`] and a failed read answers
/// [`OpenWindows::Failed`]; neither looks like an empty desktop.
///
/// With `redact_titles` the facet applies `WindowDebugInfo::apply_redaction`,
/// as it does for `--redact-window-titles`; a redacted or empty title becomes
/// `None`, so it is neither shown nor copied into a rule. A window that
/// publishes neither class nor instance has no id a rule could name and is
/// left out. Tessera's own windows, the Preferences among them, are no rule
/// target and are left out too (`is_tessera_window`). The rest keep the
/// inspection order, and unmanaged windows (docks, dialogs, fixed-size
/// clients) are left out, as `debug windows` leaves them out by default.
///
/// A title is cut to its first [`WINDOW_LABEL_MAX_CHARS`] characters. The
/// prefix remains a valid pattern because title rules are unanchored.
///
/// The preferences window calls this each time a rule editor's picker opens;
/// [`preferences_model()`] never does, so no title lives in a snapshot.
pub fn open_windows_model(session: &App, redact_titles: bool) -> OpenWindows {
    let Ok(inspection) = session.backend.inspection() else {
        return OpenWindows::Unsupported;
    };
    match inspection.windows(
        InspectionRequest {
            scope: InspectionScope::ManagedOnly,
            titles: if redact_titles {
                TitleVisibility::Redacted
            } else {
                TitleVisibility::Visible
            },
        },
        &session.store.config.rule_set(),
    ) {
        Ok(windows) => {
            let windows: Vec<_> = windows
                .into_iter()
                .filter(|window| !window.app_name.is_empty() && !is_tessera_window(window))
                .collect();
            // Only a window the session has not observed needs the backend's
            // own word on where it is.
            let fresh = windows
                .iter()
                .any(|window| session.state().window(WindowId::new(window.id)).is_none())
                .then(|| match session.backend.snapshot_reusing_inventory() {
                    Ok(snapshot) => Some(snapshot),
                    Err(error) => {
                        tracing::warn!(
                            %error,
                            "{}",
                            session.localizer().text(LOG_OPEN_WINDOWS_SNAPSHOT_FAILED)
                        );
                        None
                    }
                })
                .flatten();
            OpenWindows::Listed(
                windows
                    .into_iter()
                    .map(|window| {
                        // What the session observed of this window: the area it is
                        // on, the size it measures and the names the application
                        // goes by (macOS: its localized name).
                        let known = session.state.window(WindowId::new(window.id));
                        let metadata = known
                            .is_none()
                            .then(|| {
                                session
                                    .backend
                                    .window_metadata(WindowId::new(window.id))
                                    .ok()
                                    .flatten()
                            })
                            .flatten();
                        let identity = known.map_or_else(
                            || {
                                metadata.as_ref().map_or_else(Default::default, |metadata| {
                                    metadata_identity(metadata, &session.backend)
                                })
                            },
                            |known| known.observed.identity.application_identity(),
                        );
                        OpenWindowRow {
                            identity,
                            app_name: known
                                .and_then(|known| {
                                    known
                                        .observed
                                        .identity
                                        .app_names
                                        .first()
                                        .map(|name| name.to_string())
                                })
                                .or_else(|| {
                                    metadata.as_ref().and_then(|meta| {
                                        meta.app_names.first().cloned().or_else(|| {
                                            session.backend.application_name_provider().and_then(
                                                |provider| {
                                                    provider.application_name(meta.pid, &meta.class)
                                                },
                                            )
                                        })
                                    })
                                }),
                            size: known.map(Window::client_size),
                            placement: placement_of(session, &window, fresh.as_ref()),
                            title: (!window.title.is_empty() && window.title != REDACTED_TITLE)
                                .then(|| capped_title(window.title)),
                            workspace: known.map(|known| {
                                session
                                    .state
                                    .effective_membership(known)
                                    .workspace_or(session.state.workspace)
                                    .raw()
                            }),
                            app: window.app_name,
                            instance: window.application_instance,
                        }
                    })
                    .collect(),
            )
        }
        Err(error) => OpenWindows::Failed(backend_error_text(&error, session.localizer())),
    }
}
pub(in crate::wiring) fn metadata_identity(
    metadata: &tessera_backend::WindowMetadata,
    backend: &tessera_backend::BackendSession,
) -> tessera_core::ApplicationIdentity {
    let identity = tessera_core::observed::WindowIdentity {
        class: std::sync::Arc::from(metadata.class.as_str()),
        executable: metadata
            .pid
            .and_then(|pid| backend.executable_name(pid))
            .map_or_else(std::sync::Arc::default, |name| {
                std::sync::Arc::from(name.as_str())
            }),
        class_field: backend.primary_identity_field(),
        ..Default::default()
    };
    identity.application_identity()
}

/// Where `window` is: the area (workspace), the output and whether it floats.
///
/// The core state the observation feeds answers first. A window the scan
/// finds before the observation has seen it is placed from what the backend
/// reports now (`fresh`: its snapshot) and from the scan itself (the output its
/// frame centre is in, `placement`), so the page lists it instead of
/// dropping it. Where neither names its area, the single area of a backend
/// with one (macOS, a one-workspace desktop) stands in; with several areas and
/// no word on the window the placement is `None`, because a guessed area
/// would let a move target the wrong one. `fresh` is `None` when that snapshot
/// could not be read; a window the state has not observed then has no
/// placement either, since its area would be a guess.
fn placement_of(
    session: &App,
    window: &tessera_backend::WindowDebugInfo,
    fresh: Option<&tessera_backend::Snapshot>,
) -> Option<tessera_ui::preferences::WindowPlacement> {
    let id = WindowId::new(window.id);
    if let Some(observed) = session.state().window(id) {
        return Some(tessera_ui::preferences::WindowPlacement {
            window: id,
            area: session
                .state()
                .effective_membership(observed)
                .workspace_or(session.state().workspace)
                .raw(),
            output: Some(observed.output().raw()),
            state: if observed.observed.fullscreen.is_known_true() {
                PlacementState::FullScreen
            } else if observed.is_floating() {
                PlacementState::Floating
            } else {
                PlacementState::Tiled
            },
            main_pane: is_main_pane(session.state(), id),
            sticky: session.state().effective_membership(observed).is_sticky(),
            scratchpad: session.state().scratchpad_window == Some(id),
            zoomed: session.state().zoomed_window == Some(id),
        });
    }
    let state = session.state();
    let info = fresh?.window(id);
    let area = match info {
        Some(info) => info.membership.workspace_or(state.workspace).raw(),
        None if state.workspace_count().unwrap_or(0) <= 1 => state.workspace.raw(),
        None => return None,
    };
    let center = tessera_core::geometry::Point::new(
        window
            .frame
            .x()
            .saturating_add_unsigned(window.frame.width() / 2),
        window
            .frame
            .y()
            .saturating_add_unsigned(window.frame.height() / 2),
    );
    let output =
        info.and_then(|info| info.output)
            .and_then(|backend| session.translator.output_id(backend))
            .or_else(|| {
                state.work_areas().iter().find_map(|(output, work_area)| {
                    work_area.contains_point(center).then_some(*output)
                })
            });
    Some(tessera_ui::preferences::WindowPlacement {
        output: output.map(|output| output.raw()),
        state: match window.placement {
            _ if info.is_some_and(|info| info.state.fullscreen.is_known_true())
                || window.fullscreen.is_known_true() =>
            {
                PlacementState::FullScreen
            }
            WindowPlacementClass::Tiled => PlacementState::Tiled,
            WindowPlacementClass::Fullscreen => PlacementState::FullScreen,
            _ => PlacementState::Floating,
        },
        ..tessera_ui::preferences::WindowPlacement::new(id, area)
    })
}

/// Whether `id` is tiled in a main pane of the active area: its layout has
/// one and the window is among the first `main_pane_count` tiled windows of
/// its output. A window of another area has no order the session keeps.
fn is_main_pane(state: &tessera_core::model::Session, id: WindowId) -> bool {
    let Some(window) = state.window(id) else {
        return false;
    };
    let output = window.output();
    let layout = state.output_layout(output).unwrap_or_default().layout;
    layout.is_paned()
        && state
            .tiled_window_ids(output)
            .iter()
            .take(state.output_options(output).main_pane_count)
            .any(|member| *member == id)
}

/// What a backend error says to the reader, in the session's language: why
/// the open windows could not be read, why a pick could not start or end, why
/// a picked window could not be read.
///
/// The kind of failure picks the sentence; its technical part (the request,
/// the property, the server's own words) goes in as placeables, so no English
/// error text of the backend reaches the reader as a sentence of its own.
pub(in crate::wiring) fn backend_error_text(error: &BackendError, localizer: &Localizer) -> String {
    let mut args = tessera_i18n::FluentArgs::new();
    let id = match error {
        BackendError::WindowGone { .. } => tessera_i18n::ids::UI_WINDOW_LIST_ERROR_WINDOW_GONE,
        BackendError::Protocol {
            operation, detail, ..
        } => {
            args.set("operation", operation.as_str());
            args.set("detail", detail.clone());
            tessera_i18n::ids::UI_WINDOW_LIST_ERROR_PROTOCOL
        }
        BackendError::Malformed { property, detail } => {
            args.set("property", property.clone());
            args.set("detail", detail.clone());
            tessera_i18n::ids::UI_WINDOW_LIST_ERROR_MALFORMED
        }
        BackendError::PermissionRequired { .. } => {
            crate::error::message_ids::TILING_NEEDS_PERMISSION
        }
        other => {
            args.set("detail", other.to_string());
            tessera_i18n::ids::UI_WINDOW_LIST_ERROR_OTHER
        }
    };
    localizer.text_with(id, &args)
}

/// Whether `window` is one of Tessera's own, which no rule should name.
///
/// The test is the process the client says owns the window (`_NET_WM_PID`,
/// which GTK sets on every toplevel it maps on X11): the Preferences window and
/// any other GTK window of this process carry its id. Window ids would also
/// work, but the backend-neutral UI does not know the X11 id of its windows,
/// and the pid comes through the inspection facet the list already reads. A
/// client that publishes no pid is never taken for Tessera.
pub(in crate::wiring) fn is_tessera_window(window: &tessera_backend::WindowDebugInfo) -> bool {
    window.pid == Some(std::process::id())
}

/// `title` cut to its first [`WINDOW_LABEL_MAX_CHARS`] characters.
fn capped_title(mut title: String) -> String {
    if let Some((end, _)) = title.char_indices().nth(WINDOW_LABEL_MAX_CHARS) {
        title.truncate(end);
    }

    title
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wiring::session_helpers::session_with_config;

    fn unobserved_window() -> tessera_backend::WindowDebugInfo {
        // An ordinary window the backend did not list: the core verdict for a standard
        // window on screen says it is managed and tiled.
        let verdict = tessera_core::rules::managed_verdict(
            tessera_core::rules::WindowKind::Standard,
            tessera_core::rules::WindowTraits::default(),
        );
        tessera_backend::WindowDebugInfo {
            id: 4242,
            title: String::new(),
            app_name: "calc".to_owned(),
            application_instance: "calc".to_owned(),
            frame: tessera_core::geometry::Rect::new(0, 0, 800, 600).unwrap(),
            frame_extents: None,
            is_managed: verdict.is_managed(),
            unmanaged_reason: verdict.unmanaged_reason(),
            placement: tessera_core::rules::WindowPlacementClass::Tiled,
            fullscreen: tessera_core::observed::Observed::Unknown(
                tessera_core::observed::Unobserved::Unread,
            ),
            pid: None,
        }
    }

    /// With one area the state's own stands in for a window the backend did
    /// not list; when the snapshot could not be read there is no word on the
    /// window at all, and a guessed area would let a move target the wrong one.
    #[test]
    fn a_failed_snapshot_leaves_an_unobserved_window_unplaced() {
        let (_dir, session) = session_with_config("");
        let window = unobserved_window();
        let snapshot = session.backend.snapshot().unwrap();
        assert!(
            placement_of(&session, &window, Some(&snapshot)).is_some(),
            "a readable snapshot without the window keeps the single-area stand-in"
        );
        assert_eq!(placement_of(&session, &window, None), None);
    }

    /// A window the OS shows in full screen holds no tile, and the page says so
    /// instead of counting it among the floating ones.
    #[test]
    fn an_observed_full_screen_window_is_placed_full_screen_not_floating() {
        let (_dir, mut session) = session_with_config("");
        let window = unobserved_window();
        let mut observed = tessera_core::Window::new(
            WindowId::new(window.id),
            tessera_core::OutputId::new(0),
            session.state().workspace,
        );
        observed.observed.fullscreen = tessera_core::observed::Observed::Known(true);
        session.state.windows.insert(observed.id(), observed);

        let placement =
            placement_of(&session, &window, None).expect("an observed window is placed");

        assert_eq!(placement.state, PlacementState::FullScreen);
    }

    #[rstest::rstest]
    #[case::tiling_disabled(false)]
    #[case::tiling_enabled(true)]
    fn off_space_fullscreen_is_preserved_in_areas(#[case] tiling_enabled: bool) {
        use tessera_backend::facets::WindowInfo;
        use tessera_core::observed::{Observed, WindowMembership};

        let (_dir, mut session) =
            session_with_config(&format!("tiling-enabled: {tiling_enabled}\n"));
        let mut window = unobserved_window();
        window.placement = WindowPlacementClass::OtherSpace;
        let id = WindowId::new(window.id);
        let workspace = session.state().workspace;
        let mut snapshot = session.backend.snapshot().unwrap();
        snapshot.windows.push(WindowInfo {
            window: id,
            frame: window.frame,
            client: window.frame,
            extents: None,
            state: tessera_backend::facets::WindowState {
                fullscreen: Observed::Known(true),
                off_space: Observed::Known(true),
                ..tessera_backend_test_support::ordinary()
            },
            membership: WindowMembership::One(workspace),
            output: None,
        });
        let untracked = placement_of(&session, &window, Some(&snapshot)).unwrap();

        let mut observed = Window::new(id, tessera_core::OutputId::new(0), workspace);
        observed.observed.fullscreen = Observed::Known(true);
        observed.observed.off_space = Observed::Known(true);
        session.state.windows.insert(id, observed);
        let tracked = placement_of(&session, &window, None).unwrap();

        assert_eq!(
            [untracked.state, tracked.state],
            [PlacementState::FullScreen; 2]
        );
    }

    /// A fullscreen window on another Space classifies as OtherSpace; when the
    /// fresh snapshot is silent about it, the inspection fact must still keep
    /// it out of the floating bucket: it is fullscreen, never Floating.
    #[test]
    fn off_space_fullscreen_with_silent_snapshot_is_fullscreen_not_floating() {
        let (_dir, session) = session_with_config("");
        let mut window = unobserved_window();
        window.placement = WindowPlacementClass::OtherSpace;
        window.fullscreen = tessera_core::observed::Observed::Known(true);
        let snapshot = session.backend.snapshot().unwrap();
        assert!(
            snapshot.window(WindowId::new(window.id)).is_none(),
            "the fresh snapshot is silent about the window"
        );
        let placement = placement_of(&session, &window, Some(&snapshot))
            .expect("single-area stand-in places the window");
        assert_eq!(placement.state, PlacementState::FullScreen);
    }
}
