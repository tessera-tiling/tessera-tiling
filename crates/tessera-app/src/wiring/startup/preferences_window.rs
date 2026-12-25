// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences-only process (`tessera --preferences-window`): a client of the running
//! controller. It takes no single-instance claim and opens no backend session; the model comes
//! from the controller as a snapshot and updates, every change goes back through the
//! controller's own change path, and the process ends when the window closes or the controller
//! goes away.

use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::remote::{Link, Push, RemoteIntegration, RemoteSession};
use tessera_ui::preferences::{
    ClickPickOutcome, OpenWindows, PickStartError, PreferencesChange, PreferencesModel,
    WindowPicker,
};
use tessera_ui::{ActionBus, ApplicationHandle, ChangeFailure};

use crate::platform::control::{
    PreferencesLink, START_WAIT, connect_preferences_link, connect_preferences_session,
};
use crate::wiring::PREFERENCES_ACTION;
use crate::{AppError, message_ids};

/// How long the window waits for the controller to accept its session at start.
const CONNECT_WAIT: Duration = Duration::from_secs(5);
const CONNECT_RETRY: Duration = Duration::from_millis(100);
/// How often the window looks for what the controller pushed.
const PUMP_INTERVAL: Duration = Duration::from_millis(100);

type Shared<L> = Rc<RefCell<RemoteSession<L>>>;

/// Sends `change` through the controller. A controller that cannot be reached is the failure
/// the window shows for any value it could not save, in the window's language.
fn remote_change<L: Link>(
    session: &Shared<L>,
    change: PreferencesChange,
) -> Result<(), ChangeFailure> {
    let sent = session.borrow_mut().apply(change);
    match sent {
        Ok(answer) => answer,
        Err(error) => {
            let locale = session.borrow().model().locale;
            Err(ChangeFailure::NotSaved {
                message: Localizer::with_locale(locale).text("ui-feedback-not-saved"),
                detail: error.to_string(),
            })
        }
    }
}

/// What reached the window since the last pump; `Err` when the controller is gone.
fn pump<L: Link>(
    session: &Shared<L>,
) -> Result<Vec<Push>, tessera_ui::preferences::remote::RemoteError> {
    session.borrow_mut().poll()
}

/// What runs once when the pick ends.
type PickDone = Box<dyn FnOnce(ClickPickOutcome)>;

/// The pick by click of the rule editors, run by the controller: the window asks it to begin
/// and takes the outcome the controller pushes.
struct RemotePicker<L: Link> {
    session: Shared<L>,
    done: RefCell<Option<PickDone>>,
}

impl<L: Link> RemotePicker<L> {
    /// The controller says the pick ended.
    fn finish(&self, outcome: ClickPickOutcome) {
        let done = self.done.borrow_mut().take();
        if let Some(done) = done {
            done(outcome);
        }
    }
}

impl<L: Link> WindowPicker for RemotePicker<L> {
    fn begin(&self, done: Box<dyn FnOnce(ClickPickOutcome)>) -> Result<(), PickStartError> {
        *self.done.borrow_mut() = Some(done);
        let started = self.session.borrow_mut().pick_begin();
        let refused = match started {
            Ok(Ok(())) => return Ok(()),
            Ok(Err(refusal)) => refusal,
            Err(error) => PickStartError::Failed(error.to_string()),
        };
        self.done.borrow_mut().take();
        Err(refused)
    }

    fn cancel(&self) {
        let _ = self.session.borrow_mut().pick_cancel();
    }
}

/// Connects to the controller, retrying while it starts.
fn connect(runtime_dir: &Path) -> Result<RemoteSession<PreferencesLink>, AppError> {
    let started = Instant::now();
    loop {
        match connect_preferences_session(runtime_dir) {
            Ok(session) => return Ok(session),
            Err(error) => {
                let wait = if error.message_id() == message_ids::STARTING {
                    START_WAIT
                } else {
                    CONNECT_WAIT
                };
                if started.elapsed() >= wait {
                    return Err(error);
                }
                std::thread::sleep(CONNECT_RETRY);
            }
        }
    }
}

/// Presents the window of `actions` on `page`, or as the application opens it when none is named.
fn present(actions: &dyn ActionBus, page: Option<SectionId>) {
    match page {
        Some(section) => actions.activate_action(&preferences_page_action(section)),
        None => actions.activate_action(PREFERENCES_ACTION),
    }
}

/// Runs the preferences window of `application` over the controller of `runtime_dir`, opened on
/// `page` when one is named.
pub(crate) fn run(
    application: &ApplicationHandle,
    runtime_dir: &Path,
    extensions: &crate::Extensions,
    page: Option<SectionId>,
) -> Result<(), AppError> {
    let mut remote = connect(runtime_dir)?;
    // A change to the integration may take long: it runs on a connection of its own.
    remote.attach_integration(Arc::new(RemoteIntegration::new(connect_preferences_link(
        runtime_dir,
    )?)));
    let session: Shared<PreferencesLink> = Rc::new(RefCell::new(remote));
    session
        .borrow_mut()
        .subscribe()
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    let preferences = application.preferences();
    preferences.set_opener(crate::platform::opener());
    preferences.set_sections(extensions.section_pages().to_vec());
    let model: PreferencesModel = session.borrow().model().clone();
    let picker = Rc::new(RemotePicker {
        session: Rc::clone(&session),
        done: RefCell::default(),
    });
    application.preferences().configure_preferences(
        model,
        {
            let session = Rc::clone(&session);
            Rc::new(move || session.borrow().model().clone())
        },
        {
            let session = Rc::clone(&session);
            Rc::new(move || {
                session
                    .borrow_mut()
                    .open_windows()
                    .unwrap_or(OpenWindows::Unsupported)
            })
        },
        Some(Rc::clone(&picker) as Rc<dyn WindowPicker>),
        {
            let session = Rc::clone(&session);
            Rc::new(move |change| remote_change(&session, change))
        },
    );
    let ticking = application.clone();
    application.timers().every(
        PUMP_INTERVAL,
        Box::new(move || {
            let Ok(pushes) = pump(&session) else {
                ticking.lifecycle().quit();
                return false;
            };
            for push in pushes {
                match push {
                    Push::Model => {
                        if ticking
                            .actions()
                            .has_action(tessera_ui::SESSION_CHANGED_ACTION)
                        {
                            ticking
                                .actions()
                                .activate_action(tessera_ui::SESSION_CHANGED_ACTION);
                        }
                    }
                    Push::Activate(page) => present(ticking.actions(), page),
                    Push::ActivateIntegrationInstall => ticking
                        .actions()
                        .activate_action(tessera_ui::ASK_INTEGRATION_INSTALL_ACTION),
                    Push::Picked(outcome) => picker.finish(outcome),
                }
            }
            true
        }),
    );
    let opening = application.clone();
    application.lifecycle().connect_activate(Rc::new(move || {
        present(opening.actions(), page);
    }));
    let code = application.lifecycle().run(&["tessera"]);
    if code == 0 {
        Ok(())
    } else {
        Err(AppError::with_detail(message_ids::GTK, code.to_string()))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use tessera_ui::preferences::remote::PreferencesService;

    use super::*;
    use crate::platform::control::ControlPort;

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
                Rc::new(move |change| match change {
                    PreferencesChange::SetMainPaneCount(count) if count > 9 => {
                        Err(ChangeFailure::Rejected("at most nine".to_owned()))
                    }
                    PreferencesChange::SetMainPaneCount(count) => {
                        model.borrow_mut().main_pane_count = count;
                        Ok(())
                    }
                    _ => Ok(()),
                })
            },
        );
        (model, service)
    }

    #[test]
    fn a_change_from_the_window_reaches_the_controller_and_its_refusal_comes_back() {
        let dir = tempfile::tempdir().expect("runtime directory");
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let port = ControlPort::start_in(dir.path(), waker);
        let (model, service) = controller();
        let runtime = dir.path().to_path_buf();
        let window = std::thread::spawn(move || {
            let session: Shared<PreferencesLink> =
                Rc::new(RefCell::new(connect(&runtime).expect("connects")));
            let saved = remote_change(&session, PreferencesChange::SetMainPaneCount(4));
            let refused = remote_change(&session, PreferencesChange::SetMainPaneCount(12));
            let shown = session.borrow().model().main_pane_count;
            (saved, refused, shown)
        });
        while !window.is_finished() {
            port.run_preferences(&service);
            std::thread::sleep(Duration::from_millis(2));
        }
        let (saved, refused, shown) = window.join().expect("the window thread");
        assert_eq!(saved, Ok(()));
        assert_eq!(
            refused,
            Err(ChangeFailure::Rejected("at most nine".to_owned()))
        );
        assert_eq!(
            shown, 4,
            "the refused value never reaches the window's model"
        );
        assert_eq!(model.borrow().main_pane_count, 4);
    }

    #[test]
    fn the_window_waits_for_a_controller_that_is_starting() {
        let dir = tempfile::tempdir().expect("runtime directory");
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let port = ControlPort::open(dir.path(), waker, true);
        let (_, service) = controller();
        let runtime = dir.path().to_path_buf();
        let (answer, answered) = std::sync::mpsc::channel();
        let window = std::thread::spawn(move || {
            let connected = connect(&runtime).map(|_| ());
            answer.send(connected).expect("the test listens");
        });

        let early = answered.recv_timeout(Duration::from_millis(250));
        assert!(early.is_err(), "the window did not wait: {early:?}");

        port.starting
            .store(false, std::sync::atomic::Ordering::Relaxed);
        let connected = loop {
            port.run_preferences(&service);
            if let Ok(connected) = answered.recv_timeout(Duration::from_millis(2)) {
                break connected;
            }
        };
        connected.expect("the window connects after the start");
        window.join().expect("the window thread");
    }

    #[test]
    fn a_controller_that_goes_away_is_lost_and_a_change_is_reported_not_saved() {
        let dir = tempfile::tempdir().expect("runtime directory");
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let port = ControlPort::start_in(dir.path(), waker);
        let (_, service) = controller();
        let runtime = dir.path().to_path_buf();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (gone_tx, gone_rx) = std::sync::mpsc::channel::<()>();
        let window = std::thread::spawn(move || {
            let session: Shared<PreferencesLink> =
                Rc::new(RefCell::new(connect(&runtime).expect("connects")));
            ready_tx.send(()).expect("the test listens");
            gone_rx
                .recv()
                .expect("the test says the controller is gone");
            let lost = (0..100).any(|_| {
                std::thread::sleep(Duration::from_millis(10));
                pump(&session).is_err()
            });
            let failure = remote_change(&session, PreferencesChange::SetMainPaneCount(2));
            (lost, failure)
        });
        while ready_rx.try_recv().is_err() {
            port.run_preferences(&service);
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(port);
        gone_tx.send(()).expect("the window listens");
        let (lost, failure) = window.join().expect("the window thread");
        assert!(lost, "the pump notices the controller is gone");
        assert!(
            matches!(failure, Err(ChangeFailure::NotSaved { .. })),
            "{failure:?}"
        );
    }
}
