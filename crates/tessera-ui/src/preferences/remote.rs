// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences session across a process boundary: a window that runs in its own process
//! reads the model and sends its changes through the controller, which stays the single owner
//! of the state. The messages are wire envelopes ([`crate::preferences::wire`]); the carrier
//! is a [`Link`] (a socket in the application, a loopback in tests).
//!
//! Besides the model and the changes, the controller serves what a window cannot do itself:
//! the list of open windows, the pick by click, and the integration rows (their files and
//! shell tools belong to the controller's user session).

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::{Deserialize, Serialize};

use crate::integration::{
    Confirmed, IntegrationAction, IntegrationError, IntegrationFault, IntegrationHandle,
    IntegrationOutcome, IntegrationProvider, IntegrationStatus,
};
use crate::preferences::navigation::SectionId;
use crate::preferences::wire::{self, WireError};
use crate::preferences::{
    ChangeFailure, ClickPickOutcome, OpenWindows, PickStartError, PreferencesChange,
    PreferencesModel, WindowPicker,
};

/// What the window asks of the controller.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// The model as it is now.
    Snapshot,
    /// One change, to be applied by the controller exactly as an in-process window's is.
    Apply(#[serde(deserialize_with = "crate::preferences::wire::pinned")] PreferencesChange),
    /// Keep sending the model each time the controller's session changes.
    Subscribe,
    /// The windows the window system lists now (the rule editors' targets).
    OpenWindows,
    /// Start a pick by click in the controller's session; the outcome is pushed.
    PickBegin,
    /// End the running pick.
    PickCancel,
    /// The state of the integration row.
    IntegrationStatus,
    /// Run the integration change the reader confirmed in the window.
    IntegrationApply(IntegrationAction),
}

/// What the controller answers.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum ServerMessage {
    /// The model as it is now.
    Model(#[serde(deserialize_with = "crate::preferences::wire::pinned")] PreferencesModel),
    /// The answer to a change, with the model after it, so the window never shows a state
    /// between the change and its answer.
    Applied {
        result: Result<(), ChangeFailure>,
        model: PreferencesModel,
    },
    /// The controller asks the window to come forward (a second open of Preferences), on the
    /// page named, if one is.
    Activate(Option<SectionId>),
    /// Present Preferences and ask for the integration installation consent.
    ActivateIntegrationInstall,
    /// The open windows.
    Windows(OpenWindows),
    /// Whether the pick started.
    PickStarted(Result<(), PickStartError>),
    /// How a pick ended (pushed when it does).
    Picked(ClickPickOutcome),
    /// Nothing to report: the request was carried out.
    Ack,
    /// The integration row's state, `None` when the controller offers none.
    Integration(Option<IntegrationStatus>),
    /// How an integration change ended.
    IntegrationDone(Result<IntegrationOutcome, IntegrationError>),
}

/// Reads the controller's model.
pub type SnapshotFn = Rc<dyn Fn() -> PreferencesModel>;

/// The controller's change path: the one an in-process window uses.
pub type ApplyFn = Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>;

/// Lists the open windows.
pub type OpenWindowsFn = Rc<dyn Fn() -> OpenWindows>;

/// The controller's side: answers each request line from its own session.
#[derive(Clone)]
pub struct PreferencesService {
    snapshot: SnapshotFn,
    apply: ApplyFn,
    open_windows: Option<OpenWindowsFn>,
    picker: Option<Rc<dyn WindowPicker>>,
    /// Lines the controller sends later (the outcome of a pick), for the carrier to push.
    outbox: Rc<RefCell<Vec<String>>>,
}

impl PreferencesService {
    /// A service over the controller's snapshot reader and its change path (the one an
    /// in-process window uses).
    pub fn new(snapshot: SnapshotFn, apply: ApplyFn) -> Self {
        Self {
            snapshot,
            apply,
            open_windows: None,
            picker: None,
            outbox: Rc::default(),
        }
    }

    /// Serves the list of open windows from `open_windows`.
    #[must_use]
    pub fn with_open_windows(mut self, open_windows: OpenWindowsFn) -> Self {
        self.open_windows = Some(open_windows);
        self
    }

    /// Serves the pick by click from `picker`.
    #[must_use]
    pub fn with_picker(mut self, picker: Rc<dyn WindowPicker>) -> Self {
        self.picker = Some(picker);
        self
    }

    /// The lines the controller owes the window since the last call, oldest first.
    pub fn drain_outbox(&self) -> Vec<String> {
        std::mem::take(&mut *self.outbox.borrow_mut())
    }

    /// The reply line for one request line; a line that is not a request of this wire
    /// version answers `None`, and the carrier closes the connection.
    pub fn handle(&self, line: &str) -> Option<Reply> {
        let mut subscribes = false;
        let (id, message) = wire::decode_numbered::<ClientMessage>(line).ok()?;
        let reply = match message {
            ClientMessage::Snapshot => ServerMessage::Model((self.snapshot)()),
            ClientMessage::Subscribe => {
                subscribes = true;
                ServerMessage::Model((self.snapshot)())
            }
            ClientMessage::Apply(change) => {
                let result = (self.apply)(change);
                ServerMessage::Applied {
                    result,
                    model: (self.snapshot)(),
                }
            }
            ClientMessage::OpenWindows => ServerMessage::Windows(
                self.open_windows
                    .as_ref()
                    .map_or(OpenWindows::Unsupported, |list| list()),
            ),
            ClientMessage::PickBegin => ServerMessage::PickStarted(self.begin_pick()),
            ClientMessage::PickCancel => {
                if let Some(picker) = &self.picker {
                    picker.cancel();
                }
                ServerMessage::Ack
            }
            ClientMessage::IntegrationStatus | ClientMessage::IntegrationApply(_) => {
                return integration_reply(self.integration_provider().as_deref(), line).map(
                    |line| Reply {
                        line,
                        subscribes: false,
                    },
                );
            }
        };
        Some(Reply {
            line: wire::encode(id, &reply),
            subscribes,
        })
    }

    /// The controller's integration provider, when it offers one: a carrier runs the change on
    /// its own thread, because the change may block.
    pub fn integration_provider(&self) -> Option<Arc<dyn IntegrationProvider>> {
        (self.snapshot)()
            .debug
            .integration
            .map(|handle| handle.provider())
    }

    fn begin_pick(&self) -> Result<(), PickStartError> {
        let picker = self.picker.as_ref().ok_or(PickStartError::Unsupported)?;
        let outbox = Rc::clone(&self.outbox);
        picker.begin(Box::new(move |outcome| {
            outbox
                .borrow_mut()
                .push(wire::encode(None, &ServerMessage::Picked(outcome)));
        }))
    }

    /// The line pushed to every subscribed connection when the session changed.
    pub fn update_line(&self) -> String {
        wire::encode(None, &ServerMessage::Model((self.snapshot)()))
    }

    /// The line pushed to ask the window to come forward, on `page` when it names one.
    pub fn activate_line(page: Option<SectionId>) -> String {
        wire::encode(None, &ServerMessage::Activate(page))
    }

    /// The line that asks the window for integration installation consent.
    pub fn activate_integration_install_line() -> String {
        wire::encode(None, &ServerMessage::ActivateIntegrationInstall)
    }
}

/// The reply to an integration request line, run on the calling thread (the change may block:
/// the carrier calls it off the controller's main thread); `None` when `line` is not one.
/// Without a provider the reply says that the controller offers no integration.
pub fn integration_reply(provider: Option<&dyn IntegrationProvider>, line: &str) -> Option<String> {
    let (id, message) = wire::decode_numbered::<ClientMessage>(line).ok()?;
    let reply = match (message, provider) {
        (ClientMessage::IntegrationStatus, provider) => {
            ServerMessage::Integration(provider.map(IntegrationProvider::status))
        }
        (ClientMessage::IntegrationApply(action), Some(provider)) => {
            ServerMessage::IntegrationDone(provider.apply(Confirmed::remote(action)))
        }
        (ClientMessage::IntegrationApply(_), None) => ServerMessage::Integration(None),
        _ => return None,
    };
    Some(wire::encode(id, &reply))
}

/// Whether `line` is an integration request.
pub fn is_integration_request(line: &str) -> bool {
    matches!(
        wire::decode::<ClientMessage>(line),
        Ok(ClientMessage::IntegrationStatus | ClientMessage::IntegrationApply(_))
    )
}

/// The reply to one request line.
pub struct Reply {
    /// The line to send back.
    pub line: String,
    /// Whether the connection now receives the controller's updates.
    pub subscribes: bool,
}

/// The request line of a client message that carries no number, so neither does its answer.
pub fn encode_client(message: &ClientMessage) -> String {
    wire::encode(None, message)
}

/// The number of a new request and its line. No two requests of a process share a number.
fn numbered(message: &ClientMessage) -> (u64, String) {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    (id, wire::encode(Some(id), message))
}

/// The server message of a line (a push or a reply).
pub fn decode_server(line: &str) -> Result<ServerMessage, WireError> {
    wire::decode(line)
}

/// The server message of a line, with the number of the request it answers; a push has none.
pub fn decode_answer(line: &str) -> Result<(Option<u64>, ServerMessage), WireError> {
    wire::decode_numbered(line)
}

/// What a pushed line did to the window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Push {
    /// The model was replaced.
    Model,
    /// The controller asks the window to come forward, on the page named, if one is.
    Activate(Option<SectionId>),
    /// Ask for the integration installation consent.
    ActivateIntegrationInstall,
    /// A pick by click ended.
    Picked(ClickPickOutcome),
}

/// Why a remote call did not complete.
#[derive(Debug, thiserror::Error)]
pub enum RemoteError {
    /// The carrier failed (the controller went away).
    #[error("the controller link failed: {0}")]
    Link(#[from] std::io::Error),
    /// The controller answered something this build does not read.
    #[error(transparent)]
    Wire(#[from] WireError),
    /// The controller answered a message the request did not ask for.
    #[error("unexpected answer from the controller")]
    Unexpected,
}

/// One request line out, one reply line back.
pub trait Link {
    /// Sends `line` and answers the reply line: the one that carries `id`, the number of the
    /// request. A carrier that interleaves pushes keeps them for [`Link::pushed`], and drops the
    /// answer to a request that nobody waits for any more.
    fn call(&mut self, id: u64, line: &str) -> std::io::Result<String>;

    /// The lines the controller pushed since the last call, oldest first.
    fn pushed(&mut self) -> std::io::Result<Vec<String>> {
        Ok(Vec::new())
    }
}

/// The window's side: the model it shows and the way to change it.
pub struct RemoteSession<L: Link> {
    link: L,
    model: PreferencesModel,
    integration: Option<Arc<dyn IntegrationProvider>>,
}

impl<L: Link> RemoteSession<L> {
    /// Connects and takes the first snapshot; an answer of another wire version fails here.
    pub fn connect(mut link: L) -> Result<Self, RemoteError> {
        let model = Self::snapshot(&mut link)?;
        Ok(Self {
            link,
            model,
            integration: None,
        })
    }

    fn snapshot(link: &mut L) -> Result<PreferencesModel, RemoteError> {
        match Self::ask(link, &ClientMessage::Snapshot)? {
            ServerMessage::Model(model) => Ok(model),
            _ => Err(RemoteError::Unexpected),
        }
    }

    fn ask(link: &mut L, message: &ClientMessage) -> Result<ServerMessage, RemoteError> {
        let (id, line) = numbered(message);
        let reply = link.call(id, &line)?;
        Ok(wire::decode::<ServerMessage>(&reply)?)
    }

    /// The window's integration rows act through `provider` (a [`RemoteIntegration`] over a
    /// connection of their own, since a change may take long); the model's handle is bound to
    /// it, now and after every update.
    pub fn attach_integration(&mut self, provider: Arc<dyn IntegrationProvider>) {
        self.integration = Some(provider);
        self.bind_integration();
    }

    fn bind_integration(&mut self) {
        let Some(provider) = &self.integration else {
            return;
        };
        if let Some(handle) = self.model.debug.integration.take() {
            self.model.debug.integration = Some(IntegrationHandle::with_status(
                Arc::clone(provider),
                handle.status().clone(),
            ));
        }
    }

    fn replace_model(&mut self, model: PreferencesModel) {
        self.model = model;
        self.bind_integration();
    }

    /// The model the window shows.
    pub fn model(&self) -> &PreferencesModel {
        &self.model
    }

    /// Reads the controller's model again (a change made elsewhere reaches the window).
    pub fn refresh(&mut self) -> Result<(), RemoteError> {
        let model = Self::snapshot(&mut self.link)?;
        self.replace_model(model);
        Ok(())
    }

    /// Asks the controller to push its model on every change of its session.
    pub fn subscribe(&mut self) -> Result<(), RemoteError> {
        match Self::ask(&mut self.link, &ClientMessage::Subscribe)? {
            ServerMessage::Model(model) => {
                self.replace_model(model);
                Ok(())
            }
            _ => Err(RemoteError::Unexpected),
        }
    }

    /// The windows the controller's window system lists now.
    pub fn open_windows(&mut self) -> Result<OpenWindows, RemoteError> {
        match Self::ask(&mut self.link, &ClientMessage::OpenWindows)? {
            ServerMessage::Windows(windows) => Ok(windows),
            _ => Err(RemoteError::Unexpected),
        }
    }

    /// Starts a pick by click in the controller's session; its outcome arrives as
    /// [`Push::Picked`].
    pub fn pick_begin(&mut self) -> Result<Result<(), PickStartError>, RemoteError> {
        match Self::ask(&mut self.link, &ClientMessage::PickBegin)? {
            ServerMessage::PickStarted(started) => Ok(started),
            _ => Err(RemoteError::Unexpected),
        }
    }

    /// Ends the running pick.
    pub fn pick_cancel(&mut self) -> Result<(), RemoteError> {
        match Self::ask(&mut self.link, &ClientMessage::PickCancel)? {
            ServerMessage::Ack => Ok(()),
            _ => Err(RemoteError::Unexpected),
        }
    }

    /// Takes every line the controller pushed since the last call.
    pub fn poll(&mut self) -> Result<Vec<Push>, RemoteError> {
        let lines = self.link.pushed()?;
        lines.iter().map(|line| self.accept(line)).collect()
    }

    /// Takes one line the controller pushed.
    pub fn accept(&mut self, line: &str) -> Result<Push, RemoteError> {
        match wire::decode::<ServerMessage>(line)? {
            ServerMessage::Model(model) => {
                self.replace_model(model);
                Ok(Push::Model)
            }
            ServerMessage::Activate(page) => Ok(Push::Activate(page)),
            ServerMessage::ActivateIntegrationInstall => Ok(Push::ActivateIntegrationInstall),
            ServerMessage::Picked(outcome) => Ok(Push::Picked(outcome)),
            _ => Err(RemoteError::Unexpected),
        }
    }

    /// Sends one change; the answer is the controller's own, and the model becomes the one
    /// after the change.
    pub fn apply(
        &mut self,
        change: PreferencesChange,
    ) -> Result<Result<(), ChangeFailure>, RemoteError> {
        match Self::ask(&mut self.link, &ClientMessage::Apply(change))? {
            ServerMessage::Applied { result, model } => {
                self.replace_model(model);
                Ok(result)
            }
            _ => Err(RemoteError::Unexpected),
        }
    }
}

/// The integration provider of a window: it asks the controller, which owns the files and the
/// shell tools. It runs on a connection of its own, because a change may take long and the
/// window's session link is used from the UI thread.
pub struct RemoteIntegration<L: Link + Send> {
    link: Mutex<L>,
    last: Mutex<Option<IntegrationStatus>>,
}

impl<L: Link + Send> RemoteIntegration<L> {
    /// A provider over `link`.
    pub fn new(link: L) -> Self {
        Self {
            link: Mutex::new(link),
            last: Mutex::new(None),
        }
    }

    fn call(&self, message: &ClientMessage) -> Result<ServerMessage, String> {
        let mut link = self
            .link
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let (id, line) = numbered(message);
        let reply = link.call(id, &line).map_err(|error| error.to_string())?;
        wire::decode::<ServerMessage>(&reply).map_err(|error| error.to_string())
    }

    fn remember(&self, status: IntegrationStatus) -> IntegrationStatus {
        *self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(status.clone());
        status
    }
}

impl<L: Link + Send> IntegrationProvider for RemoteIntegration<L> {
    fn status(&self) -> IntegrationStatus {
        let fresh = match self.call(&ClientMessage::IntegrationStatus) {
            Ok(ServerMessage::Integration(Some(status))) => Some(status),
            _ => None,
        };
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(status) = fresh {
            *last = Some(status);
        }
        last.clone().unwrap_or_else(IntegrationStatus::unreachable)
    }

    fn fresh_status(&self) -> Option<IntegrationStatus> {
        match self.call(&ClientMessage::IntegrationStatus) {
            Ok(ServerMessage::Integration(Some(status))) => Some(self.remember(status)),
            _ => None,
        }
    }

    fn apply(&self, confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
        match self.call(&ClientMessage::IntegrationApply(confirmed.action())) {
            Ok(ServerMessage::IntegrationDone(result)) => result,
            Ok(_) => Err(IntegrationError {
                fault: IntegrationFault::Interrupted,
                detail: String::new(),
            }),
            Err(detail) => Err(IntegrationError {
                fault: IntegrationFault::Interrupted,
                detail,
            }),
        }
    }
}

type Rewriter = Box<dyn Fn(&str) -> String>;

/// A link straight into a service in the same process: the carrier of the tests.
pub struct LoopbackLink {
    service: PreferencesService,
    rewrite: Option<Rewriter>,
}

impl LoopbackLink {
    /// A link into `service`.
    pub fn new(service: PreferencesService) -> Self {
        Self {
            service,
            rewrite: None,
        }
    }

    /// A link whose replies pass through `rewrite` (a controller of another version).
    pub fn with_reply_rewriter(
        service: PreferencesService,
        rewrite: impl Fn(&str) -> String + 'static,
    ) -> Self {
        Self {
            service,
            rewrite: Some(Box::new(rewrite)),
        }
    }
}

impl Link for LoopbackLink {
    fn call(&mut self, _id: u64, line: &str) -> std::io::Result<String> {
        let reply = self
            .service
            .handle(line)
            .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::InvalidData, "not a request"))?
            .line;
        Ok(self
            .rewrite
            .as_ref()
            .map_or(reply.clone(), |rewrite| rewrite(&reply)))
    }
}
