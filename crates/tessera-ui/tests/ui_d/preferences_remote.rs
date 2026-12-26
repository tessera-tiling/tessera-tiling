// SPDX-License-Identifier: GPL-3.0-or-later
//! The remote preferences session: a window in another process reads the model and sends its
//! changes through the controller, which stays the single owner of the state.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::ChangeFailure;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::remote::{LoopbackLink, PreferencesService, RemoteSession};
use tessera_ui::preferences::wire::WIRE_VERSION;
use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

/// A controller that applies the changes the test needs to a model it owns.
fn controller() -> (Rc<RefCell<PreferencesModel>>, PreferencesService) {
    let model = Rc::new(RefCell::new(PreferencesModel::new(
        &Localizer::with_locale("en"),
    )));
    let service = PreferencesService::new(
        {
            let model = Rc::clone(&model);
            Rc::new(move || model.borrow().clone())
        },
        {
            let model = Rc::clone(&model);
            Rc::new(move |change| apply(&mut model.borrow_mut(), &change))
        },
    );
    (model, service)
}

/// The controller's own rules, shared by the in-process path and the controller behind the wire.
fn apply(model: &mut PreferencesModel, change: &PreferencesChange) -> Result<(), ChangeFailure> {
    match change {
        PreferencesChange::SetMainPaneCount(count) if *count > 9 => {
            Err(ChangeFailure::Rejected("at most nine".to_owned()))
        }
        PreferencesChange::SetMainPaneCount(count) => {
            model.main_pane_count = *count;
            Ok(())
        }
        PreferencesChange::SetTilingEnabled(on) => {
            model.tiling_enabled = *on;
            Ok(())
        }
        _ => Ok(()),
    }
}

fn changes() -> Vec<PreferencesChange> {
    vec![
        PreferencesChange::SetMainPaneCount(3),
        PreferencesChange::SetMainPaneCount(12),
        PreferencesChange::SetTilingEnabled(true),
        PreferencesChange::Quit,
    ]
}

#[test]
fn a_change_through_the_remote_path_gives_the_model_and_answer_of_the_in_process_path() {
    let (local_model, _) = controller();
    let local: Vec<_> = changes()
        .iter()
        .map(|change| apply(&mut local_model.borrow_mut(), change))
        .collect();

    let (remote_model, service) = controller();
    let mut session = RemoteSession::connect(LoopbackLink::new(service)).expect("connects");
    let remote: Vec<_> = changes()
        .into_iter()
        .map(|change| session.apply(change).expect("the link answers"))
        .collect();

    assert_eq!(remote, local, "the same answer to every change");
    assert_eq!(*remote_model.borrow(), *local_model.borrow());
    assert_eq!(
        session.model(),
        &*local_model.borrow(),
        "the window holds the same model"
    );
}

#[test]
fn the_window_starts_from_the_snapshot_of_the_controller() {
    let (model, service) = controller();
    model.borrow_mut().main_pane_count = 5;
    let session = RemoteSession::connect(LoopbackLink::new(service)).expect("connects");
    assert_eq!(session.model().main_pane_count, 5);
}

#[test]
fn a_change_the_controller_made_elsewhere_reaches_the_window_as_an_update() {
    let (model, service) = controller();
    let mut session = RemoteSession::connect(LoopbackLink::new(service)).expect("connects");
    model.borrow_mut().tiling_enabled = true;
    session.refresh().expect("the controller answers");
    assert!(session.model().tiling_enabled);
}

#[test]
fn a_link_that_speaks_another_version_is_refused_at_connect() {
    let (_, service) = controller();
    let link = LoopbackLink::with_reply_rewriter(service, |line| {
        line.replacen(&format!("\"version\":{WIRE_VERSION}"), "\"version\":99", 1)
    });
    assert!(RemoteSession::connect(link).is_err());
}

#[test]
fn a_subscription_is_answered_with_the_model_and_marks_the_connection() {
    use tessera_ui::preferences::remote::{
        ClientMessage, ServerMessage, decode_server, encode_client,
    };
    let (model, service) = controller();
    model.borrow_mut().main_pane_count = 4;
    let reply = service
        .handle(&encode_client(&ClientMessage::Subscribe))
        .expect("a request");
    assert!(reply.subscribes);
    assert!(
        !service
            .handle(&encode_client(&ClientMessage::Snapshot))
            .expect("a request")
            .subscribes
    );
    let ServerMessage::Model(pushed) = decode_server(&reply.line).expect("the model") else {
        panic!("a model");
    };
    assert_eq!(pushed.main_pane_count, 4);
}

#[test]
fn a_pushed_update_replaces_the_model_of_the_window() {
    use tessera_ui::preferences::remote::Push;
    let (model, service) = controller();
    let mut session = RemoteSession::connect(LoopbackLink::new(service.clone())).expect("connects");
    model.borrow_mut().tiling_enabled = true;
    let pushed = session.accept(&service.update_line()).expect("a push");
    assert_eq!(pushed, Push::Model);
    assert!(session.model().tiling_enabled);
}

#[test]
fn an_activation_is_a_push_that_leaves_the_model_alone() {
    use tessera_ui::preferences::remote::{PreferencesService, Push};
    let (_, service) = controller();
    let mut session = RemoteSession::connect(LoopbackLink::new(service.clone())).expect("connects");
    let before = session.model().clone();
    let pushed = session
        .accept(&PreferencesService::activate_line(Some(
            SectionId::Shortcuts,
        )))
        .expect("a push");
    assert_eq!(pushed, Push::Activate(Some(SectionId::Shortcuts)));
    assert_eq!(session.model(), &before);
}

#[test]
fn a_push_of_another_version_is_refused() {
    let (_, service) = controller();
    let mut session = RemoteSession::connect(LoopbackLink::new(service.clone())).expect("connects");
    let line =
        service
            .update_line()
            .replacen(&format!("\"version\":{WIRE_VERSION}"), "\"version\":99", 1);
    assert!(session.accept(&line).is_err());
}

mod capabilities {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    use tessera_i18n::Localizer;
    use tessera_ui::integration::{
        IntegrationAction, IntegrationError, IntegrationFault, IntegrationHandle, IntegrationKind,
        IntegrationOutcome, IntegrationProvider, IntegrationState, IntegrationStatus,
    };
    use tessera_ui::preferences::remote::{LoopbackLink, PreferencesService, Push, RemoteSession};
    use tessera_ui::preferences::{
        ClickPickOutcome, OpenWindows, PickStartError, PreferencesModel, WindowPicker,
    };

    fn bare_service() -> (Rc<RefCell<PreferencesModel>>, PreferencesService) {
        let model = Rc::new(RefCell::new(PreferencesModel::new(
            &Localizer::with_locale("en"),
        )));
        let service = PreferencesService::new(
            {
                let model = Rc::clone(&model);
                Rc::new(move || model.borrow().clone())
            },
            Rc::new(|_| Ok(())),
        );
        (model, service)
    }

    #[test]
    fn the_open_windows_of_the_controller_reach_the_window() {
        let (_, service) = bare_service();
        let service = service.with_open_windows(Rc::new(|| OpenWindows::Failed("no list".into())));
        let mut session = RemoteSession::connect(LoopbackLink::new(service)).expect("connects");
        assert_eq!(
            session.open_windows().expect("answers"),
            OpenWindows::Failed("no list".into())
        );
    }

    #[test]
    fn a_service_without_a_window_list_says_unsupported() {
        let (_, service) = bare_service();
        let mut session = RemoteSession::connect(LoopbackLink::new(service)).expect("connects");
        assert_eq!(
            session.open_windows().expect("answers"),
            OpenWindows::Unsupported
        );
    }

    type PickDone = Box<dyn FnOnce(ClickPickOutcome)>;

    struct Picker {
        done: RefCell<Option<PickDone>>,
        refuse: bool,
        cancelled: RefCell<u32>,
    }

    impl WindowPicker for Picker {
        fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
            if self.refuse {
                return Err(PickStartError::Unsupported);
            }
            *self.done.borrow_mut() = Some(done);
            Ok(())
        }

        fn cancel(&self) {
            *self.cancelled.borrow_mut() += 1;
        }
    }

    fn picker(refuse: bool) -> Rc<Picker> {
        Rc::new(Picker {
            done: RefCell::default(),
            refuse,
            cancelled: RefCell::default(),
        })
    }

    #[test]
    fn a_pick_runs_in_the_controller_and_its_outcome_comes_back_as_a_push() {
        let (_, service) = bare_service();
        let picker = picker(false);
        let service = service.with_picker(Rc::clone(&picker) as Rc<dyn WindowPicker>);
        let mut session =
            RemoteSession::connect(LoopbackLink::new(service.clone())).expect("connects");
        assert_eq!(session.pick_begin().expect("answers"), Ok(()));
        let done = picker.done.borrow_mut().take().expect("the pick began");
        done(ClickPickOutcome::Cancelled);
        let lines = service.drain_outbox();
        assert_eq!(lines.len(), 1);
        let pushed = session.accept(&lines[0]).expect("a push");
        assert_eq!(pushed, Push::Picked(ClickPickOutcome::Cancelled));
        assert!(
            service.drain_outbox().is_empty(),
            "the outcome is sent once"
        );
    }

    #[test]
    fn a_refused_pick_start_and_a_cancel_reach_the_controllers_picker() {
        let (_, service) = bare_service();
        let refusing = service
            .clone()
            .with_picker(picker(true) as Rc<dyn WindowPicker>);
        let mut session = RemoteSession::connect(LoopbackLink::new(refusing)).expect("connects");
        assert_eq!(
            session.pick_begin().expect("answers"),
            Err(PickStartError::Unsupported)
        );
        let none = RemoteSession::connect(LoopbackLink::new(service.clone()))
            .expect("connects")
            .pick_begin()
            .expect("answers");
        assert_eq!(none, Err(PickStartError::Unsupported), "no picker, no pick");

        let picker = picker(false);
        let with = service.with_picker(Rc::clone(&picker) as Rc<dyn WindowPicker>);
        let mut session = RemoteSession::connect(LoopbackLink::new(with)).expect("connects");
        session.pick_cancel().expect("answers");
        assert_eq!(*picker.cancelled.borrow(), 1);
    }

    fn confirmed(action: IntegrationAction) -> tessera_ui::integration::Confirmed {
        let state = match action {
            IntegrationAction::Install => IntegrationState::Absent,
            IntegrationAction::Remove => IntegrationState::Connected,
        };
        let mut flow = tessera_ui::integration::IntegrationFlow::default();
        flow.request(action, &state).expect("offered");
        flow.confirm().expect("a prompt is open")
    }

    /// A connection straight into the controller's provider, on the calling thread.
    struct DirectLink(Arc<dyn IntegrationProvider>);

    impl tessera_ui::preferences::remote::Link for DirectLink {
        fn call(&mut self, _id: u64, line: &str) -> std::io::Result<String> {
            tessera_ui::preferences::remote::integration_reply(Some(self.0.as_ref()), line)
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "not an integration request",
                    )
                })
        }
    }

    struct Provider {
        applied: Mutex<Vec<IntegrationAction>>,
    }

    fn status() -> IntegrationStatus {
        IntegrationStatus {
            kind: IntegrationKind::new(
                tessera_i18n::ids::UI_INTEGRATION_STATE_CONNECTED,
                tessera_i18n::ids::UI_INTEGRATION_STATE_CONNECTED,
                tessera_i18n::ids::UI_INTEGRATION_STATE_CONNECTED,
            ),
            state: IntegrationState::Absent,
            location: "/data/ext".to_owned(),
        }
    }

    impl IntegrationProvider for Provider {
        fn status(&self) -> IntegrationStatus {
            status()
        }

        fn apply(
            &self,
            confirmed: tessera_ui::integration::Confirmed,
        ) -> Result<IntegrationOutcome, IntegrationError> {
            self.applied.lock().unwrap().push(confirmed.action());
            match confirmed.action() {
                IntegrationAction::Install => Ok(IntegrationOutcome::NextLogin),
                IntegrationAction::Remove => Err(IntegrationError {
                    fault: IntegrationFault::Files,
                    detail: "denied".to_owned(),
                }),
            }
        }
    }

    #[test]
    fn the_integration_rows_run_in_the_controller_through_the_window() {
        let provider = Arc::new(Provider {
            applied: Mutex::default(),
        });
        let model = Rc::new(RefCell::new(PreferencesModel::new(
            &Localizer::with_locale("en"),
        )));
        model.borrow_mut().debug.integration = Some(IntegrationHandle::new(
            Arc::clone(&provider) as Arc<dyn IntegrationProvider>
        ));
        let service = PreferencesService::new(
            {
                let model = Rc::clone(&model);
                Rc::new(move || model.borrow().clone())
            },
            Rc::new(|_| Ok(())),
        );
        let remote = tessera_ui::preferences::remote::RemoteIntegration::new(DirectLink(
            Arc::clone(&provider) as Arc<dyn IntegrationProvider>,
        ));
        let remote: Arc<dyn IntegrationProvider> = Arc::new(remote);
        let mut session = RemoteSession::connect(LoopbackLink::new(service)).expect("connects");
        session.attach_integration(Arc::clone(&remote));

        let handle = session
            .model()
            .debug
            .integration
            .clone()
            .expect("the window offers the integration row");
        assert_eq!(handle.status(), &status());
        let install = confirmed(IntegrationAction::Install);
        assert_eq!(remote.apply(install), Ok(IntegrationOutcome::NextLogin));
        let remove = confirmed(IntegrationAction::Remove);
        assert_eq!(
            remote.apply(remove),
            Err(IntegrationError {
                fault: IntegrationFault::Files,
                detail: "denied".to_owned()
            })
        );
        assert_eq!(
            *provider.applied.lock().unwrap(),
            vec![IntegrationAction::Install, IntegrationAction::Remove]
        );
    }

    /// A link that answers one request and fails every later one.
    struct FailingLink {
        provider: Arc<dyn IntegrationProvider>,
        answered: bool,
    }

    impl tessera_ui::preferences::remote::Link for FailingLink {
        fn call(&mut self, _id: u64, line: &str) -> std::io::Result<String> {
            if self.answered {
                return Err(std::io::Error::other("the controller went away"));
            }
            self.answered = true;
            tessera_ui::preferences::remote::integration_reply(Some(self.provider.as_ref()), line)
                .ok_or_else(|| {
                    std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        "not an integration request",
                    )
                })
        }
    }

    #[test]
    fn a_fresh_read_of_the_integration_answers_nothing_when_the_link_fails() {
        let provider = Arc::new(Provider {
            applied: Mutex::default(),
        });
        let remote = tessera_ui::preferences::remote::RemoteIntegration::new(FailingLink {
            provider: Arc::clone(&provider) as Arc<dyn IntegrationProvider>,
            answered: false,
        });
        assert_eq!(remote.status(), status(), "the first read answers");
        assert_eq!(
            remote.status().state,
            IntegrationState::Absent,
            "a later read still shows the last good state"
        );
        assert!(
            remote.fresh_status().is_none(),
            "a failed read has no fresh state"
        );
    }
}
