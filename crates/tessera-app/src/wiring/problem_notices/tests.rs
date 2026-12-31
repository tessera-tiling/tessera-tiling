// SPDX-License-Identifier: GPL-3.0-or-later
use crate::wiring::{Clock, Input, session_helpers::session_with_config};
use std::{fs, time::Duration};
use tessera_backend_test_support::FakeClock;
use tessera_ui::PreferencesChange;

mod repeated_refusal;

#[test]
fn problem_notice_joins_late_refusal_and_cannot_rewrite_the_file() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let path = app.store.path().to_owned();
    let original = fs::read(&path).unwrap();
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
    assert!(app.handle(Input::Start).feedback.is_empty());
    clock.advance(Duration::from_secs(1));
    let binding = app
        .configured_shortcuts()
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    app.shortcuts.registration = Some(vec![tessera_backend::BindingCollision {
        binding,
        owner: tessera_backend::BindingOwner::Occupied {
            owner: Some("private title".into()),
        },
    }]);
    app.problems.first_failure = Some("timeout".into());
    assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
    clock.advance(Duration::from_secs(1));
    let answer = app.handle(Input::Language("en".into()));
    assert_eq!(answer.feedback.len(), 1);
    let notice = &answer.feedback[0];
    assert!(
        notice.text.contains("3 notices at start"),
        "{}",
        notice.text
    );
    assert!(!notice.text.contains("private title"));
    assert!(notice.actions.is_some());
    assert!(
        app.handle(Input::Reload)
            .feedback
            .iter()
            .all(|n| !n.unasked)
    );
    app.handle(Input::Shutdown).result.unwrap();
    assert_eq!(fs::read(path).unwrap(), original);
}

#[test]
fn problem_notice_waits_for_the_action_ending_presentation() {
    for fixed in [false, true] {
        let (_home, mut app) = session_with_config("");
        app.state.presentation_mode = true;
        app.store.last_write_failure = Some("disk full".into());
        app.problems.found(app.clock.now());
        assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
        if fixed {
            app.save().unwrap();
        }
        let reply = app.handle(Input::Action("toggle-presentation-mode".into()));
        reply.result.unwrap();
        assert_eq!(reply.feedback.iter().any(|notice| notice.unasked), !fixed);
    }
}

#[test]
fn problem_notice_reload_refuses_broken_edit_and_applies_repair() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let path = app.store.path().to_owned();
    let reload = || Input::Preferences(PreferencesChange::ReloadConfiguration);
    assert!(app.handle(reload()).result.is_ok());
    fs::write(&path, "layouts: [tall").unwrap();
    assert!(app.handle(reload()).result.is_err());
    assert!(!app.store.file_warnings.is_empty());
    fs::write(path, "window-margin-size: 17\n").unwrap();
    app.handle(reload()).result.unwrap();
    assert!(app.store.file_warnings.is_empty());
    assert_eq!(app.store.config.window_margin_size, 17);
}

#[test]
fn problem_notice_rechecks_at_deadline_and_once_per_session() {
    for repaired in [false, true] {
        let (_home, mut app) = session_with_config("not-a-setting: 1\n");
        let clock = FakeClock::new();
        app.set_clock(Box::new(clock.clone()));
        app.handle(Input::Start).result.unwrap();
        if repaired {
            fs::write(app.store.path(), "layouts: [tall]\n").unwrap();
            app.handle(Input::Reload).result.unwrap();
        }
        clock.advance(Duration::from_secs(2));
        let first = app.handle(Input::Tick);
        assert_eq!(
            first.feedback.iter().filter(|n| n.unasked).count(),
            usize::from(!repaired)
        );
        if !repaired {
            assert!(
                first
                    .feedback
                    .iter()
                    .any(|n| n.text.contains("not-a-setting"))
            );
            assert!(
                app.handle(Input::Reload)
                    .feedback
                    .iter()
                    .all(|n| !n.unasked)
            );
        }
    }
}

#[test]
fn problem_notice_broken_hand_edit_is_not_a_disk_error() {
    let (_home, mut app) = session_with_config("");
    let path = app.store.path().to_owned();
    fs::write(&path, "layouts: [tall").unwrap();
    app.schedule_save();
    app.flush_scheduled_save(true);
    assert!(!app.store.window_sizes_unsaved);
    assert!(app.store.last_write_failure.is_some());
    let answer = app.handle(Input::Tick);
    assert!(
        answer
            .feedback
            .iter()
            .any(|n| n.unasked && !n.text.contains("disk is full"))
    );
    let retry = app.handle(Input::Preferences(PreferencesChange::SaveNow));
    assert!(retry.result.is_err());
    assert!(!retry.feedback.iter().any(|n| n.unasked));
    assert_eq!(fs::read_to_string(&path).unwrap(), "layouts: [tall");
    fs::write(&path, "layouts: [tall]\n").unwrap();
    app.handle(Input::Preferences(PreferencesChange::SaveNow))
        .result
        .unwrap();
    assert!(app.store.last_write_failure.is_none());
}

#[test]
fn problem_notice_merge_adopts_the_corrected_document() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    assert!(!app.store.file_warnings.is_empty());
    fs::write(app.store.path(), "layouts: [tall]\n").unwrap();
    app.save().unwrap();
    assert!(app.store.file_warnings.is_empty());
}

fn refuse_one_shortcut(app: &mut crate::wiring::App) {
    let binding = app.configured_shortcuts().unwrap().remove(0);
    app.shortcuts.registration = Some(vec![tessera_backend::BindingCollision {
        binding,
        owner: tessera_backend::BindingOwner::Occupied { owner: None },
    }]);
}

/// One notice shows at a time on macOS and in the card: a smaller one would take away the reason
/// why no window is arranged, and the button that opens the file.
#[test]
fn problem_notice_waits_until_the_broken_file_is_correct() {
    let (_home, mut app) = session_with_config("window-max-count: ]\n");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    app.handle(Input::Start).result.unwrap();
    refuse_one_shortcut(&mut app);
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        let later = app.handle(Input::Tick).feedback;
        assert!(later.is_empty(), "it hides the pause: {later:?}");
    }

    fs::write(app.store.path(), "layouts: [tall]\n").unwrap();
    let back = app.handle(Input::Reload).feedback;
    assert_eq!(back.len(), 1, "{back:?}");
    assert_eq!(back[0].text, app.localizer().text("ui-config-back"));
    refuse_one_shortcut(&mut app);
    let told: Vec<_> = (0..5)
        .flat_map(|_| {
            clock.advance(Duration::from_secs(1));
            app.handle(Input::Tick).feedback
        })
        .collect();
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].unasked && told[0].text.contains("refused one shortcut"));
}

#[test]
fn problem_notice_does_not_follow_the_notice_of_a_stop() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    app.handle(Input::Start).result.unwrap();
    app.stop_arranging();
    clock.advance(Duration::from_secs(2));
    let later = app.handle(Input::Language("en".into())).feedback;
    assert!(later.is_empty(), "it hides the stop: {later:?}");
}

/// The row of the ignored setting `gap` in `text`, which stands under two lines of the helper.
fn row_of_gap(text: &str) -> String {
    let (_home, app) = session_with_config(text);
    let rows = crate::wiring::preferences_model(&app)
        .debug
        .file_warning_rows();
    let row = rows.iter().find(|row| row.contains("gap"));
    row.unwrap_or_else(|| panic!("no row: {rows:?}")).clone()
}

#[test]
fn an_ignored_setting_shows_its_own_line_or_none() {
    let rows = [
        ("gap: 3\n", "3  gap"),
        (
            "topology-profiles:\n  first:\n    gap: 9\ngap: 3\n",
            "6  gap",
        ),
        // In quotes the line is not certain: the namesake in the profile is not it.
        (
            "topology-profiles:\n  first:\n    gap: 9\n\"gap\": 3\n",
            "gap",
        ),
    ];
    for (text, start) in rows {
        let row = row_of_gap(text);
        assert!(row.starts_with(start), "{text}: {row}");
    }
}

/// The windows cannot be read right after the correction: the notice waits for the arrangement
/// and comes once.
#[rstest::rstest]
fn a_correction_is_told_once_after_the_windows_can_be_read(#[values(true, false)] tiling: bool) {
    use crate::wiring::session_helpers::scripted_session;
    use std::sync::Arc;
    use tessera_app_test_support::harness::{Factory, Shared};
    let shared = Arc::new(Shared::default());
    let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    fs::write(&path, "window-max-count: ]\n").unwrap();
    let mut app = scripted_session(path.clone(), factory);
    app.handle(Input::Start).result.unwrap();
    fs::write(
        &path,
        format!("layouts: [tall]\ntiling-enabled: {tiling}\n"),
    )
    .unwrap();

    *shared.faults.fail_snapshot.lock().unwrap() = true;
    let answer = app.handle(Input::Reload);
    assert!(answer.result.is_err() && app.store.fault.is_none());
    assert!(answer.feedback.is_empty());
    assert!(app.handle(Input::Tick).feedback.is_empty());

    *shared.faults.fail_snapshot.lock().unwrap() = false;
    let told: Vec<_> = (0..3)
        .flat_map(|_| app.handle(Input::Tick).feedback)
        .map(|notice| notice.text)
        .collect();
    let expected = if tiling {
        "ui-config-back"
    } else {
        "ui-config-off"
    };
    assert_eq!(told, [app.localizer().text(expected)]);
}

/// Only the loop runs after the start: the notice comes with its own deadline, two seconds later,
/// and presentation mode has none.
#[test]
fn problem_notice_has_the_deadline_two_seconds_after_the_start() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    let start = app.clock.now();
    app.handle(Input::Start).result.unwrap();
    let due = Some(start + Duration::from_secs(2));
    assert_eq!(app.problems.deadline(false), due);
    assert_eq!(app.next_deadline(), due);
    app.state.presentation_mode = true;
    assert_ne!(app.next_deadline(), due);
}

/// A first use has no file, so nothing in it can be wrong.
#[test]
fn problem_notice_says_nothing_without_a_file() {
    let (_home, mut app) = session_with_config("");
    fs::remove_file(app.store.path()).unwrap();
    app.handle(Input::Reload).result.unwrap();
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    let mut told = app.handle(Input::Start).feedback;
    for _ in 0..4 {
        clock.advance(Duration::from_secs(1));
        told.extend(app.handle(Input::Tick).feedback);
    }
    assert!(told.iter().all(|notice| !notice.unasked), "{told:?}");
}

/// A save that the disk refuses says so in the notice and in the row, and the next good save
/// takes both away.
#[cfg(unix)]
#[test]
fn problem_notice_of_a_refused_write_names_the_disk_until_a_save_works() {
    use std::os::unix::fs::PermissionsExt as _;
    let (home, mut app) = session_with_config("");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    let folder = |mode| fs::set_permissions(home.path(), fs::Permissions::from_mode(mode)).unwrap();
    folder(0o500);
    if fs::write(home.path().join("probe"), "").is_ok() {
        folder(0o700);
        // The RPM build runs this as root, and root writes into any folder.
        assert!(
            rustix::process::geteuid().is_root(),
            "this user writes into a read-only folder, so the test cannot refuse a save"
        );
        return;
    }
    app.schedule_save();
    app.flush_scheduled_save(true);
    assert!(app.store.window_sizes_unsaved);
    let reason = app.store.last_write_failure.clone().unwrap();
    let model = crate::wiring::preferences_model(&app);
    assert_eq!(model.debug.last_write_failure, Some(reason));
    let mut told = app.handle(Input::Tick).feedback;
    told.retain(|notice| notice.unasked);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(
        told[0]
            .text
            .contains("The disk is full or the folder does not accept writes")
    );

    let mut try_again = || app.handle(Input::Preferences(PreferencesChange::SaveNow));
    let refused = try_again();
    refused.result.unwrap_err();
    assert!(refused.feedback.iter().all(|notice| !notice.unasked));
    folder(0o700);
    try_again().result.unwrap();
    assert!(!app.store.window_sizes_unsaved && app.store.last_write_failure.is_none());

    folder(0o500);
    let toggle = tessera_core::commands::Command::ToggleTiling;
    let _ = app.handle(Input::Command(toggle));
    clock.advance(Duration::from_secs(60));
    let _ = app.handle(Input::Tick);
    assert!(app.store.last_write_failure.is_some());
    assert!(!app.store.window_sizes_unsaved, "the retry is about tiling");
    folder(0o700);
}

/// The first arrangement fails by itself: the page learns of it at once, and a complete
/// arrangement that works takes the row away.
#[test]
fn a_failed_first_arrangement_shows_until_one_works() {
    use crate::wiring::session_helpers::scripted_session;
    use std::sync::Arc;
    use tessera_app_test_support::harness::{Factory, Shared};
    for recovery in [
        Input::Reload,
        Input::Preferences(PreferencesChange::ReevaluateWindows),
    ] {
        let shared = Arc::new(Shared::default());
        let factory: &'static Factory = Box::leak(Box::new(Factory(Arc::clone(&shared))));
        let dir = tempfile::tempdir().unwrap();
        let mut app = scripted_session(dir.path().join("tessera.yml"), factory);
        let row = |app: &crate::wiring::App| {
            crate::wiring::preferences_model(app)
                .debug
                .first_arrangement_failure
        };
        let _ = app.take_preferences_changes();
        *shared.faults.fail_snapshot.lock().unwrap() = true;
        app.handle(Input::Start).result.unwrap_err();
        assert!(row(&app).is_some());
        assert!(!app.take_preferences_changes().is_empty());
        *shared.faults.fail_snapshot.lock().unwrap() = false;
        app.handle(recovery.clone()).result.unwrap();
        assert_eq!(row(&app), None, "{recovery:?}");
    }
}

/// The row says what the parser says, as a reload of the same file does, without the path.
#[test]
fn problem_notice_of_a_broken_hand_edit_has_the_reason_of_the_parser() {
    let (_home, mut app) = session_with_config("");
    fs::write(app.store.path(), "layouts: [tall").unwrap();
    app.schedule_save();
    app.flush_scheduled_save(true);
    let row = app.store.last_write_failure.clone().unwrap();
    let error = app.handle(Input::Reload).result.unwrap_err();
    let reason = error.render_cause(app.localizer()).unwrap();
    assert!(row.contains("line 1"), "{row}");
    assert!(reason.ends_with(&row), "{row} | {reason}");
}

/// A valid value set in Preferences takes its line out of the list; the other line stays.
#[test]
fn problem_notice_list_gets_shorter_when_preferences_sets_a_valid_value() {
    let (_home, mut app) = session_with_config("language: klingon\nnot-a-setting: 1\n");
    let before = app.store.file_warnings.len();
    let change = PreferencesChange::SetLanguage(Some("de"));
    app.handle(Input::Preferences(change)).result.unwrap();
    assert_eq!(app.store.file_warnings.len(), before - 1);
    assert!(before > 1);
}

/// "Refresh diagnostics" on the text that Tessera holds does not read it into the session again.
#[test]
fn problem_notice_refresh_of_an_unchanged_file_reads_nothing() {
    let (_home, mut app) = session_with_config("window-margin-size: 5\n");
    app.store.config.window_margin_size = 17;
    let change = PreferencesChange::ReloadConfiguration;
    app.handle(Input::Preferences(change)).result.unwrap();
    assert_eq!(app.store.config.window_margin_size, 17);
}

/// "Register again" that works takes the refusal away, at once or when the system answers one
/// tick later.
#[test]
fn a_registration_that_works_clears_the_refusal() {
    use crate::wiring::session_helpers::{IsolatedFactory, Script, scripted_session};
    static SCRIPT: Script = Script::new();
    static FACTORY: IsolatedFactory = IsolatedFactory(Some(&SCRIPT));
    let dir = tempfile::tempdir().unwrap();
    let mut app = scripted_session(dir.path().join("tessera.yml"), &FACTORY);
    let refused = |app: &crate::wiring::App| {
        use tessera_ui::preferences::problems::{Problem, present_problems};
        present_problems(&crate::wiring::preferences_model(app)).contains(&Problem::Shortcuts)
    };
    for late in [false, true] {
        refuse_one_shortcut(&mut app);
        app.handle(Input::Tick).result.unwrap();
        assert!(
            refused(&app),
            "the first notice is told and the refusal stays"
        );
        *SCRIPT.shortcut_pending.lock().unwrap() = late.then(Vec::new);
        let change = PreferencesChange::RegisterShortcuts;
        let answer = app.handle(Input::Preferences(change));
        answer.result.unwrap();
        assert!(answer.feedback.is_empty(), "{:?}", answer.feedback);
        if late {
            app.handle(Input::Tick).result.unwrap();
        }
        assert!(!refused(&app), "late: {late}");
    }
}

/// The health card already says that the permission or the integration is missing: a start
/// without one of them is no failed first arrangement.
#[test]
fn problem_notice_leaves_a_missing_permission_or_integration_to_the_health_card() {
    use crate::wiring::session_helpers::scripted_session;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
    use tessera_app_test_support::harness::{Decorated, FULL_X11_OPERATIONS, Factory};
    use tessera_backend::{
        BackendError, BackendFactory, BackendOperation, BackendSlug, Probe, SessionDriver,
    };
    struct Refusing(BackendError, Arc<AtomicBool>);
    impl BackendFactory for Refusing {
        fn id(&self) -> BackendSlug {
            BackendSlug::new("xfwm4")
        }
        fn probe(&self) -> Probe {
            Probe::available(FULL_X11_OPERATIONS)
        }
        fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
            let (error, refuses) = (self.0.clone(), Arc::clone(&self.1));
            let driver = Factory(Default::default()).open(probe)?;
            Ok(Box::new(Decorated::new(driver).on_snapshot(move |inner| {
                if refuses.load(SeqCst) {
                    Err(error.clone())
                } else {
                    inner.snapshot()
                }
            })))
        }
    }
    let permission = BackendError::PermissionRequired {
        operation: BackendOperation::WindowMove,
    };
    for error in [permission, BackendError::NoInventory] {
        let refuses = Arc::new(AtomicBool::new(false));
        let factory: &'static Refusing =
            Box::leak(Box::new(Refusing(error.clone(), Arc::clone(&refuses))));
        let dir = tempfile::tempdir().unwrap();
        let mut app = scripted_session(dir.path().join("tessera.yml"), factory);
        refuses.store(true, SeqCst);
        let started = app.handle(Input::Start).result.is_ok();
        assert_eq!(started, error == BackendError::NoInventory);
        assert_eq!(app.problems.first_failure, None, "{error:?}");
    }
}

/// A window that did not answer at the start is named in words, not as a request that timed out.
#[test]
fn a_first_arrangement_without_an_answer_says_that_the_windows_stayed() {
    let (_home, mut app) = session_with_config("");
    let id = crate::message_ids::OPERATION_CONFIRMATION_TIMEOUT;
    app.record_first_failure(&crate::AppError::new(id));
    assert_eq!(
        app.problems.first_failure.as_deref(),
        Some("A window did not respond in time. The windows stayed where they were.")
    );
}

/// "Try again" on a file that is still broken names the line that is wrong now.
#[test]
fn trying_a_broken_file_again_names_the_line() {
    let (_home, mut app) = session_with_config("window-max-count: ]\n");
    let change = PreferencesChange::RetryConfiguration;
    let error = app.handle(Input::Preferences(change)).result.unwrap_err();
    assert_eq!(
        error.render(app.localizer()),
        "The file was read again. The error on line 3 is still there."
    );
}
#[test]
fn a_paused_session_has_no_deadline_in_the_past() {
    let (_home, mut app) = session_with_config("window-max-count: ]\n");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    app.handle(Input::Start).result.unwrap();
    for _ in 0..5 {
        clock.advance(Duration::from_secs(1));
        app.handle(Input::Tick).result.unwrap();
    }
    let now = app.clock.now();
    let next = app.next_deadline();
    assert!(
        next.is_none_or(|due| due > now),
        "{:?} behind now",
        next.map(|due| now - due)
    );
}

#[test]
fn an_unresolved_chord_does_not_schedule_a_notice_but_a_later_conflict_does() {
    let (_home, mut app) = session_with_config("window-max-count: 3\n");
    let binding = app.configured_shortcuts().unwrap().remove(0);
    app.shortcuts.registration = Some(vec![tessera_backend::BindingCollision {
        binding,
        owner: tessera_backend::BindingOwner::Unresolved {
            reason: tessera_backend::UnresolvedReason::KeysymUnmapped,
        },
    }]);
    // Presentation holds any scheduled notice so we can inspect the deadline.
    app.state.presentation_mode = true;
    app.tell_problems();
    assert!(app.problems.due.is_none());
    refuse_one_shortcut(&mut app);
    app.tell_problems();
    assert!(app.problems.due.is_some());
}

/// A file that cannot be read or understood pauses tiling; one that says nothing does not. No
/// kind of file is written.
#[rstest::rstest]
#[case::absent(None, false)]
#[case::empty(Some(Vec::new()), false)]
#[case::only_a_comment(Some(b"# mine\n".to_vec()), false)]
#[case::not_utf_8(Some(vec![0xff, 0xfe, 0x00, 0x41]), true)]
#[case::too_large(Some(b"# x\n".repeat(400_000)), true)]
#[case::cut_in_half(Some(b"layouts:\n  - tall\nfloating:\n  - {id: Ter".to_vec()), true)]
fn each_kind_of_file_pauses_or_not_and_stays_as_it_is(
    #[case] bytes: Option<Vec<u8>>,
    #[case] paused: bool,
) {
    use crate::wiring::session_helpers::{ISOLATED_FACTORY, scripted_session};
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tessera.yml");
    if let Some(bytes) = &bytes {
        fs::write(&path, bytes).unwrap();
    }
    let mut app = scripted_session(path.clone(), &ISOLATED_FACTORY);
    assert_eq!(app.store.fault.is_some(), paused);
    drop(app.handle(Input::Start));
    drop(app.handle(Input::Tick));
    app.handle(Input::Shutdown).result.unwrap();
    assert_eq!(fs::read(&path).ok(), bytes);
}

/// Another error takes the place of the first in the band, and the reader who deletes the file
/// and tries again gets the built-in values back.
#[test]
fn the_band_follows_the_error_and_a_deleted_file_can_be_tried_again() {
    use crate::wiring::config_store::fault::Place;
    let (_home, mut app) = session_with_config("window-max-count: ]\n");
    let path = app.store.path().to_owned();
    let title = |app: &crate::wiring::App| {
        let fault = app.store.fault.as_ref().unwrap();
        fault.title(app.localizer(), Place::Band)
    };
    let first = title(&app);
    fs::write(
        &path,
        "layouts: [tall]\nresize: 1\n\n\nwindow-max-count: ]\n",
    )
    .unwrap();
    let retry = Input::Preferences(PreferencesChange::RetryConfiguration);
    app.handle(retry.clone()).result.unwrap_err();
    assert_ne!(title(&app), first);
    fs::remove_file(&path).unwrap();
    app.handle(retry).result.unwrap();
    assert!(app.store.fault.is_none());
}

/// While the file is broken nothing can be saved, and the answer says that the file is why.
#[rstest::rstest]
#[case::save_now(Input::Preferences(PreferencesChange::SaveNow))]
#[case::profile_of_the_tray(Input::Tray(tessera_ui::tray::TrayAction::UseProfile(Some("work".into()))))]
fn a_broken_file_is_the_reason_of_a_refusal(#[case] input: Input) {
    let (_home, mut app) = session_with_config("window-max-count: ]\n");
    let refused = app.handle(input).result.unwrap_err();
    assert_eq!(refused.message_id(), tessera_i18n::ids::ERROR_CONFIG_PAUSED);
    assert_eq!(app.store.last_write_failure, None, "no disk failed");
}

#[test]
fn scheduled_writes_refresh_preferences_once_per_failure_transition() {
    use tessera_ui::SessionChange;

    let (_home, mut app) = session_with_config("");
    let path = app.store.path().to_owned();
    let original = fs::read(&path).unwrap();
    let config = app.config().clone();
    app.take_preferences_changes();

    for (blocked, expected) in [(true, 1), (false, 1), (false, 0)] {
        if blocked {
            fs::write(&path, "layouts: [tall").unwrap();
        } else {
            fs::write(&path, &original).unwrap();
        }
        app.schedule_save();
        app.flush_scheduled_save(true);
        assert_eq!(app.store.last_write_failure.is_some(), blocked);
        assert_eq!(app.config(), &config);
        let refreshes = (0..2)
            .filter(|_| {
                app.take_preferences_changes()
                    .contains(SessionChange::Values)
            })
            .count();
        assert_eq!(refreshes, expected, "blocked = {blocked}");
    }
}

/// The problem notices in the first `wait` seconds after the start.
fn told_at_start(
    app: &mut crate::wiring::App,
    clock: &FakeClock,
    wait: u64,
) -> Vec<tessera_ui::hud::HudNotice> {
    let mut told = app.handle(Input::Start).feedback;
    for _ in 0..wait {
        clock.advance(Duration::from_secs(1));
        told.extend(app.handle(Input::Tick).feedback);
    }
    told.retain(|notice| notice.unasked);
    told
}

#[test]
fn a_file_with_every_retired_key_starts_without_a_notice() {
    let text: String = tessera_config::RETIRED_KEYS
        .iter()
        .map(|key| format!("{key}: true\n"))
        .collect();
    assert!(!text.is_empty());
    let (_home, mut app) = session_with_config(&text);
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    assert_eq!(told_at_start(&mut app, &clock, 4), []);
    assert!(app.store.file_warnings.is_empty());
}

/// One notice for each name, over restarts; a name that left the file and came back is new.
#[test]
fn an_unknown_setting_is_told_once_and_not_at_every_start() {
    let state = tempfile::tempdir().unwrap();
    let file = state.path().join("state").join("told-settings.json");
    let start = |text: &str| {
        let (_home, mut app) = session_with_config(text);
        let clock = FakeClock::new();
        app.set_clock(Box::new(clock.clone()));
        app.problems = super::ProblemNotices::load(Some(file.clone()));
        told_at_start(&mut app, &clock, 4)
            .iter()
            .map(|notice| notice.text.contains("second"))
            .collect::<Vec<_>>()
    };
    assert_eq!(start("first: 1\n"), [false]);
    assert_eq!(start("first: 1\n"), [false; 0], "the next start is quiet");
    assert_eq!(start("first: 1\nsecond: 1\n"), [true], "only the new one");
    assert_eq!(start("second: 1\n"), [false; 0]);
    assert_eq!(start("first: 1\nsecond: 1\n"), [false], "it came back");
    assert_eq!(start("language: xx\n").len(), 1);
    assert_eq!(
        start("\nlanguage: xx\n"),
        [false; 0],
        "the line is not news"
    );
    assert_eq!(start("language: yy\n").len(), 1, "another wrong value");
}

/// What the file still has from an earlier start is not in use either.
#[test]
fn a_notice_beside_a_setting_told_before_does_not_say_that_the_rest_is_in_use() {
    let state = tempfile::tempdir().unwrap();
    let file = state.path().join("told-settings.json");
    for (text, says) in [("first: 1\n", true), ("first: 1\nsecond: 1\n", false)] {
        let (_home, mut app) = session_with_config(text);
        assert!(app.handle(Input::Language("en".into())).feedback.is_empty());
        let clock = FakeClock::new();
        app.set_clock(Box::new(clock.clone()));
        app.problems = super::ProblemNotices::load(Some(file.clone()));
        let told = told_at_start(&mut app, &clock, 4);
        assert_eq!(told.len(), 1);
        let rest = "The other settings are in use.";
        assert_eq!(told[0].text.contains(rest), says, "{}", told[0].text);
    }
}

/// The first page and the page about the permission stay free: the notice comes when they are gone.
#[test]
fn a_problem_notice_waits_for_the_first_page_to_close() {
    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    app.welcome_visible = true;
    assert!(app.handle(Input::Start).feedback.is_empty());
    let notice_due = app.clock.now() + tessera_core::timing::START_NOTICE_WAIT;
    assert_ne!(app.next_deadline(), Some(notice_due));
    clock.advance(Duration::from_secs(5));
    app.welcome_visible = false;
    assert_eq!(app.handle(Input::Tick).feedback, []);
    clock.advance(tessera_core::timing::START_NOTICE_WAIT);
    let told = app.handle(Input::Tick).feedback;
    assert_eq!(told.iter().filter(|notice| notice.unasked).count(), 1);
}

/// Keep a pending warning off the permission page, then give it its own turn once.
#[test]
fn a_problem_notice_waits_for_the_permission_page_to_close() {
    use tessera_backend::{
        BackendError, BackendFactory, BackendOperation, BackendRegistry, BackendSlug,
        PermissionStatus, Probe, SessionDriver,
    };
    use tessera_backend_test_support::fake_backend::ISOLATED_FACTORY;

    struct Denied;
    impl BackendFactory for Denied {
        fn id(&self) -> BackendSlug {
            ISOLATED_FACTORY.id()
        }
        fn probe(&self) -> Probe {
            Probe::available(
                ISOLATED_FACTORY
                    .probe()
                    .operations()
                    .without(BackendOperation::WindowMove),
            )
        }
        fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
            ISOLATED_FACTORY.open(probe)
        }
        fn permission_status(&self) -> PermissionStatus {
            PermissionStatus::Missing
        }
    }

    let (_home, mut app) = session_with_config("not-a-setting: 1\n");
    let permitted = std::mem::replace(
        &mut app.backend,
        BackendRegistry::new()
            .register(&Denied)
            .select_diagnostic()
            .unwrap(),
    );
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    let wait = tessera_core::timing::START_NOTICE_WAIT;
    let reports_setting = |reply: crate::wiring::Handled| {
        reply
            .feedback
            .into_iter()
            .filter(|notice| notice.unasked && notice.text.contains("not-a-setting"))
            .count()
    };
    assert!(app.accessibility_withheld());
    assert_eq!(reports_setting(app.handle(Input::Start)), 0);
    clock.advance(wait);
    assert_eq!(
        reports_setting(app.handle(Input::Tick)),
        0,
        "the permission page owns the screen"
    );

    app.backend = permitted;
    assert_eq!(
        reports_setting(app.handle(Input::Tick)),
        0,
        "the notice gets a new delay"
    );
    clock.advance(wait);
    assert_eq!(reports_setting(app.handle(Input::Tick)), 1);
    clock.advance(wait);
    assert_eq!(reports_setting(app.handle(Input::Tick)), 0);
}

/// The first page waits for an integration that is missing. A disk that takes no save is told all
/// the same, whether the user answered from elsewhere or not.
#[rstest::rstest]
#[case::answered(true)]
#[case::not_answered(false)]
fn a_first_page_that_cannot_open_holds_no_notice_back(#[case] answered: bool) {
    use tessera_ui::preferences::WelcomePress;
    let (_home, mut app) = session_with_config("");
    let clock = FakeClock::new();
    app.set_clock(Box::new(clock.clone()));
    app.handle(Input::Start).result.unwrap();
    app.first_question = true;
    app.state.validity.invalidate();
    app.wait_for_welcome_at_login();
    assert!(app.login_pending);
    assert!(!app.welcome().unwrap().can_arrange);
    if answered {
        let press = PreferencesChange::PressWelcome(WelcomePress::NotNow);
        app.handle(Input::Preferences(press)).result.unwrap();
    }
    app.store.last_write_failure = Some("disk full".into());
    app.problems.found(clock.now());
    clock.advance(Duration::from_secs(3));
    let told = app.handle(Input::Tick).feedback;
    assert_eq!(told.iter().filter(|notice| notice.unasked).count(), 1);
}
