// SPDX-License-Identifier: GPL-3.0-or-later
//! Contract checks every platform provider must pass, shared by the crates
//! that implement the provider traits (`test-support` feature, never in a
//! release build). Each function panics with a message naming the broken rule;
//! the provider's own test supplies the instance and, where the contract needs
//! one, the host-side effect (a menu click, the delivered messages).
//!
//! The rules are the ones the traits document: an unsupported capability is an
//! explicit typed error and never a silent success; an action fired by the host
//! reaches the sink the provider was spawned with; every error renders through
//! the catalog.

mod problems;
pub use problems::problem_trees;
mod accent;
mod announcements;
mod badge;
pub use badge::{BadgeDrawn, assert_badge_is_core};
mod chord;
mod cycle_rows;
mod disabled_reason;
pub mod guide;
pub mod hud;
mod invariants;
mod keyboard;
mod navigation;
mod peers;
mod reorder_hint;
mod rows;
mod sweep;
mod undo;
mod window;
pub use accent::{
    RealizedAccent, assert_accent_ceiling, assert_accent_paint, assert_accent_refresh_conforms,
};
pub use announcements::RecordedAnnouncements;
pub use chord::{NativeRecorder, RECORDED_PRESSES, RecorderOutcome, assert_recorder_follows_core};
pub use cycle_rows::{RealizedCycleRow, assert_cycle_rows_conform};
pub use disabled_reason::{ReasonRow, ReasonStep, ShownReason, assert_disabled_reason_conforms};
pub use guide::{check_guide_dump, guide_dump};
pub use hud::{
    DrawnBadge, ManualTimers, RealizedHud, assert_hud_conforms, assert_hud_plays_timeline,
};
pub use invariants::{
    LayoutInvariant, LayoutViolation, assert_layout_invariants, layout_violations,
};
pub use keyboard::{AccessibleFacts, NativeKeyboard, assert_keyboard_conforms};
pub use navigation::{RealizedNavRow, assert_navigation_rows_match, assert_only_selected};
pub use peers::{
    CONFORMANCE_COLOR, PeerFacts, PeerInventory, ProvidedNode, Realized, assert_names_follow_tree,
    assert_peers_conform, assert_preferences_window_policy, assert_probe_follows,
    assert_provider_repeats_no_core_value, assert_tolerance_ratchet, broken_configuration_tree,
    contributed_page_tree, control_and_rule_form_tree, drawn_violations, draws_drawn_values,
    integration_page_tree, layout_suggestion_page_tree, node_draws_drawn_values, peer_violations,
    realized_from_inventory, unchanged_by_probe,
};
pub use reorder_hint::assert_reorder_hint_keycaps;
pub use rows::{
    BuiltAnchors, PreferenceRow, RowAction, RowInput, RowOutcome, anchors_match,
    operate_through_state, page_conditions, preference_rows, preference_rows_cover_the_sections,
    preference_rows_dispatch, provider_rows_conform, searchable_anchors, section_control_ids,
    state_built_anchors,
};
pub use sweep::{
    SWEPT_SCHEMES, SWEPT_WIDTHS, SessionState, SweptPage, Transition, assert_patched_equals_fresh,
    dump_swept_page, node_dump, order_violations, patched_violations, sweep, swept_session,
    transitions, welcome_sweep, welcome_window_tree,
};
pub use undo::assert_undo_conforms;
pub use window::{
    ReferenceHost, WindowHarness, assert_tiling_search_hits_header, assert_window_conforms,
};

use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use crate::application::{
    ActionBus, AppLifecycle, HudHost, PreferencesHost, Timers, TrayHost, UiApplicationHold,
    UiRuntimeError,
};
use crate::autostart::{AutostartError, AutostartProvider, AutostartState};
use crate::hud::HudNotice;
use crate::notification::{NotificationError, NotificationStrategy};
use crate::preferences::{OpenWindows, WindowPicker};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::tray::tray_menu;
use crate::tray::{
    TrayAction, TrayActionCallback, TrayError, TrayIcon, TrayMenuModel, TrayProvider,
};
use crate::{ChangeFailure, HudSurface, PreferencesChange, PreferencesModel};

/// `text` of an error in every shipped locale names the catalog message, not
/// the bare id (a missing key renders as its id).
fn assert_localized(id: tessera_i18n::Message, render: impl Fn(&Localizer) -> String) {
    for locale in tessera_i18n::shipped_locales() {
        let text = render(&Localizer::with_locale(locale));
        assert!(
            !text.is_empty() && text != id.as_str(),
            "{} is not translated in {locale}: {text:?}",
            id.as_str()
        );
    }
}

/// A supported, stateful autostart provider: enable and disable verify their
/// readback, repeat idempotently and agree with `state`.
pub fn autostart_round_trip(provider: &dyn AutostartProvider) {
    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
    assert_eq!(provider.state(), AutostartState::Disabled);
    assert_eq!(provider.is_enabled(), Ok(false));

    assert_eq!(provider.try_enable(), Ok(AutostartState::Enabled));
    assert_eq!(provider.try_enable(), Ok(AutostartState::Enabled));
    assert_eq!(provider.state(), AutostartState::Enabled);
    assert_eq!(provider.is_enabled(), Ok(true));

    assert_eq!(provider.try_toggle(), Ok(AutostartState::Disabled));
    assert_eq!(provider.try_disable(), Ok(AutostartState::Disabled));
    assert_eq!(provider.state(), AutostartState::Disabled);
}

/// An autostart provider that cannot work here: every operation says so with
/// `Unsupported(platform)`; none reports `Enabled`.
pub fn autostart_unsupported(provider: &dyn AutostartProvider, platform: &str) {
    let unsupported = |error: &AutostartError| {
        assert!(
            matches!(error, AutostartError::Unsupported(name) if *name == platform),
            "expected Unsupported({platform}), got {error:?}"
        );
        assert_localized(error.message_id(), |localizer| error.text(localizer));
    };
    let AutostartState::Unavailable { reason } = provider.state() else {
        panic!("state must be Unavailable");
    };
    unsupported(&reason);
    unsupported(&provider.try_enable().expect_err("enable must fail"));
    unsupported(&provider.try_disable().expect_err("disable must fail"));
    assert!(provider.is_enabled().is_err());
}

/// The icon and menu tree of a tray with `model`.
fn tray_of(model: &TrayMenuModel) -> (TrayIcon, crate::toolkit::component::Tree) {
    (model.icon(), tray_menu(model))
}

fn tray_model() -> TrayMenuModel {
    TrayMenuModel::new(true, LayoutId::Tall, vec![LayoutId::Tall, LayoutId::Wide])
}

/// A tray provider that works here: spawn, update, relocalize and shut down
/// without error. When the host can fire a menu action (`fire`), the action
/// reaches the callback `spawn` received, and only after the host fired it.
pub fn tray_lifecycle(provider: &dyn TrayProvider, fire: Option<&dyn Fn(TrayAction)>) {
    let received = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&received);
    let callback: TrayActionCallback = Arc::new(move |action| sink.lock().unwrap().push(action));
    let (icon, tree) = tray_of(&TrayMenuModel::new(
        false,
        LayoutId::Wide,
        vec![LayoutId::Tall, LayoutId::Wide],
    ));
    let handle = provider
        .spawn(
            icon,
            &tree,
            &DrawnValues::DEFAULT,
            Arc::new(Localizer::with_locale("en")),
            callback,
        )
        .expect("a supported tray spawns");
    handle
        .update(icon, &tree, &DrawnValues::DEFAULT)
        .expect("a working tray publishes its menu");
    handle
        .set_localizer(Arc::new(Localizer::with_locale("pt-BR")))
        .expect("a working tray publishes its labels");
    assert!(
        received.lock().unwrap().is_empty(),
        "no action before the host fires one"
    );
    if let Some(fire) = fire {
        fire(TrayAction::ToggleTiling);
        assert_eq!(*received.lock().unwrap(), [TrayAction::ToggleTiling]);
    }
    handle.shutdown().expect("a working tray leaves the panel");
}

/// A tray provider that cannot work here: `spawn` fails with a typed, localized
/// error instead of returning a handle for a tray nobody can see.
pub fn tray_refuses(provider: &dyn TrayProvider) -> TrayError {
    let callback: TrayActionCallback = Arc::new(|_| {});
    let (icon, tree) = tray_of(&tray_model());
    let Err(error) = provider.spawn(
        icon,
        &tree,
        &DrawnValues::DEFAULT,
        Arc::new(Localizer::with_locale("en")),
        callback,
    ) else {
        panic!("an unavailable tray must not spawn");
    };
    assert_localized(error.message_id(), |localizer| error.text(localizer));
    error
}

/// A notification strategy that works here: the message is delivered, reported
/// as delivered, and `delivered` (the host's record) holds it.
pub fn notification_delivers(
    strategy: &dyn NotificationStrategy,
    delivered: &dyn Fn() -> Vec<(String, String)>,
) {
    assert_eq!(
        strategy.try_deliver("Tessera", &HudNotice::from(String::from("one"))),
        Ok(())
    );
    assert_eq!(
        strategy.try_deliver("Tessera", &HudNotice::from(String::from("two"))),
        Ok(())
    );
    assert_eq!(
        delivered(),
        [("Tessera", "one"), ("Tessera", "two")].map(|(title, body)| (title.into(), body.into())),
    );
}

/// A notification strategy that cannot deliver: `try_deliver` returns the typed,
/// localized reason (so the notifier falls back to the HUD).
pub fn notification_refuses(strategy: &dyn NotificationStrategy) -> NotificationError {
    let error = strategy
        .try_deliver("Tessera", &HudNotice::from(String::from("lost")))
        .expect_err("an undeliverable notification must not succeed");
    assert_localized(error.message_id(), |localizer| error.text(localizer));
    error
}

/// A runtime adapter's failure drain: each failure renders in every shipped
/// locale and names its OS detail, and a second drain finds nothing.
pub fn runtime_failures_drain(adapter: &dyn AppLifecycle) {
    for failure in adapter.take_failures() {
        assert_localized(failure.message_id, |localizer| failure.text(localizer));
        for locale in tessera_i18n::shipped_locales() {
            let text = failure.text(&Localizer::with_locale(locale));
            assert!(text.contains(&failure.reason), "{locale}: {text:?}");
        }
    }
    assert!(adapter.take_failures().is_empty(), "a drain is final");
}

/// A runtime that does nothing: no actions, no timers (`once_after` runs its
/// callback at once), a HUD that shows nothing. The fake a provider-registry
/// or composition test hands to `ApplicationHandle::from_runtime` when only
/// the handle matters. It serves no clipboard: a runtime built from it copies
/// nothing and reports the typed failure.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoopRuntime;

struct NoopHold;
impl UiApplicationHold for NoopHold {}

struct NoopHud;
impl HudSurface for NoopHud {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    fn show(&self, _tree: &crate::toolkit::component::Tree) {}
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> crate::hud::HudPlacement {
        crate::hud::HudPlacement::Surface
    }
}

impl AppLifecycle for NoopRuntime {
    fn application_id(&self) -> Option<String> {
        Some(crate::APPLICATION_ID.to_owned())
    }
    fn register(&self) -> Result<(), UiRuntimeError> {
        Ok(())
    }
    fn is_remote(&self) -> bool {
        false
    }
    fn activate(&self) {}
    fn connect_activate(&self, _callback: Rc<dyn Fn()>) {}
    fn hold(&self) -> Box<dyn UiApplicationHold> {
        Box::new(NoopHold)
    }
    fn run(&self, _args: &[&str]) -> u8 {
        0
    }
    fn quit(&self) {}
}

impl ActionBus for NoopRuntime {
    fn activate_action(&self, _name: &str) {}
    fn add_action(&self, _name: &str, _callback: Rc<dyn Fn()>) {}
    fn has_action(&self, _name: &str) -> bool {
        false
    }
}

impl Timers for NoopRuntime {
    fn every(&self, _interval: Duration, _callback: Box<dyn FnMut() -> bool>) {}
    fn register_wake(
        &self,
        _callback: Box<dyn FnMut() -> bool>,
    ) -> Result<(crate::WakeRegistration, crate::WakeTrigger), UiRuntimeError> {
        Err(UiRuntimeError::Unsupported)
    }
    fn once_after(&self, _delay: Duration, callback: Box<dyn FnOnce()>) {
        callback();
    }
}

impl HudHost for NoopRuntime {
    fn create_hud(
        &self,
        _timeout: Duration,
        _localizer: std::sync::Arc<tessera_i18n::Localizer>,
        _drawn: DrawnValues,
    ) -> Box<dyn HudSurface> {
        Box::new(NoopHud)
    }
}

impl PreferencesHost for NoopRuntime {
    fn configure_preferences(
        &self,
        _model: PreferencesModel,
        _snapshot: Rc<dyn Fn() -> PreferencesModel>,
        _open_windows: Rc<dyn Fn() -> OpenWindows>,
        _click_picker: Option<Rc<dyn WindowPicker>>,
        _on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    ) {
    }
}

impl TrayHost for NoopRuntime {
    fn create_tray(
        &self,
        icon: TrayIcon,
        tree: &crate::toolkit::component::Tree,
        localizer: Arc<Localizer>,
        on_action: TrayActionCallback,
        _drawn: DrawnValues,
    ) -> Result<Box<dyn crate::tray::TrayHandle>, TrayError> {
        crate::tray::UnsupportedTrayProvider::new("noop")
            .spawn(icon, tree, &_drawn, localizer, on_action)
    }
    fn create_notifier(
        &self,
        _drawn: DrawnValues,
        _callback: tessera_ui::tray::TrayActionCallback,
    ) -> Rc<dyn NotificationStrategy> {
        Rc::new(crate::NativeNotificationProvider::default())
    }
}

/// A panel peer for testing the poll-loop controller without a desktop.
#[derive(Clone, Default)]
pub struct GuidePeer {
    pub panels: Rc<std::cell::RefCell<Vec<tessera_ui::panel::Panel>>>,
    pub scenes: std::rc::Rc<std::cell::RefCell<Vec<tessera_ui::panel::Scene>>>,
    pub closed: std::rc::Rc<std::cell::Cell<usize>>,
    pub events:
        std::rc::Rc<std::cell::RefCell<std::collections::VecDeque<tessera_ui::panel::PanelEvent>>>,
    /// The window the peer asks the session to place; `None`: it places itself.
    pub window: Rc<std::cell::Cell<Option<tessera_ui::hud::NativeWindow>>>,
}
impl tessera_ui::panel::PanelSurface for GuidePeer {
    fn show(&mut self, panel: &tessera_ui::panel::Panel) {
        self.panels.borrow_mut().push(panel.clone());
        self.scenes.borrow_mut().push(panel.scene(&[]));
    }
    fn placement(&self) -> tessera_ui::hud::HudPlacement {
        self.window.get().map_or(
            tessera_ui::hud::HudPlacement::Surface,
            tessera_ui::hud::HudPlacement::WindowManager,
        )
    }
    fn close(&mut self) {
        self.closed.set(self.closed.get() + 1);
    }
    fn event(&mut self) -> Option<tessera_ui::panel::PanelEvent> {
        self.events.borrow_mut().pop_front()
    }
}

/// A press on a notice button runs its action once and takes the card away for good, and a
/// target the provider installed for an earlier card runs nothing.
///
/// `press` targets the named button. `frames` lets the interface draw
/// for a while, shorter than the surface holds a card, and `shown` reads its window.
pub fn assert_notice_press(
    surface: &dyn tessera_ui::HudSurface,
    frames: impl Fn(),
    press: impl Fn(&str),
    shown: impl Fn() -> bool,
) {
    check_notice_press(surface, frames, &press, None, shown);
}

/// Exercise the same button checks with a press on the title before each notice action.
/// The second argument to `press` is true for a button and false for the title.
pub fn assert_notice_press_with_title(
    surface: &dyn tessera_ui::HudSurface,
    frames: impl Fn(),
    press: impl Fn(&str, bool),
    shown: impl Fn() -> bool,
) {
    check_notice_press(
        surface,
        frames,
        &|label| press(label, true),
        Some(&|title| press(title, false)),
        shown,
    );
}

fn check_notice_press(
    surface: &dyn tessera_ui::HudSurface,
    frames: impl Fn(),
    press: &dyn Fn(&str),
    press_title: Option<&dyn Fn(&str)>,
    shown: impl Fn() -> bool,
) {
    use tessera_ui::{
        hud::{Hud, HudNotice, NoticeAction},
        toolkit::component::TextRef,
        tray::TrayAction,
    };
    let input = surface.input().expect("the card accepts actions");
    let (tx, rx) = std::sync::mpsc::channel();
    input.bind(std::sync::Arc::new(move |action| tx.send(action).unwrap()));
    let plain = HudNotice::from("Done".to_owned());
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let longest = longest_notice_label();
    let primary = NoticeAction {
        label: TextRef::verbatim(longest.clone()),
        action: TrayAction::OpenPreferences,
    };
    let action = plain
        .clone()
        .with_actions(primary.clone(), None, &localizer);
    let pair = plain.clone().with_actions(
        primary,
        Some(NoticeAction {
            label: TextRef::verbatim("Open"),
            action: TrayAction::OpenConfigFile,
        }),
        &localizer,
    );
    for (notice, label, expected) in [
        (&action, longest.as_str(), TrayAction::OpenPreferences),
        (&pair, longest.as_str(), TrayAction::OpenPreferences),
        (&pair, "Open", TrayAction::OpenConfigFile),
    ] {
        surface.show(&Hud::tree(notice));
        let target = input.current();
        assert!(target.enabled());
        frames();
        assert!(shown(), "the card is on the screen");
        if let Some(press_title) = press_title {
            press_title(&plain.text);
            frames();
            assert!(shown(), "pressing the title dismissed the card");
            assert!(rx.try_recv().is_err(), "pressing the title ran an action");
        }
        press(label);
        frames();
        assert_eq!(rx.try_recv(), Ok(expected));
        assert!(rx.try_recv().is_err());
        assert!(!shown(), "the pressed card stays away");
        assert!(!target.activate());
    }

    // Exercise the same native press and focus checks on session progress.
    use tessera_ui::working_set::{Card, CardEvent};
    let progress = Card {
        title: "Work — 1 of 2 in place".into(),
        placed: 1,
        total: 2,
        lines: vec!["Opening Editor".into()],
        action: Some("Cancel".into()),
        close: None,
        speak: true,
    };
    surface.show(&progress.tree());
    frames();
    assert!(shown());
    press("Cancel");
    frames();
    assert_eq!(
        rx.try_recv(),
        Ok(TrayAction::SessionCard(CardEvent::Cancel))
    );
    assert!(!shown());
    let partial = Card {
        lines: vec!["Editor unavailable".into()],
        action: Some("Try again".into()),
        close: Some("Close".into()),
        ..progress
    };
    for (label, event) in [("Try again", CardEvent::Retry), ("Close", CardEvent::Close)] {
        surface.show(&partial.tree());
        frames();
        assert!(shown());
        press(label);
        frames();
        assert_eq!(rx.try_recv(), Ok(TrayAction::SessionCard(event)));
        assert!(rx.try_recv().is_err());
        assert!(!shown());
    }
    surface.show(&Hud::tree(&action));
    let stale = input.current();
    surface.show(&Hud::tree(&plain));
    assert!(!stale.activate());
    assert!(!input.current().enabled());
    assert!(!input.current().activate());
    assert!(rx.try_recv().is_err());
}

fn longest_notice_label() -> String {
    use tessera_i18n::ids::*;
    tessera_i18n::shipped_locales()
        .into_iter()
        .flat_map(|locale| {
            let l = tessera_i18n::Localizer::with_locale(locale);
            [
                UI_COMMAND_RESTORE_WINDOW_POSITIONS,
                UI_TRAY_ORGANIZE,
                UI_WELCOME_OPEN,
                UI_BUTTON_NEW_VERSION_NOTES,
                UI_ARRANGE_AGAIN,
                UI_CONFIG_PREFERENCES,
                UI_CONFIG_OPEN,
                UI_TRAY_RELAUNCH,
                UI_PROBLEM_VIEW,
                UI_WORKING_CANCEL,
                UI_WORKING_RETRY,
                UI_WORKING_CLOSE,
            ]
            .into_iter()
            .map(move |id| l.text(id))
        })
        .max_by_key(|label| label.chars().count())
        .expect("notice labels")
}

/// Check the two page notice looks against the provider's expected design values.
/// Keep the same realization alive. The provider checks its icon and ink and returns
/// the identity of the single notice and the label exposed to a screen reader.
pub fn assert_page_notices<I: PartialEq>(
    drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    tint: u8,
    outline: u8,
    mut observe: impl FnMut(
        &tessera_ui::toolkit::component::Tree,
        tessera_ui::toolkit::component::Level,
    ) -> (I, String),
) {
    use tessera_ui::preferences::pages::notices::banner;
    use tessera_ui::toolkit::component::{Level, Look, TextRef};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    let root = NodeId::root(Surface::Preferences);
    for (level, look) in [
        (Level::Failure, Look::StatusBanner),
        (Level::Success, Look::StatusLine),
    ] {
        let band = banner(&root, "notice", level, [TextRef::verbatim("message")], None);
        assert_eq!(band.look, look);
        assert!(band.layout.bar.is_none());
        assert_eq!(drawn.look_box(look).is_some(), look == Look::StatusBanner);
    }
    let mut first = None;
    for (level, message) in [
        (Level::Info, "Checking permission"),
        (Level::Warning, "Permission needed"),
        (Level::Failure, "Permission denied"),
        (Level::Info, "Checking permission again"),
    ] {
        let band = banner(&root, "notice", level, [TextRef::verbatim(message)], None);
        let tree = tessera_ui::toolkit::component::Tree::new(band).expect("notice tree");
        let (identity, spoken) = observe(&tree, level);
        assert_eq!(spoken, message, "spoken notice at {level:?}");
        if let Some(original) = &first {
            assert!(original == &identity, "notice replaced at {level:?}");
        } else {
            first = Some(identity);
        }
    }
    assert_eq!(drawn.notice_fill_percent, tint);
    assert_eq!(drawn.notice_outline_percent, outline);
    assert_eq!(drawn.banner.radius, drawn.card.radius);
    assert_eq!(drawn.banner.border_width, 1);
}

#[cfg(test)]
mod guide_tests {
    use super::GuidePeer;
    use tessera_ui::panel::{Controller, Panel, PanelEvent};
    #[test]
    fn shortcuts_panel_repaints_only_changes_and_dies_with_the_loop() {
        let peer = GuidePeer::default();
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        let panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
        let make = || Some(Box::new(peer.clone()) as Box<dyn tessera_ui::panel::PanelSurface>);
        {
            let mut controller = Controller::default();
            for _ in 0..2 {
                controller.update(true, make, || panel.clone(), |_| Box::new(|| {}));
            }
            assert_eq!(&*peer.scenes.borrow(), &[panel.scene(&[])]);
            peer.events.borrow_mut().push_back(PanelEvent::Change);
            assert!(matches!(
                controller.update(true, make, || panel.clone(), |_| Box::new(|| {})),
                Some(PanelEvent::Change)
            ));
            assert_eq!(peer.closed.get(), 1);
            controller.update(true, make, || panel.clone(), |_| Box::new(|| {}));
            peer.events.borrow_mut().push_back(PanelEvent::Closed);
            assert!(matches!(
                controller.update(true, make, || panel.clone(), |_| Box::new(|| {})),
                Some(PanelEvent::Closed)
            ));
            controller.update(true, make, || panel.clone(), |_| Box::new(|| {}));
        }
        assert_eq!(peer.closed.get(), 3);
    }
}

#[cfg(any(target_os = "linux", windows))]
mod notice_events;
#[cfg(any(target_os = "linux", windows))]
pub use notice_events::NoticeEvents;
mod reader;
pub use reader::{ReaderControl, ReaderState, assert_reader_conforms, assert_shortcut_states};
pub mod session_recorder;
