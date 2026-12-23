// SPDX-License-Identifier: GPL-3.0-or-later
//! Tray menu projection.
//!
//! The session stays the source of truth; these functions only render its state
//! for the tray. A menu activation is an [`Input::Tray`] for
//! [`App::handle`].

use super::config_store::fault::Place;
use super::language::relocalize_tray;
use super::*;
use crate::extensions::Feature;
use tessera_backend::BackendOperation;
use tessera_core::geometry::LayoutPlace;
use tessera_ui::extension::FeatureGate;
use tessera_ui::extension::TrayContribution;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::tray::tray_menu_with;
use tessera_ui::tray::{TrayIcon, TrayLayoutPlace, TrayProfiles};

/// Snapshot of the session state the tray menu renders.
///
/// The session stays the source of truth; the tray only mirrors it.
pub fn tray_model(session: &App) -> TrayMenuModel {
    let state = session.state();
    let shortcuts = shortcut_pane(session);
    let mut menu = TrayMenuModel::new(
        state.policy.tiling_enabled,
        displayed_layout(session),
        session.config().layouts.clone(),
    )
    .with_toggle_shortcut(bound_shortcut(
        shortcuts.as_ref(),
        tessera_core::actions::ids::TOGGLE_TILING,
    ))
    .with_panel_shortcut(bound_shortcut(
        shortcuts.as_ref(),
        tessera_core::actions::ids::SHOW_SHORTCUTS,
    ))
    .with_reevaluate_shortcut(bound_shortcut(
        shortcuts.as_ref(),
        tessera_core::actions::ids::REEVALUATE_WINDOWS,
    ))
    .with_restore_shortcut(bound_shortcut(
        shortcuts.as_ref(),
        tessera_core::actions::ids::RESTORE_WINDOW_POSITIONS,
    ))
    .with_layout_shortcuts(layout_shortcuts(shortcuts.as_ref()))
    .with_permission_missing(crate::platform::permission_missing(session.backend.id()))
    .with_configuration(
        session
            .store
            .fault
            .as_ref()
            .map(|f| f.title(session.localizer(), Place::Tray)),
        session.store.stopped,
    )
    .with_custom_layouts(
        session.available_custom_layouts(),
        session
            .custom_layout_of(state.command_output())
            .map(|active| active.key.clone()),
        session.feature_gate(Feature::CUSTOM_LAYOUTS),
    )
    .with_layout_place(layout_place(session))
    .with_profiles(tray_profiles(session))
    .with_window_sessions(
        session.feature_gate(Feature::WINDOW_SESSIONS),
        session
            .window_session_facts()
            .map(|facts| {
                facts
                    .saved
                    .into_iter()
                    .map(|saved| saved.name.as_str().to_owned())
                    .collect()
            })
            .unwrap_or_default(),
    );
    menu.waiting_for_answer = session.first_question;
    if session.backend.capabilities().operations().is_empty() {
        menu.integration = session
            .ui
            .integration
            .as_ref()
            .map(|provider| provider.status());
    }
    menu
}

/// The context profiles the tray offers: none where they are not offered at all, inert without
/// Pro.
fn tray_profiles(session: &App) -> Option<TrayProfiles> {
    let locked = match session.feature_gate(Feature::CONTEXT_PROFILES) {
        FeatureGate::Available => false,
        FeatureGate::Locked => true,
        FeatureGate::Unsupported => return None,
    };
    let (profiles, _) = session.store.config.profiles();
    Some(TrayProfiles {
        names: profiles
            .iter()
            .map(|profile| profile.name.as_str().to_owned())
            .collect(),
        manual: session
            .manual_profile()
            .and(session.active_profile())
            .map(|name| name.as_str().to_owned()),
        locked,
    })
}

/// The icon and the menu tree of `model`, with the entries of `contributions`: what the tray
/// shows, built once and handed down.
pub fn tray_tree(
    model: &TrayMenuModel,
    contributions: &[Rc<dyn TrayContribution>],
) -> (TrayIcon, Tree) {
    (model.icon(), tray_menu_with(model, contributions))
}

/// The place the layout in force belongs to (policy in `tessera_core::geometry`).
fn layout_place(session: &App) -> Option<TrayLayoutPlace> {
    let state = session.state();
    let monitor = state
        .command_output()
        .and_then(|output| session.translator.output_names().get(&output));
    tessera_core::geometry::layout_place(
        session
            .backend
            .capabilities()
            .is_available(BackendOperation::WorkspaceEnumerate),
        state.workspace.raw(),
        session.translator.workspace_names(),
        monitor.map(String::as_str),
    )
    .map(|place| match place {
        LayoutPlace::Workspace { index, name } => TrayLayoutPlace::Workspace { index, name },
        LayoutPlace::Monitor(name) => TrayLayoutPlace::Monitor(name),
    })
}

/// One read of the configured shortcuts. A binding the pane cannot spell is
/// absent, so the menu shows no hint.
fn shortcut_pane(session: &App) -> Option<tessera_ui::preferences::ShortcutsPaneModel> {
    session
        .config()
        .bindings()
        .ok()
        .map(|bindings| tessera_ui::preferences::ShortcutsPaneModel::from_bindings(&bindings))
}

fn bound_shortcut(
    pane: Option<&tessera_ui::preferences::ShortcutsPaneModel>,
    id: &str,
) -> Option<tessera_ui::tray::TrayShortcut> {
    tessera_ui::tray::TrayShortcut::parse(pane?.command_accelerators.get(id)?)
}

/// Direct `select-<layout>-layout` hints. Cycle bindings are never read.
fn layout_shortcuts(
    pane: Option<&tessera_ui::preferences::ShortcutsPaneModel>,
) -> Vec<(
    tessera_core::layout::LayoutId,
    tessera_ui::tray::TrayShortcut,
)> {
    use tessera_core::actions::ids::{SELECT_LAYOUT_PREFIX, SELECT_LAYOUT_SUFFIX};
    use tessera_core::layout::LayoutId;

    LayoutId::ALL
        .into_iter()
        .filter_map(|layout| {
            let id = format!(
                "{SELECT_LAYOUT_PREFIX}{}{SELECT_LAYOUT_SUFFIX}",
                layout.key()
            );
            bound_shortcut(pane, &id).map(|shortcut| (layout, shortcut))
        })
        .collect()
}

/// The layout the menu shows as the active one.
///
/// The menu is a projection of what the user sees on the output they are
/// looking at. When the outputs choose their layout independently, the menu
/// marks the layout of the output an activation changes; the shared layout is
/// only the fallback for a session with no such output, and for the shared
/// arrangement itself.
///
/// Reading the layout changes nothing: the global layout stays as it is, and
/// a menu activation still selects the layout for that output.
pub(super) fn displayed_layout(session: &App) -> LayoutId {
    session
        .state()
        .effective(session.state().command_output())
        .layout()
}

const LOG_STARTUP_NO_WAKE_CHANNEL: &str = "log-warning-startup-no-wake-channel";

pub(super) struct TrayLoop {
    pub(super) waker: Option<crate::platform::LoopWaker>,
    /// Why there is no waker: the wake channel's creation error.
    pub(super) wake_error: Option<crate::runtime::wakeup::WakeUnavailable>,
    pub(super) wakes: Option<crate::platform::WakeReceiver>,
    pub(super) requests: std::sync::mpsc::Receiver<TrayAction>,
    pub(super) handle: Rc<RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>>>,
    pub(super) on_tray_action: tessera_ui::tray::TrayActionCallback,
}

/// Connects tray actions to the poll loop and starts the configured tray.
pub(super) fn start_tray_loop(
    application: &ApplicationHandle,
    session: &Rc<RefCell<App>>,
    locale: &'static str,
    channel: Result<
        (crate::platform::LoopWaker, crate::platform::WakeReceiver),
        crate::runtime::wakeup::WakeUnavailable,
    >,
) -> TrayLoop {
    let (waker, wakes, wake_error) = match channel {
        Ok((waker, wakes)) => (Some(waker), Some(wakes), None),
        Err(error) => {
            if !matches!(error, crate::runtime::wakeup::WakeUnavailable::Unsupported) {
                let text = Localizer::with_locale(locale).text(LOG_STARTUP_NO_WAKE_CHANNEL);
                tracing::warn!(%error, "{text}");
            }
            (None, None, Some(error))
        }
    };
    session.borrow_mut().shortcuts.panel_waker = waker.clone();
    if let Some(layout_waker) = waker.clone() {
        session
            .borrow_mut()
            .layouts
            .set_waker(Arc::new(move || layout_waker.wake()));
    }
    let (tray_actions, requests) = std::sync::mpsc::channel::<TrayAction>();
    let on_tray_action: tessera_ui::tray::TrayActionCallback = match waker.clone() {
        Some(waker) => Arc::new(crate::runtime::wakeup::waking_sender(tray_actions, waker)),
        None => {
            let tray_actions = std::sync::Mutex::new(tray_actions);
            Arc::new(move |action| {
                if let Ok(sender) = tray_actions.lock() {
                    let _ = sender.send(action);
                }
            })
        }
    };
    let handle = spawn_tray(application, session, locale, on_tray_action.clone());
    TrayLoop {
        waker,
        wake_error,
        wakes,
        requests,
        handle,
        on_tray_action,
    }
}

/// Mirrors each poll-loop tray menu into the active platform tray; a refusal is reported
/// in the language in force.
pub(super) fn tray_mirror(
    tray_handle: &Rc<RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>>>,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
    session: &Rc<RefCell<App>>,
) -> impl Fn(TrayIcon, Tree) + 'static {
    let tray_handle = Rc::clone(tray_handle);
    let active_locale = Rc::clone(active_locale);
    let session = Rc::clone(session);
    move |icon, tree| {
        let slot = tray_handle.borrow();
        let Some(handle) = slot.as_ref() else {
            return;
        };
        let drawn = session.borrow().drawn();
        if let Err(error) = handle.update(icon, &tree, &drawn) {
            report_tray_failure(&error, &Localizer::with_locale(active_locale.get()));
        }
    }
}

/// Says a tray operation the host refused. The tray is decorative: the
/// session keeps tiling, and the failure is reported once, in the language of
/// `localizer`, with the id the catalogs carry.
pub(super) fn report_tray_failure(error: &tessera_ui::tray::TrayError, localizer: &Localizer) {
    let error = AppError::tray(error);
    tracing::warn!(code = %error.message_id(), "{}", error.render(localizer));
}

/// Whether the configuration asks for the tray icon to be hidden.
fn hide_icon(session: &App) -> bool {
    session
        .config()
        .preferences()
        .is_ok_and(|p| p.hide_menu_bar_icon)
}

/// Spawns the tray `application` creates, in `locale`. A session without a tray host, or a
/// missing StatusNotifierWatcher, must not stop tiling: the controller runs without one.
fn build_tray(
    application: &ApplicationHandle,
    session: &mut App,
    locale: &'static str,
    on_tray_action: tessera_ui::tray::TrayActionCallback,
) -> Option<Box<dyn tessera_ui::tray::TrayHandle>> {
    let localizer = Arc::new(Localizer::with_locale(locale));
    let (icon, tree) = tray_tree(&tray_model(session), session.extensions().tray());
    let drawn = session.drawn();
    let result = application
        .tray()
        .create_tray(icon, &tree, localizer, on_tray_action, drawn);
    finish_tray_spawn(session, locale, result)
}

fn finish_tray_spawn(
    session: &mut App,
    locale: &'static str,
    result: Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError>,
) -> Option<Box<dyn tessera_ui::tray::TrayHandle>> {
    match result {
        Ok(handle) => {
            session.tray_availability = tessera_ui::tray::TrayAvailability::Available;
            Some(handle)
        }
        Err(error) => {
            let text = Localizer::with_locale(locale).text(crate::message_ids::TRAY_UNAVAILABLE);
            tracing::warn!(%error, "{text}");
            session.tray_availability =
                tessera_ui::tray::TrayAvailability::Unavailable { reason: error };
            None
        }
    }
}

/// Follows the hide-menu-bar-icon preference at runtime: shuts the tray down
/// (removing the panel item) when it became hidden, and spawns it again, in the
/// language in force, when it became visible. A spawn that failed is not retried
/// until the preference goes hidden → visible again: retrying on every poll
/// tick would repeat blocking D-Bus round trips and warnings. Cheap when
/// nothing changed.
pub fn tray_visibility(
    application: &ApplicationHandle,
    session: &Rc<RefCell<App>>,
    tray_handle: &Rc<RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>>>,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
    on_tray_action: tessera_ui::tray::TrayActionCallback,
) -> impl FnMut() + 'static {
    let application = application.clone();
    tray_visibility_with(
        session,
        tray_handle,
        active_locale,
        on_tray_action,
        move |session, locale, on_tray_action| {
            build_tray(&application, session, locale, on_tray_action)
        },
    )
}

fn tray_visibility_with(
    session: &Rc<RefCell<App>>,
    tray_handle: &Rc<RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>>>,
    active_locale: &Rc<std::cell::Cell<&'static str>>,
    on_tray_action: tessera_ui::tray::TrayActionCallback,
    build: impl Fn(
        &mut App,
        &'static str,
        tessera_ui::tray::TrayActionCallback,
    ) -> Option<Box<dyn tessera_ui::tray::TrayHandle>>
    + 'static,
) -> impl FnMut() + 'static {
    let (session, tray_handle, active_locale) = (
        Rc::clone(session),
        Rc::clone(tray_handle),
        Rc::clone(active_locale),
    );
    // Startup already attempted a spawn for the preference as it stands now.
    let mut was_hidden = hide_icon(&session.borrow());
    move || {
        let hidden = hide_icon(&session.borrow());
        let became_visible = was_hidden && !hidden;
        was_hidden = hidden;
        let mut slot = tray_handle.borrow_mut();
        if hidden {
            if let Some(handle) = slot.take()
                && let Err(error) = handle.shutdown()
            {
                report_tray_failure(&error, &Localizer::with_locale(active_locale.get()));
            }
        } else if became_visible && slot.is_none() {
            *slot = build(
                &mut session.borrow_mut(),
                active_locale.get(),
                on_tray_action.clone(),
            );
        }
    }
}

/// Spawns the tray `application` creates in `locale`, unless the configuration hides it, and
/// has it follow a runtime language switch.
pub fn spawn_tray(
    application: &ApplicationHandle,
    session: &Rc<RefCell<App>>,
    locale: &'static str,
    on_tray_action: tessera_ui::tray::TrayActionCallback,
) -> Rc<RefCell<Option<Box<dyn tessera_ui::tray::TrayHandle>>>> {
    let tray_handle = Rc::new(RefCell::new(if hide_icon(&session.borrow()) {
        None
    } else {
        build_tray(
            application,
            &mut session.borrow_mut(),
            locale,
            on_tray_action,
        )
    }));

    // `app.set-language`: the tray was built in the starting language, so
    // it is handed the new one too.
    crate::connect_language_changed({
        let tray_handle = Rc::clone(&tray_handle);
        move |new_localizer| relocalize_tray(&tray_handle, new_localizer.locale())
    });
    tray_handle
}

#[cfg(test)]
mod tests;
