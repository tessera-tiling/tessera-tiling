// SPDX-License-Identifier: GPL-3.0-or-later
//! What a configuration save writes: in place, atomically, and over an external edit.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tessera_app_test_support::harness::{Factory, Shared, pro};
use tessera_app_test_support::{assert_eq, assert_ne};
use tessera_backend_test_support::FakeClock;
use tessera_config::load_config;
use tessera_core::commands::{Command, REMEMBERED_LAYOUT_SAVE_DELAY};
use tessera_core::layout::LayoutId;

use crate::wiring::{App, BackendRegistry, Input};

const PER_WORKSPACE: &str = "per-workspace-layouts: true\nlayouts:\n  - tall\n  - wide\n";

/// A Pro session over `config_text` on the recording fake backend.
fn session(config_text: &str) -> (tempfile::TempDir, PathBuf, App) {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("tessera.yml");
    fs::write(&config, config_text).unwrap();
    let shared = Arc::new(Shared::default());
    // Registries hold `'static` factories; leaking one tiny fake per test is
    // the documented shape of the compiled-in registry.
    let factory: &'static Factory = Box::leak(Box::new(Factory(shared)));
    let registry = BackendRegistry::new().register(factory);
    let (mut session, _) = App::load_with_registry(config.clone(), "en", &registry).unwrap();
    session.with_feature_access(pro());
    (dir, config, session)
}

fn select(session: &mut App, layout: LayoutId) {
    session
        .handle(Input::Command(Command::SelectLayout(layout)))
        .result
        .unwrap();
}

fn assert_no_temporary_files(parent: &Path, expected: &str) {
    let mut names = fs::read_dir(parent)
        .expect("read parent")
        .map(|entry| {
            entry
                .expect("read entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect::<Vec<_>>();
    names.sort();
    assert_eq!(names, [expected]);
}

#[test]
fn config_store_save_replaces_existing_file() {
    let (_dir, config, mut session) = session("layouts:\n  - tall\n  - wide\n");
    let previous = fs::read(&config).unwrap();
    select(&mut session, LayoutId::Wide);
    session.save().unwrap();
    let saved = fs::read(&config).unwrap();
    assert_ne!(saved, previous);
    // The file is edited in place, not rewritten: the user's text stays.
    assert!(saved.starts_with(&previous));
    assert_no_temporary_files(config.parent().unwrap(), "tessera.yml");
}

#[cfg(unix)]
#[test]
fn failed_write_keeps_previous_file() {
    use std::os::unix::fs::PermissionsExt;
    let (_dir, config, mut session) = session("layouts:\n  - tall\n  - wide\n");
    let dir = config.parent().unwrap().to_owned();
    let previous = fs::read(&config).unwrap();
    select(&mut session, LayoutId::Wide);
    // A read-only directory refuses the staged file the save writes first.
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let blocked = fs::File::create(dir.join("probe")).is_err();
    let result = session.save();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    if !blocked {
        return; // privileged user: the directory cannot be made unwritable
    }
    assert!(result.is_err());
    assert_eq!(fs::read(&config).unwrap(), previous);
    assert_no_temporary_files(&dir, "tessera.yml");
}

/// A file edited in an editor while the controller runs (before any
/// `SIGHUP`) keeps the edit when the controller saves a layout change: the
/// save reads the edited file and writes its own change on top of it.
#[test]
fn an_external_edit_survives_an_internal_save() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let edited = format!(
        "{}window-margin-size: 17\nmy-own-key: kept\n",
        fs::read_to_string(&config).unwrap()
    );
    fs::write(&config, edited).unwrap();

    select(&mut session, LayoutId::Wide);
    session.save().expect("save over the edited file");

    let (saved, _) = load_config(&config).unwrap();
    assert_eq!(saved.window_margin_size, 17, "the external edit was lost");
    assert!(
        saved.extra.contains_key("my-own-key"),
        "the external key was lost"
    );
    assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Wide));
    // The second save finds the file as the first one left it.
    select(&mut session, LayoutId::Tall);
    session.save().expect("save again");
    let (saved, _) = load_config(&config).unwrap();
    assert_eq!(saved.window_margin_size, 17);
    assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Tall));
}

/// An external edit that does not parse is not overwritten: the save is
/// refused with `error-app-config-save` and the file keeps the user's text.
#[test]
fn a_save_over_a_broken_external_edit_is_refused() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    fs::write(&config, "layouts: [tall\n").unwrap();

    let error = session
        .save()
        .expect_err("the save must not overwrite the edit");
    assert_eq!(error.message_id(), crate::message_ids::CONFIG_SAVE);
    let rendered = error.render(&tessera_i18n::Localizer::with_locale("pt-BR"));
    assert!(
        !rendered.contains("cannot parse configuration file"),
        "raw Display leaked into the user-facing error: {rendered}"
    );
    assert_eq!(fs::read_to_string(&config).unwrap(), "layouts: [tall\n");
}

#[test]
fn write_failure_reports_once_across_shortcut_and_scheduled_saves() {
    let (_dir, path, mut app) = session(PER_WORKSPACE);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let toggle = Input::Command(Command::ToggleTiling);
    let handled = app.handle(toggle);
    handled.result.unwrap();
    let reason = |app: &App| {
        crate::wiring::preferences_model(app)
            .debug
            .last_write_failure
    };
    assert!(reason(&app).is_some());
    assert_eq!(handled.feedback.len(), 1);

    app.schedule_save();
    app.flush_scheduled_save(true);
    assert!(app.handle(Input::Tick).feedback.is_empty());
    fs::remove_dir(&path).unwrap();
    app.save().unwrap();
    assert_eq!(reason(&app), None);

    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    app.schedule_save();
    app.flush_scheduled_save(true);
    assert!(reason(&app).is_some());
    assert_eq!(app.handle(Input::Tick).feedback.len(), 1);
}

/// The one notice of a change that is in force while its save is tried again.
fn open_notice(session: &App) -> String {
    format!(
        "{}\n{}",
        session
            .localizer()
            .text("ui-about-warning-save-failed-title"),
        session
            .localizer()
            .text(crate::message_ids::CONFIG_SAVE_OPEN)
    )
}

/// Puts a directory in the place of the file, so no save can replace it.
fn block(config: &Path) {
    fs::remove_file(config).unwrap();
    fs::create_dir(config).unwrap();
}

#[test]
fn a_failed_scheduled_save_of_a_layout_is_reported_once_until_a_save_succeeds() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    let model = |session: &App| crate::wiring::preferences_model(session);
    // The notices from the choice of `layout` up to the save the timer makes of it.
    let choose = |session: &mut App, layout| {
        select(session, layout);
        clock.advance(REMEMBERED_LAYOUT_SAVE_DELAY);
        let ticked = session.handle(Input::Tick);
        ticked.result.unwrap();
        assert_eq!(model(session).selected_layout, layout, "it stays in force");
        let notices = ticked.feedback.into_iter();
        notices.map(|notice| notice.text).collect::<Vec<_>>()
    };
    let not_saved = [open_notice(&session)];

    block(&config);
    assert_eq!(choose(&mut session, LayoutId::Wide), not_saved);
    let reason = model(&session).debug.last_write_failure;
    assert!(reason.is_some_and(|reason| !reason.is_empty()));
    assert_eq!(choose(&mut session, LayoutId::Tall), Vec::<String>::new());

    fs::remove_dir(&config).unwrap();
    assert_eq!(choose(&mut session, LayoutId::Wide), Vec::<String>::new());
    assert_eq!(model(&session).debug.last_write_failure, None);
    let (saved, _) = load_config(&config).unwrap();
    assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Wide));

    block(&config);
    assert_eq!(choose(&mut session, LayoutId::Tall), not_saved);
}

/// Makes `change` while no save can work, lets the save fail, and puts the file back as it was.
fn change_while_no_save_works(
    config: &Path,
    session: &mut App,
    clock: &FakeClock,
    change: Command,
) {
    let text = fs::read_to_string(config).unwrap();
    block(config);
    session.handle(Input::Command(change)).result.unwrap();
    clock.advance(REMEMBERED_LAYOUT_SAVE_DELAY);
    session.handle(Input::Tick).result.unwrap();
    assert!(session.store.last_write_failure.is_some());
    fs::remove_dir(config).unwrap();
    fs::write(config, text).unwrap();
}

/// One change of a scheduled save and one that is saved at once.
#[rstest::rstest]
#[case::layout(Command::SelectLayout(LayoutId::Wide))]
#[case::tiling(Command::DisableTiling)]
fn a_reload_drops_no_change_whose_save_failed(#[case] change: Command) {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    change_while_no_save_works(&config, &mut session, &clock, change.clone());

    session.handle(Input::Reload).result.unwrap();

    let (saved, _) = load_config(&config).unwrap();
    if change == Command::DisableTiling {
        assert!(!saved.tiling_enabled && !session.store.config.tiling_enabled);
    } else {
        assert_eq!(saved.workspace_layouts().get(&0), Some(&LayoutId::Wide));
        let model = crate::wiring::preferences_model(&session);
        assert_eq!(model.selected_layout, LayoutId::Wide);
    }
}

#[test]
fn a_change_whose_save_failed_is_saved_later_without_another_change() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    change_while_no_save_works(&config, &mut session, &clock, Command::DisableTiling);

    clock.advance(std::time::Duration::from_secs(60));
    session.handle(Input::Tick).result.unwrap();

    assert!(!load_config(&config).unwrap().0.tiling_enabled);
    assert_eq!(session.store.save_due(), None);
}

/// The profile changes while no save works, so the change is only in the session.
#[test]
fn a_profile_switch_drops_no_change_whose_save_failed() {
    let (_dir, config, mut session) = session(
        "window-margin-size: 5\nlayouts:\n  - tall\nprofiles:\n  - name: work\n    when:\n      time: { days: [mon], from: \"18:00\", to: \"23:00\" }\n    set:\n      window-margin-size: 15\n",
    );
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    let text = fs::read_to_string(&config).unwrap();
    block(&config);
    session
        .handle(Input::Command(Command::DisableTiling))
        .result
        .unwrap();
    let work = tessera_core::profiles::ProfileName::parse("work").unwrap();
    session.apply_profile_change(Some(work)).unwrap();
    assert!(!session.store.config.tiling_enabled);
    assert_eq!(session.store.config.window_margin_size, 15);

    fs::remove_dir(&config).unwrap();
    fs::write(&config, text).unwrap();
    clock.advance(std::time::Duration::from_secs(60));
    session.handle(Input::Tick).result.unwrap();
    let (saved, _) = load_config(&config).unwrap();
    assert!(!saved.tiling_enabled);
    assert_eq!(
        saved.window_margin_size, 5,
        "the value of the profile stays out"
    );
}

/// The settings window reports the failure, and the session keeps the change, as the notice says.
/// The user can take it back while no save works.
#[test]
fn a_reload_drops_no_change_of_the_window_whose_save_failed() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let text = fs::read_to_string(&config).unwrap();
    block(&config);
    let notice = open_notice(&session);
    for (step, count) in [3, 0, 3].into_iter().enumerate() {
        let change = tessera_ui::PreferencesChange::SetWindowMaxCount(count);
        let error = session.handle(Input::Preferences(change)).result;
        let error = error.expect_err("no save works");
        session.report_write_failure(&error);
        assert_eq!(session.store.config.window_max_count, count);
        assert_eq!(session.state.policy.window_max_count, count as usize);
        let notices = session.handle(Input::Tick).feedback;
        let notices: Vec<_> = notices.into_iter().map(|told| told.text).collect();
        assert_eq!(notices, vec![notice.clone(); usize::from(step == 0)]);
    }
    fs::remove_dir(&config).unwrap();
    fs::write(&config, text).unwrap();

    session.handle(Input::Reload).result.unwrap();

    assert_eq!(session.store.config.window_max_count, 3);
    assert_eq!(load_config(&config).unwrap().0.window_max_count, 3);
}

/// A settings file that takes no save at all: one notice, and no more tries once the user took the
/// change back.
#[test]
fn a_change_whose_save_failed_for_good_gives_one_notice_and_no_try_without_a_change() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    let notices = |session: &mut App, input| {
        let handled = session.handle(input);
        handled.result.unwrap();
        handled.feedback.len()
    };
    block(&config);

    let first = notices(&mut session, Input::Command(Command::DisableTiling));
    assert_eq!(first, 1);
    for _ in 0..3 {
        clock.advance(std::time::Duration::from_secs(60));
        assert_eq!(notices(&mut session, Input::Tick), 0);
        assert!(session.store.save_due().is_some(), "the change is open");
    }

    session
        .handle(Input::Command(Command::EnableTiling))
        .result
        .unwrap();
    clock.advance(std::time::Duration::from_secs(60));
    assert_eq!(notices(&mut session, Input::Tick), 0);
    assert_eq!(session.store.save_due(), None, "nothing is open");
}

/// The layout still waits for its save when the save of the rule fails.
#[test]
fn the_notice_of_a_rule_that_went_back_does_not_say_that_it_applies() {
    let (_dir, config, mut session) = session("layouts: [tall, wide]\nfloating: [one]\n");
    select(&mut session, LayoutId::Wide);
    assert!(session.store.save_due().is_some());
    block(&config);
    let change = tessera_ui::PreferencesChange::RemoveFloatingRule { index: 0 };
    let error = session.handle(Input::Preferences(change)).result;
    session.report_write_failure(&error.expect_err("no save works"));
    let notices = session.handle(Input::Tick).feedback;
    let expected = format!(
        "{}\n{}",
        session
            .localizer()
            .text("ui-about-warning-save-failed-title"),
        session.localizer().text(crate::message_ids::CONFIG_SAVE)
    );
    let notices: Vec<_> = notices.into_iter().map(|told| told.text).collect();
    assert_eq!(notices, [expected]);
}

/// A stopped session arranges nothing and has no more ticks, so nothing would try the save again.
#[test]
fn a_change_whose_save_failed_in_a_stopped_session_goes_back() {
    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let before = session.store.config.window_max_count;
    let _ = session.stop_arranging();
    block(&config);
    let change = tessera_ui::PreferencesChange::SetWindowMaxCount(3);
    let answer = session.handle(Input::Preferences(change)).result;
    answer.expect_err("no save works");
    assert_eq!(session.store.config.window_max_count, before);
    assert_eq!(session.store.save_due(), None);
    assert!(!session.store.failed_change_is_open());
}

#[test]
fn the_idle_retry_refreshes_preferences_after_the_setting_is_already_in_force() {
    use tessera_ui::SessionChange;

    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let clock = FakeClock::new();
    session.set_clock(Box::new(clock.clone()));
    let original = fs::read(&config).unwrap();
    let refreshed = |app: &mut App| {
        app.take_preferences_changes()
            .contains(SessionChange::Values)
    };
    let _ = session.take_preferences_changes();

    block(&config);
    session
        .handle(Input::Command(Command::DisableTiling))
        .result
        .unwrap();
    assert!(session.store.last_write_failure.is_some());
    assert!(refreshed(&mut session));
    assert!(!refreshed(&mut session));

    fs::remove_dir(&config).unwrap();
    fs::write(&config, original).unwrap();
    clock.advance(std::time::Duration::from_secs(60));
    session.handle(Input::Tick).result.unwrap();
    assert!(!load_config(&config).unwrap().0.tiling_enabled);
    assert!(session.store.last_write_failure.is_none());
    assert!(refreshed(&mut session));
    assert!(!refreshed(&mut session));
}

#[test]
fn try_again_writes_the_window_limit_after_a_stopped_session_rolled_it_back() {
    retry_window_limit(true);
}

#[test]
fn try_again_writes_the_window_limit_after_an_unencodable_change_went_back() {
    retry_window_limit(false);
}

fn retry_window_limit(stopped: bool) {
    use tessera_ui::preferences::edit::Edit;
    use tessera_ui::preferences::pages::notices::state::{NoticesRequest, NoticesState};
    use tessera_ui::preferences::{ChangeFailure, PreferencesChange, SessionTerms};
    use tessera_ui::toolkit::id::{NodeId, Surface};

    let (_dir, config, mut session) = session(PER_WORKSPACE);
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let action = content.keyed("banner", "save-failed").child("action");
    let mut notices = NoticesState::new(window, content.clone(), true, true);
    if stopped {
        let _ = session.stop_arranging();
        block(&config);
    } else {
        // An extension cannot duplicate a decoded key, even on a writable disk.
        session.store.config.extra.insert(
            "window-max-count".into(),
            tessera_config::RawValue::Integer(3),
        );
        assert!(session.store.config.stored_keys(&config).is_err());
    }
    let before = crate::wiring::preferences_model(&session);
    let change = PreferencesChange::SetWindowMaxCount(3);
    let error = session
        .handle(Input::Preferences(change.clone()))
        .result
        .unwrap_err();
    assert!(error.is_config_save());
    let failure = ChangeFailure::NotSaved {
        message: "Could not save".into(),
        detail: session.report_write_failure(&error),
    };
    notices.record(&change, &Err(failure), SessionTerms::default());
    let after = crate::wiring::preferences_model(&session);
    assert_ne!(after.general.window_max_count, 3);
    assert!(!session.store.failed_change_is_open());
    notices.follow(&before, &after);

    if stopped {
        fs::remove_dir(&config).unwrap();
        fs::write(&config, PER_WORKSPACE).unwrap();
    } else {
        session.store.config.extra.remove("window-max-count");
    }
    let Some(NoticesRequest::Resend(changes)) = notices.on_event(&action, Edit::Press) else {
        panic!("the rolled-back limit still needs a retry");
    };
    for retry in changes {
        session
            .handle(Input::Preferences(retry.clone()))
            .result
            .unwrap();
        notices.record(&retry, &Ok(()), SessionTerms::default());
    }
    assert_eq!(load_config(&config).unwrap().0.window_max_count, 3);
    // The retry takes its own band away; the band of the stop stays while the session is stopped.
    let bands = notices.bands_under(&content);
    let left: Vec<_> = bands
        .iter()
        .filter_map(|band| band.id.key("banner"))
        .collect();
    let expected: &[&str] = if stopped { &["stopped"] } else { &[] };
    assert_eq!(left, expected);
}
