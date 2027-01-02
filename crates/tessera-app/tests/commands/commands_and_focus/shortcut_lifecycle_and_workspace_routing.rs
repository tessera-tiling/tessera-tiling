// SPDX-License-Identifier: GPL-3.0-or-later
//! Shortcut rebinding lifecycle, shortcut-driven workspace routing, and the
//! unsupported-capability path, end to end through `App::handle` over the
//! fake backend, in `en` and `pt-BR`.

use std::sync::Arc;

use tessera_app::message_ids;
use tessera_backend::operation::TraceStage;
use tessera_backend::{
    BackendError, BackendEvent, BackendFactory, BackendOperation, KeyBinding, Probe, SessionDriver,
    ShortcutAction,
};
use tessera_backend_test_support::FakeClock;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::{PreferencesChange, ShortcutAction as UiShortcutAction};

#[allow(unused_imports)]
use crate::commands_and_focus::common;
use common::{Driver, FULL_X11_OPERATIONS, Fixture, Input, Shared, fixture, load_fixture_in};

const LOCALES: [&str; 2] = ["en", "pt-BR"];
const CONFIG: &str = "layouts:\n  - tall\n  - wide\n";

/// A fixture in `locale` over `factory`, which the registry keeps for the life of the process.
pub fn fixture_over(
    config_text: &str,
    shared: Arc<Shared>,
    factory: impl BackendFactory + 'static,
    locale: &str,
) -> Fixture {
    load_fixture_in(
        tempfile::tempdir().unwrap(),
        config_text,
        None,
        shared,
        Box::leak(Box::new(factory)),
        locale,
    )
}

/// The fake backend with one workspace facet withheld: the probe does not
/// declare it and the driver does not expose it.
struct Limited {
    shared: Arc<Shared>,
    withheld: BackendOperation,
}

impl BackendFactory for Limited {
    fn id(&self) -> tessera_backend::BackendSlug {
        tessera_backend::BackendSlug::new("xfwm4")
    }
    fn probe(&self) -> Probe {
        Probe::available(FULL_X11_OPERATIONS.without(self.withheld))
    }
    fn open(&self, _: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        Ok(Box::new(
            common::Decorated::new(Box::new(Driver(Arc::clone(&self.shared))))
                .without(self.withheld),
        ))
    }
}

/// A session in `locale` over the fake backend, optionally without one
/// workspace facet.
fn open(locale: &str, withheld: Option<BackendOperation>) -> Fixture {
    let shared = Arc::new(Shared::default());
    match withheld {
        Some(withheld) => {
            let factory = Limited {
                shared: Arc::clone(&shared),
                withheld,
            };
            fixture_over(CONFIG, shared, factory, locale)
        }
        None => {
            let factory = common::Factory(Arc::clone(&shared));
            fixture_over(CONFIG, shared, factory, locale)
        }
    }
}

/// Delivers one global shortcut press the way the backend reports it.
fn press(fx: &mut Fixture, action: ShortcutAction) -> Result<(), tessera_app::AppError> {
    fx.shared
        .buffered
        .lock()
        .unwrap()
        .push(BackendEvent::ShortcutTriggered(action));
    fx.handle(Input::Tick).map(|_| ())
}

fn last_registration(fx: &Fixture) -> Vec<KeyBinding> {
    fx.shared
        .shortcut_registrations
        .lock()
        .unwrap()
        .last()
        .cloned()
        .expect("the session registered shortcuts")
}

fn binding_for(bindings: &[KeyBinding], action: ShortcutAction) -> Option<&KeyBinding> {
    bindings.iter().find(|binding| binding.action == action)
}

fn set_shortcut(
    fx: &mut Fixture,
    shortcut: UiShortcutAction,
    accelerator: &str,
) -> Result<(), tessera_app::AppError> {
    fx.handle(Input::Preferences(PreferencesChange::SetShortcut {
        shortcut,
        accelerator: accelerator.to_string(),
    }))
    .map(|_| ())
}

// ── 1. Rebinding lifecycle

#[test]
fn a_live_rebind_re_registers_the_new_chord_and_keeps_every_other_binding() {
    let mut fx = fixture(CONFIG);
    common::start_shortcuts(&mut fx.session).unwrap();
    let before = last_registration(&fx);
    let old = binding_for(&before, ShortcutAction::FocusMain)
        .expect("focus-main is bound by default")
        .clone();

    set_shortcut(&mut fx, UiShortcutAction::FocusMain, "<Control><Alt>Return").unwrap();

    let after = last_registration(&fx);
    let new = binding_for(&after, ShortcutAction::FocusMain).expect("focus-main still bound");
    assert_ne!(new.chord, old.chord, "the new chord is registered");
    assert_eq!(after.len(), before.len(), "no other binding was dropped");
    for binding in before
        .iter()
        .filter(|b| b.action != ShortcutAction::FocusMain)
    {
        assert!(after.contains(binding), "{binding:?} was dropped");
    }
}

#[test]
fn unbinding_a_shortcut_unregisters_only_that_action() {
    let mut fx = fixture(CONFIG);
    common::start_shortcuts(&mut fx.session).unwrap();
    let before = last_registration(&fx);
    assert!(binding_for(&before, ShortcutAction::FocusMain).is_some());

    set_shortcut(&mut fx, UiShortcutAction::FocusMain, "").unwrap();

    let after = last_registration(&fx);
    assert!(binding_for(&after, ShortcutAction::FocusMain).is_none());
    assert_eq!(after.len(), before.len() - 1);
}

#[test]
fn a_rejected_accelerator_is_localized_and_keeps_the_registered_bindings() {
    for locale in LOCALES {
        let mut fx = open(locale, None);
        common::start_shortcuts(&mut fx.session).unwrap();
        let before = last_registration(&fx);
        let registrations = fx.shared.shortcut_registrations.lock().unwrap().len();
        let config = fx.session.config().clone();

        let error = set_shortcut(&mut fx, UiShortcutAction::FocusMain, "invalid-shortcut")
            .expect_err("an invalid accelerator is refused");

        assert_eq!(
            error.message_id(),
            message_ids::PREFERENCES_CHANGE,
            "{locale}"
        );
        assert_eq!(fx.session.config(), &config, "{locale}: config untouched");
        assert_eq!(
            fx.shared.shortcut_registrations.lock().unwrap().len(),
            registrations,
            "{locale}: nothing re-registered"
        );
        assert_eq!(last_registration(&fx), before, "{locale}");
    }
}

#[test]
fn a_conflicting_rebind_is_kept_and_the_other_bindings_stay_registered() {
    let mut fx = fixture(CONFIG);
    common::start_shortcuts(&mut fx.session).unwrap();
    let before = last_registration(&fx);
    *fx.shared.faults.shortcut_collision.lock().unwrap() = true;

    set_shortcut(&mut fx, UiShortcutAction::FocusMain, "<Control><Alt>Return")
        .expect("a collision is reported, not a refusal");

    let after = last_registration(&fx);
    assert_eq!(after.len(), before.len());
    assert!(binding_for(&after, ShortcutAction::FocusMain).is_some());
}

#[test]
fn a_failed_registration_rolls_the_binding_back() {
    let mut fx = fixture(CONFIG);
    common::start_shortcuts(&mut fx.session).unwrap();
    let before = last_registration(&fx);
    let config = fx.session.config().clone();
    *fx.shared.faults.fail_shortcut_register_once.lock().unwrap() = true;

    set_shortcut(&mut fx, UiShortcutAction::FocusMain, "<Control><Alt>Return")
        .expect_err("the backend refused the registration");

    assert_eq!(fx.session.config(), &config, "config rolled back");
    assert_eq!(last_registration(&fx), before, "previous bindings restored");
}

#[test]
fn failed_registration_and_failed_rollback_renders_localized_detail_without_raw_ids() {
    let mut fx = fixture(CONFIG);
    common::start_shortcuts(&mut fx.session).unwrap();
    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;

    let error = set_shortcut(&mut fx, UiShortcutAction::FocusMain, "<Control><Alt>Return")
        .expect_err("registration and rollback both fail");

    assert_eq!(error.message_id(), message_ids::PREFERENCES_PARTIAL);
    let detail = error.render(&Localizer::with_locale("en"));
    assert!(
        !detail.contains("error-app-"),
        "raw message id in detail: {detail}"
    );
    assert!(
        !detail.contains("error-config-"),
        "raw message id in detail: {detail}"
    );
    let expected_backend = Localizer::with_locale("en").text(message_ids::OPERATION_REQUEST_FAILED);
    assert!(
        detail.contains(&expected_backend),
        "detail must contain localized BACKEND_RUNTIME: {detail}"
    );
}

#[cfg(unix)]
#[test]
fn failed_registration_with_readonly_config_rollback_failure_contains_request_failed() {
    let mut fx = fixture(CONFIG);
    common::start_shortcuts(&mut fx.session).unwrap();

    let config_path = fx.config.clone();
    let parent_path = config_path.parent().unwrap().to_path_buf();

    *fx.shared.faults.fail_shortcut_register.lock().unwrap() = true;

    // Hook into the first failed registration call to make config/parent read-only
    // BEFORE the rollback session.save() is attempted.
    let hook_cfg = config_path.clone();
    let hook_parent = parent_path.clone();
    *fx.shared.on_shortcut_register.lock().unwrap() = Some(Box::new(move || {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&hook_cfg, std::fs::Permissions::from_mode(0o444));
        let _ = std::fs::set_permissions(&hook_parent, std::fs::Permissions::from_mode(0o555));
    }));

    let original_perms = std::fs::metadata(&config_path).unwrap().permissions();
    let original_parent_perms = std::fs::metadata(&parent_path).unwrap().permissions();

    let result = set_shortcut(&mut fx, UiShortcutAction::FocusMain, "<Control><Alt>Return");

    // Restore permissions immediately so tempdir drops cleanly.
    let _ = std::fs::set_permissions(&parent_path, original_parent_perms);
    let _ = std::fs::set_permissions(&config_path, original_perms);

    let error = result.expect_err("registration and config rollback must fail");
    assert_eq!(error.message_id(), message_ids::PREFERENCES_PARTIAL);
    let detail = error.render(&Localizer::with_locale("en"));
    assert!(
        !detail.contains("error-app-"),
        "raw message id in detail: {detail}"
    );
    assert!(
        !detail.contains("error-config-"),
        "raw message id in detail: {detail}"
    );
    let expected_backend = Localizer::with_locale("en").text(message_ids::OPERATION_REQUEST_FAILED);
    assert!(
        detail.contains(&expected_backend),
        "detail must contain localized OPERATION_REQUEST_FAILED: {detail}"
    );
}

/// A window manager that cannot register shortcuts says so in one sentence,
/// not with the backend's operation name and the rollback chain.
#[test]
fn recording_a_chord_without_global_hotkeys_says_so_in_one_sentence() {
    for locale in LOCALES {
        let mut fx = open(locale, Some(BackendOperation::GlobalHotkeyRegister));
        let config = fx.session.config().clone();

        let error = set_shortcut(&mut fx, UiShortcutAction::FocusMain, "<Control><Alt>Return")
            .expect_err("no facet registers the chord");

        let sentence =
            Localizer::with_locale(locale).text("error-config-shortcut-register-unsupported");
        assert_eq!(
            error.message_id(),
            message_ids::PREFERENCES_CHANGE,
            "{locale}"
        );
        assert_eq!(
            error
                .render_cause(&Localizer::with_locale(locale))
                .as_deref(),
            Some(sentence.as_str()),
            "{locale}"
        );
        assert_eq!(fx.session.config(), &config, "{locale}: config untouched");
    }
}

// ── 2. Shortcut-driven routing

#[test]
fn throw_to_workspace_shortcut_moves_the_focused_window() {
    let mut fx = fixture(CONFIG);
    press(&mut fx, ShortcutAction::ThrowToWorkspace(2)).unwrap();
    let log = fx.shared.take();
    assert!(
        log.iter().any(|line| line.starts_with("workspace:1:1")),
        "the backend saw no workspace move: {log:?}"
    );
}

#[test]
fn cycle_layout_shortcut_changes_the_layout_and_records_a_trace() {
    let mut fx = fixture(CONFIG);
    let clock = FakeClock::new();
    fx.session.set_operation_clock(Arc::new(clock));
    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Tall);

    press(&mut fx, ShortcutAction::CycleLayoutForward).unwrap();

    assert_eq!(fx.session.state().effective(None).layout(), LayoutId::Wide);
    let records = fx.session.operation_trace().records();
    assert!(
        records
            .iter()
            .any(|record| record.stage == TraceStage::Sent),
        "the relayout recorded no Sent stage: {records:?}"
    );
}

#[test]
fn master_ratio_shortcut_resizes_the_main_pane_and_records_a_trace() {
    let mut fx = fixture(CONFIG);
    fx.session.set_operation_clock(Arc::new(FakeClock::new()));

    let before = fx.session.state().effective(None).options.main_pane_ratio;

    press(&mut fx, ShortcutAction::ExpandMain).unwrap();

    assert!(
        fx.session.state().effective(None).options.main_pane_ratio > before,
        "the main pane did not grow"
    );
    assert!(
        fx.session
            .operation_trace()
            .records()
            .iter()
            .any(|record| record.stage == TraceStage::Sent)
    );
}

#[test]
fn layout_hud_after_a_cycle_is_localized() {
    // The cycle alone: a second key that shows the layout would hide a cycle that shows nothing.
    let cards = LOCALES.map(|locale| {
        let mut fx = open(locale, None);
        press(&mut fx, ShortcutAction::CycleLayoutForward).unwrap();
        let cards = fx.take_feedback();
        let wide = Localizer::with_locale(locale).text("ui-layout-wide");
        assert_eq!(cards.len(), 1, "{locale}: {cards:?}");
        assert!(cards[0].contains(&wide), "{locale}: {cards:?}");
        cards
    });
    assert_ne!(cards[0], cards[1], "the two languages read the same");
}

// ── 3. Unsupported capability

#[test]
fn throw_without_window_workspace_move_is_never_applied_and_is_localized() {
    for locale in LOCALES {
        let mut fx = open(locale, Some(BackendOperation::WindowWorkspaceMove));
        press(&mut fx, ShortcutAction::ThrowToWorkspace(2))
            .expect("a key the desktop cannot serve is not a backend failure");
        let feedback = fx.take_feedback().join(" ");
        let reason = Localizer::with_locale(locale).text(message_ids::BACKEND_UNSUPPORTED);
        assert!(feedback.contains(&reason), "{locale}: {feedback}");
        assert!(
            !fx.shared
                .take()
                .iter()
                .any(|line| line.starts_with("workspace:")),
            "{locale}: the move reached the backend"
        );
    }
}

#[test]
fn throw_without_workspace_activation_is_never_applied_and_is_localized() {
    for locale in LOCALES {
        let mut fx = open(locale, Some(BackendOperation::WorkspaceActivate));
        press(&mut fx, ShortcutAction::ThrowToWorkspace(2))
            .expect("a key the desktop cannot serve is not a backend failure");
        let feedback = fx.take_feedback().join(" ");
        let reason = Localizer::with_locale(locale).text(message_ids::BACKEND_UNSUPPORTED);
        assert!(feedback.contains(&reason), "{locale}: {feedback}");
        assert!(
            !fx.shared
                .take()
                .iter()
                .any(|line| line.starts_with("activate:")),
            "{locale}: the activation reached the backend"
        );
    }
}
