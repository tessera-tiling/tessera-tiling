// SPDX-License-Identifier: GPL-3.0-or-later
//! The facts the About and Debug panes state.

use super::*;

/// The backend the report names: its id, whether it is experimental, and the availability
/// code of every operation, as `tessera --debug-info` lists them.
pub(super) fn backend_facts(session: &App) -> tessera_ui::preferences::BackendFacts {
    use tessera_backend::{Availability, BackendOperation};
    let capabilities = session.backend.capabilities();
    tessera_ui::preferences::BackendFacts {
        id: session.backend.id().as_str().to_owned(),
        experimental: session.backend.support_tier().is_experimental(),
        capabilities: BackendOperation::ALL
            .into_iter()
            .map(|operation| {
                let code = match capabilities.availability(operation) {
                    Availability::Native => "native",
                    Availability::Degraded(_) => "degraded",
                    Availability::Unavailable => "unavailable",
                };
                (operation.as_str().to_owned(), code)
            })
            .chain(std::iter::once(
                tessera_ui::preferences::BackendFacts::mouse_resize_capability(
                    session.backend.reports_mouse_resize(),
                ),
            ))
            .chain(session.backend.native_drag_tiling().then(|| {
                (
                    tessera_ui::preferences::NATIVE_DRAG_TILING.to_owned(),
                    "native",
                )
            }))
            .collect(),
    }
}

/// App facts are cheap snapshots; host facts may run system tools.
pub(super) fn runtime_facts(session: &App) -> tessera_ui::preferences::DebugRuntimeFacts {
    let environment = &session.ui.environment;
    let display = environment
        .display
        .as_deref()
        .or(environment.wayland_display.as_deref());
    let facts = tessera_ui::preferences::DebugRuntimeFacts::new(
        display,
        environment.backend_facts().session_type,
        environment.desktop.as_deref(),
    );
    match crate::platform::SessionEnvironment::native_session() {
        Some((session_type, desktop)) => facts.or_session(session_type, desktop),
        None => facts,
    }
}

/// The environment the About pane states: the toolkit the session's UI
/// provider runs on (with its run-time version when it named one), the
/// desktop and session type, the window manager the backend observes, and the
/// language in use. A fact the session cannot report stays empty and the pane
/// says so; none is guessed.
pub(super) fn about_facts(session: &App) -> tessera_ui::preferences::AboutPaneModel {
    let environment = &session.ui.environment;
    let desktop = environment
        .desktop
        .as_deref()
        .and_then(tessera_ui::Desktop::named_by);
    let toolkit_version = session.ui.toolkit.clone().unwrap_or_default();
    let mut ui_provider = session.ui.toolkit.clone().unwrap_or_else(|| {
        session
            .ui
            .choice
            .as_ref()
            .map(|choice| choice.id.as_str().to_owned())
            .unwrap_or_default()
    });
    let mut session_kind = tessera_ui::preferences::SessionKind::desktop(
        environment.desktop.as_deref(),
        environment.backend_facts().session_type,
    );
    if let Some(desktop) = desktop
        && (desktop == tessera_ui::Desktop::Gnome
            || (desktop == tessera_ui::Desktop::Plasma
                && environment.backend_facts().session_type.is_some()))
    {
        ui_provider = desktop.about_provider(&ui_provider);
    }
    if let Some(desktop) = desktop
        && environment.backend_facts().session_type.is_some()
    {
        session_kind = tessera_ui::preferences::SessionKind::desktop(
            Some(desktop.about_name()),
            environment.backend_facts().session_type,
        );
    }
    if session_kind == tessera_ui::preferences::SessionKind::Unreported {
        session_kind = session.ui.native_session.clone();
    }
    tessera_ui::preferences::AboutPaneModel {
        ui_provider,
        toolkit_version,
        session: session_kind,
        // the open preferences window reads this snapshot every second.
        window_manager: match session.window_manager.as_str() {
            "" => tessera_ui::preferences::WindowManagerId::Unreported,
            "WindowServer" => tessera_ui::preferences::WindowManagerId::MacosWindowServer,
            "GNOME Shell" => tessera_ui::preferences::WindowManagerId::GnomeShell,
            "KWin" => tessera_ui::preferences::WindowManagerId::KWin,
            name => tessera_ui::preferences::WindowManagerId::Named(name.to_owned()),
        },
        // The session's own localizer: `language_name` would load the catalogs again, and the
        // open preferences window reads this snapshot every second.
        language: session.localizer().text("language-name"),
    }
}

/// The Linux desktop the session reported, when a preferences row names it; no other OS has
/// one, so the generic wording stands there even if the variable is set.
pub(super) fn session_desktop(session: &App) -> Option<tessera_ui::Desktop> {
    (session.platform == Some(tessera_ui::Platform::Linux))
        .then_some(session.ui.environment.desktop.as_deref())
        .flatten()
        .and_then(tessera_ui::Desktop::named_by)
}
