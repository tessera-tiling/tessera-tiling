// SPDX-License-Identifier: GPL-3.0-or-later
//! The rule editors' side of the pick: the single `App::handle` entry
//! point, the floating rule a pick becomes, and `wiring::click_picker`.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tessera_app::wiring::{App, Input, PickState};
use tessera_backend::{BackendEvent, WindowId, WindowMetadata};

use super::mousepad_row;

use crate::window_pick::common;
use crate::window_pick::fake::{deliver, picking_session, refusable_picking_session};

/// The metadata of the mousepad window the pick tests choose.
fn mousepad() -> WindowMetadata {
    WindowMetadata {
        title: "notes.txt".into(),
        instance: "mousepad".into(),
        class: "Mousepad".into(),
        app_names: vec!["Mousepad".into()],
        ..WindowMetadata::default()
    }
}

/// The rule editors reach the pick only through `App::handle`:
/// `BeginPick` starts it, and `TakePick` says it still runs, then hands
/// out the ended pick once.
#[test]
fn the_editors_start_and_collect_a_pick_through_the_single_entry_point() {
    use tessera_app::wiring::{Input, Reply};
    use tessera_ui::preferences::ClickPickOutcome;

    let (mut session, shared, _dir) = picking_session();
    shared
        .metadata
        .lock()
        .unwrap()
        .insert(WindowId::new(2), mousepad());

    let started = session.handle(Input::BeginPick);
    assert_eq!(started.result, Ok(Reply::Applied));
    assert_eq!(common::count(&shared.take(), "pick:begin"), 1);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickRunning)
    );

    deliver(
        &mut session,
        &shared,
        BackendEvent::WindowPicked {
            window: WindowId::new(2),
        },
    );
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Picked(Box::new(
            mousepad_row(Some("Mousepad"), Some((500, 800)), Some("notes.txt"))
        ))))
    );
    assert_eq!(session.pick_state(), PickState::Idle);
    assert_eq!(
        session.handle(Input::TakePick).result,
        Ok(Reply::PickEnded(ClickPickOutcome::Cancelled)),
        "an ended pick is handed out once"
    );
}

/// A picked window becomes a floating rule through the editors' own change
/// path, and that rule is what the YAML file holds afterwards.
#[test]
fn a_picked_window_becomes_a_floating_rule_on_disk() {
    use tessera_app::wiring::{Reply, preferences_model};
    use tessera_core::rules::literal_class_pattern;
    use tessera_ui::preferences::{ClickPickOutcome, PreferencesChange, floating_rule_fields};

    let (mut session, shared, dir) = picking_session();
    shared.metadata.lock().unwrap().insert(
        WindowId::new(42),
        WindowMetadata {
            title: "GNU Image Manipulation Program".into(),
            instance: "gimp-2.10".into(),
            class: "Gimp".into(),
            ..WindowMetadata::default()
        },
    );
    assert_eq!(session.handle(Input::BeginPick).result, Ok(Reply::Applied));
    deliver(
        &mut session,
        &shared,
        BackendEvent::WindowPicked {
            window: WindowId::new(42),
        },
    );
    let Ok(Reply::PickEnded(ClickPickOutcome::Picked(row))) =
        session.handle(Input::TakePick).result
    else {
        panic!("the pick must end with the picked window");
    };

    let mut model = preferences_model(&session);
    model
        .floating
        .add_application(literal_class_pattern(&row.app));
    let rules = floating_rule_fields(
        &model.floating,
        (
            model.floating.float_small_windows,
            model.floating.small_window_threshold,
        ),
    );
    common::apply_change(&mut session, PreferencesChange::SetRules(rules)).unwrap();

    assert!(
        session
            .config()
            .floating
            .iter()
            .any(|rule| rule.bundle_id == "Gimp"),
        "the picked application must be a floating rule in memory"
    );
    let on_disk = tessera_config::load_config(&dir.path().join("tessera.yml"))
        .unwrap()
        .0;
    assert!(
        on_disk.floating.iter().any(|rule| rule.bundle_id == "Gimp"),
        "the picked application must be a floating rule on disk"
    );
}

/// The session picker the rule editors use (`wiring::click_picker`), over the
/// fake backend that can pick.
mod session_picker {
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    use super::{mousepad, mousepad_row};
    use tessera_app::wiring::click_picker;
    use tessera_settings::NotificationStyle;
    use tessera_ui::Notifier;
    use tessera_ui::preferences::{ClickPickOutcome, WindowPicker};

    use super::*;

    /// The picker over a session, with its timers.
    struct Rig {
        picker: Rc<dyn WindowPicker>,
        session: Rc<RefCell<App>>,
        shared: Arc<common::Shared>,
        refuse: Arc<AtomicBool>,
        runtime: common::FakeRuntime,
        _dir: tempfile::TempDir,
    }

    impl Rig {
        fn new() -> Self {
            let (session, shared, refuse, dir) = refusable_picking_session();
            let runtime = common::FakeRuntime::default();
            let notifier = Notifier::with_strategies(
                NotificationStyle::Hud,
                Rc::new(common::Silent),
                Rc::new(common::Silent),
            );
            let session = Rc::new(RefCell::new(session));
            let picker = click_picker(
                &session,
                &runtime.handle(),
                &Rc::new(Cell::new("en")),
                &Rc::new(RefCell::new(notifier)),
            )
            .expect("a backend with the picker facet offers the pick");
            Self {
                picker,
                session,
                shared,
                refuse,
                runtime,
                _dir: dir,
            }
        }

        /// Starts a pick for an editor; the outcomes it receives pile up in
        /// the returned cell.
        fn begin(
            &self,
        ) -> (
            Result<(), tessera_ui::PickStartError>,
            Rc<RefCell<Vec<ClickPickOutcome>>>,
        ) {
            let outcomes = Rc::new(RefCell::new(Vec::new()));
            let result = self.picker.begin(Box::new({
                let outcomes = Rc::clone(&outcomes);
                move |outcome| outcomes.borrow_mut().push(outcome)
            }));
            (result, outcomes)
        }

        /// Fires the check the picker registered; `true` while it wants to run.
        fn tick(&self) -> bool {
            let mut registrations = self.runtime.0.borrow_mut();
            assert_eq!(registrations.polls.len(), 1, "one check runs for the pick");
            (registrations.polls[0])()
        }

        fn registered_checks(&self) -> usize {
            self.runtime.0.borrow().polls.len()
        }

        fn backend_reports(&self, event: BackendEvent) {
            deliver(&mut self.session.borrow_mut(), &self.shared, event);
        }
    }

    #[test]
    fn two_editors_waiting_on_one_pick_both_get_the_outcome() {
        let rig = Rig::new();
        let window = WindowId::new(2);
        rig.shared
            .metadata
            .lock()
            .unwrap()
            .insert(window, mousepad());

        let (first, first_outcomes) = rig.begin();
        let (second, second_outcomes) = rig.begin();
        assert_eq!((first, second), (Ok(()), Ok(())));
        assert_eq!(
            common::count(&rig.shared.take(), "pick:begin"),
            1,
            "the second editor waits for the pick that runs"
        );
        assert_eq!(rig.registered_checks(), 1, "one check serves both editors");
        assert!(rig.tick(), "the pick still runs");
        assert!(first_outcomes.borrow().is_empty() && second_outcomes.borrow().is_empty());

        rig.backend_reports(BackendEvent::WindowPicked { window });
        assert!(!rig.tick(), "the check ends with the pick");
        let picked = vec![ClickPickOutcome::Picked(Box::new(mousepad_row(
            Some("Mousepad"),
            Some((500, 800)),
            Some("notes.txt"),
        )))];
        assert_eq!(*first_outcomes.borrow(), picked);
        assert_eq!(*second_outcomes.borrow(), picked);
    }

    #[test]
    fn the_check_stops_once_the_pick_ends() {
        let rig = Rig::new();
        let (started, outcomes) = rig.begin();
        assert_eq!(started, Ok(()));

        assert!(rig.tick());
        assert!(rig.tick(), "it keeps checking while the pick runs");
        rig.backend_reports(BackendEvent::PickCancelled);
        assert!(!rig.tick(), "it stops when the pick ends");
        assert_eq!(*outcomes.borrow(), [ClickPickOutcome::Cancelled]);

        // The outcome is handed out once; the next pick has its own check.
        let (again, second) = rig.begin();
        assert_eq!(again, Ok(()));
        assert_eq!(rig.registered_checks(), 2);
        assert!(second.borrow().is_empty());
        assert_eq!(
            outcomes.borrow().len(),
            1,
            "the first editor is not told twice"
        );
    }

    #[test]
    fn a_busy_session_is_retried_not_dropped() {
        let rig = Rig::new();
        let (_, outcomes) = rig.begin();
        rig.backend_reports(BackendEvent::PickCancelled);

        // The poll loop holds the session when the check fires.
        let held = rig.session.borrow_mut();
        assert!(rig.tick(), "the check comes back");
        assert!(outcomes.borrow().is_empty());
        drop(held);

        assert!(!rig.tick());
        assert_eq!(*outcomes.borrow(), [ClickPickOutcome::Cancelled]);
    }

    #[test]
    fn an_idle_session_cancels_the_waiting_editors() {
        let rig = Rig::new();
        let (_, outcomes) = rig.begin();
        // Something else took the finished pick, so nothing runs and nothing
        // ended: no editor keeps waiting.
        rig.backend_reports(BackendEvent::PickCancelled);
        assert_eq!(
            rig.session.borrow_mut().handle(Input::TakePick).result,
            Ok(tessera_app::wiring::Reply::PickEnded(
                ClickPickOutcome::Cancelled
            ))
        );

        assert!(!rig.tick());
        assert_eq!(*outcomes.borrow(), [ClickPickOutcome::Cancelled]);
    }

    #[test]
    fn an_editor_that_leaves_cancels_the_running_pick() {
        let rig = Rig::new();
        let (_, outcomes) = rig.begin();
        rig.shared.take();

        rig.picker.cancel();

        assert_eq!(common::count(&rig.shared.take(), "pick:cancel"), 1);
        rig.backend_reports(BackendEvent::PickCancelled);
        assert!(!rig.tick());
        assert_eq!(*outcomes.borrow(), [ClickPickOutcome::Cancelled]);
    }

    #[test]
    fn a_cancel_that_meets_a_busy_session_is_sent_on_the_next_check() {
        let rig = Rig::new();
        let _waiting = rig.begin();
        rig.shared.take();

        let held = rig.session.borrow_mut();
        rig.picker.cancel();
        drop(held);
        assert_eq!(common::count(&rig.shared.take(), "pick:cancel"), 0);
        assert_eq!(rig.registered_checks(), 2, "the cancel waits for a check");

        let mut registrations = rig.runtime.0.borrow_mut();
        assert!(
            !(registrations.polls[1])(),
            "the retry stops once it is sent"
        );
        drop(registrations);
        assert_eq!(common::count(&rig.shared.take(), "pick:cancel"), 1);
    }

    #[test]
    fn a_failed_begin_leaves_no_waiter() {
        let rig = Rig::new();
        rig.refuse.store(true, Ordering::SeqCst);

        let (refused, refused_outcomes) = rig.begin();
        let reason = refused.expect_err("the backend refused the pick");
        assert!(matches!(&reason, tessera_ui::PickStartError::Failed(_)));
        assert!(
            reason.to_string().contains("window_pick"),
            "the reason is the backend's: {reason}"
        );
        assert_eq!(
            rig.registered_checks(),
            0,
            "no check runs for a refused pick"
        );
        assert_eq!(rig.session.borrow().pick_state(), PickState::Idle);

        // The next pick starts a check of its own, and the editor that was
        // refused is never called.
        rig.refuse.store(false, Ordering::SeqCst);
        let (started, outcomes) = rig.begin();
        assert_eq!(started, Ok(()));
        assert_eq!(rig.registered_checks(), 1);
        rig.backend_reports(BackendEvent::PickCancelled);
        assert!(!rig.tick());
        assert_eq!(*outcomes.borrow(), [ClickPickOutcome::Cancelled]);
        assert!(refused_outcomes.borrow().is_empty());
    }
}
