// SPDX-License-Identifier: GPL-3.0-or-later
//! Cross-platform local daemon IPC control port for `tessera do` and `tessera layout watch`.
//!
//! On Unix, binds a user-only Unix domain socket in the runtime directory and
//! verifies peer UID with `tessera_control::peer::verify_peer`. Off Unix, binds a
//! loopback TCP listener with two random secrets of this run in a private runtime
//! file: a request carries the one, its answer the other.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use serde_json::{Value, json};
use tessera_control::{Request, Response};
use tokio::sync::oneshot;

use crate::control::ControlJob;
use crate::control::PendingOps;
use crate::platform::LoopWaker;
use crate::runtime::wakeup::WakeUnavailable;
use crate::wiring::App;
use crate::{AppError, message_ids};
mod transport;
mod wire;
use transport::{bind_and_spawn, send_wire_command};
use wire::WireCommand;

#[cfg(target_os = "linux")]
pub(super) fn prepare_runtime(path: &Path) -> std::io::Result<()> {
    transport::prepare_runtime(path)
}

use super::preferences_session::{PreferencesHub, SocketLink, preferences_channel};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::remote::{PreferencesService, RemoteSession};

const CONTROL_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a command waits for a controller that is still starting: longer than the start waits
/// for the KWin script.
pub(crate) const START_WAIT: Duration = Duration::from_secs(15);
/// The commands that wait for the main loop at once, and the most that one turn of it answers.
const QUEUE_CAPACITY: usize = 64;

/// The window's end of one preferences connection to the controller.
pub(crate) type PreferencesLink = SocketLink<transport::ControlStream>;

/// Connects one preferences wire connection; each window session gets a connection of its own.
/// The control port's `preferences_session` handshake turns the connection into a session.
pub(crate) fn connect_preferences_link(runtime_dir: &Path) -> Result<PreferencesLink, AppError> {
    let (stream, writer) = transport::open_preferences_stream(runtime_dir)?;
    Ok(SocketLink::new(stream, writer))
}

/// Connects and takes the first snapshot, as the preferences window process starts.
pub(crate) fn connect_preferences_session(
    runtime_dir: &Path,
) -> Result<RemoteSession<PreferencesLink>, AppError> {
    RemoteSession::connect(connect_preferences_link(runtime_dir)?)
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))
}

#[derive(Debug, Clone, Default)]
pub struct ControlReply {
    pub ok: bool,
    pub error: Option<String>,
    /// The catalog id of `error`.
    pub error_id: Option<String>,
    /// The exit status an extension gave `error`, if one did.
    pub exit_status: Option<u8>,
    pub diagnostics: Option<usize>,
    pub action: Option<String>,
    /// The per-output report `ReadLayoutSuggestions` answers with.
    pub outputs: Option<Value>,
    /// The daemon's whole answer, for the requests that read more than the fields above.
    pub body: Option<Value>,
    /// The daemon's licence report, answered to `ReloadAccess`.
    pub license: Option<Value>,
    /// The answering daemon's process id, so a caller can wait for exactly that process.
    #[cfg_attr(
        not(windows),
        allow(dead_code, reason = "only the Windows restart reads it")
    )]
    pub pid: Option<u32>,
}

impl ControlReply {
    /// The answer to a request the port has no place for.
    fn busy() -> Self {
        Self {
            error: Some("daemon busy".to_owned()),
            ..Self::default()
        }
    }

    /// The answer while no main loop runs yet.
    fn starting() -> Self {
        let id = message_ids::STARTING.as_str().to_owned();
        Self {
            error: Some(id.clone()),
            error_id: Some(id),
            ..Self::default()
        }
    }

    pub(super) fn is_starting(&self) -> bool {
        self.error_id.as_deref() == Some(message_ids::STARTING.as_str())
    }

    pub(crate) fn to_json_value(&self) -> Value {
        let mut map = match &self.body {
            Some(Value::Object(body)) => body.clone(),
            _ => serde_json::Map::new(),
        };
        map.insert("ok".to_owned(), Value::Bool(self.ok));
        if let Some(error) = &self.error {
            map.insert("error".to_owned(), Value::String(error.clone()));
        }
        if let Some(diagnostics) = self.diagnostics {
            map.insert("diagnostics".to_owned(), json!(diagnostics));
        }
        map.insert("pid".to_owned(), json!(std::process::id()));
        if let Some(action) = &self.action {
            map.insert("action".to_owned(), Value::String(action.clone()));
        }
        if let Some(outputs) = &self.outputs {
            map.insert("outputs".to_owned(), outputs.clone());
        }
        if let Some(id) = &self.error_id {
            map.insert("error_id".to_owned(), Value::String(id.clone()));
        }
        if let Some(status) = self.exit_status {
            map.insert("exit_status".to_owned(), json!(status));
        }
        if let Some(license) = &self.license {
            map.insert("license".to_owned(), license.clone());
        }
        Value::Object(map)
    }

    #[cfg(test)]
    fn from_json_str(s: &str) -> Result<Self, serde_json::Error> {
        Ok(Self::from_value(&serde_json::from_str(s)?))
    }

    fn from_value(value: &Value) -> Self {
        let text = |key: &str| value.get(key).and_then(Value::as_str).map(str::to_owned);
        Self {
            ok: value.get("ok").and_then(Value::as_bool).unwrap_or(false),
            diagnostics: value
                .get("diagnostics")
                .and_then(Value::as_u64)
                .map(|v| v as usize),
            outputs: value.get("outputs").cloned(),
            error: text("error"),
            error_id: text("error_id"),
            exit_status: value
                .get("exit_status")
                .and_then(Value::as_u64)
                .and_then(|status| u8::try_from(status).ok()),
            action: text("action"),
            license: value.get("license").cloned(),
            pid: value
                .get("pid")
                .and_then(|v| v.as_u64())
                .and_then(|v| u32::try_from(v).ok()),
            body: Some(value.clone()),
        }
    }

    /// The failure a refused request ends the command with: the daemon's
    /// catalog id when it sent one, the command error with its text otherwise.
    pub fn into_error(self, fallback: &str) -> AppError {
        let detail = self.error.unwrap_or_else(|| fallback.to_owned());
        let error = match self.error_id.map(tessera_i18n::Message::new) {
            Some(Ok(id)) if detail == id.as_str() => AppError::new(id),
            Some(Ok(id)) => AppError::with_detail(id, detail),
            _ => AppError::with_detail(message_ids::COMMAND, detail),
        };
        error.with_exit_status(self.exit_status)
    }
}

/// The listener thread, the path to clean up, and the call that unblocks its `accept`.
type Listening = (JoinHandle<()>, PathBuf, Box<dyn Fn() + Send>);

/// Daemon-side listener for local control commands (`Reload`, `RunAction`).
pub(crate) struct ControlPort {
    receiver: Option<Receiver<ControlJob>>,
    stop: Arc<AtomicBool>,
    /// Whether the main loop has not taken its first turn yet.
    pub(crate) starting: Arc<AtomicBool>,
    /// Set by an `open_preferences` request: a second start asked this instance to show Preferences.
    preferences: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    /// The preferences sessions connected to this controller.
    hub: Option<PreferencesHub>,
    /// Unblocks the listener thread's `accept` so it sees `stop` (no polling while idle).
    wake_listener: Option<Box<dyn Fn() + Send>>,
    /// The socket or port file, and when this port wrote it.
    cleanup_path: Option<(PathBuf, Option<SystemTime>)>,
}

/// When the file at `path` was last written; `None` when it is gone.
fn written(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

impl ControlPort {
    /// Starts the local control port listener, or says in the log why it cannot.
    /// Until the main loop takes its first turn, the port answers that the controller is starting.
    pub(crate) fn start(waker: Result<LoopWaker, WakeUnavailable>) -> Self {
        let ready = waker.map_err(|error| error.to_string()).and_then(|waker| {
            let dirs = crate::platform::dirs().map_err(|error| error.to_string())?;
            let runtime_dir = dirs.runtime_dir().map_err(|error| error.to_string())?;
            Ok((runtime_dir, waker))
        });
        match ready {
            Ok((runtime_dir, waker)) => Self::open(runtime_dir, waker, true),
            Err(error) => Self::refused(&error),
        }
    }

    /// A port whose main loop runs already.
    #[cfg(test)]
    pub(crate) fn start_in(runtime_dir: &Path, waker: LoopWaker) -> Self {
        Self::open(runtime_dir, waker, false)
    }

    pub(crate) fn open(runtime_dir: &Path, waker: LoopWaker, starting: bool) -> Self {
        let starting = Arc::new(AtomicBool::new(starting));
        let (sender, receiver) = sync_channel(QUEUE_CAPACITY);
        let stop = Arc::new(AtomicBool::new(false));
        let preferences = Arc::new(AtomicBool::new(false));
        let (feed, hub) = preferences_channel(waker.clone());
        match bind_and_spawn(
            runtime_dir,
            sender,
            waker,
            Arc::clone(&stop),
            Arc::clone(&starting),
            Arc::clone(&preferences),
            feed,
        ) {
            Ok((thread, cleanup_path, wake_listener)) => Self {
                receiver: Some(receiver),
                stop,
                starting,
                preferences,
                thread: Some(thread),
                hub: Some(hub),
                wake_listener: Some(wake_listener),
                cleanup_path: Some((cleanup_path.clone(), written(&cleanup_path))),
            },
            Err(error) => Self::refused(&error),
        }
    }

    fn refused(error: &dyn std::fmt::Display) -> Self {
        tracing::warn!(error = %error, "failed to start local control port");
        Self::disabled()
    }

    fn disabled() -> Self {
        Self {
            receiver: None,
            stop: Arc::new(AtomicBool::new(true)),
            starting: Arc::default(),
            preferences: Arc::new(AtomicBool::new(false)),
            thread: None,
            hub: None,
            wake_listener: None,
            cleanup_path: None,
        }
    }

    /// Answers the preferences requests the connected windows queued, on the main thread; the
    /// model is then pushed to every subscribed window after a change.
    pub(crate) fn run_preferences(&self, service: &PreferencesService) {
        if let Some(hub) = &self.hub
            && hub.run(service)
        {
            hub.publish(service);
        }
    }

    /// Pushes the model to every subscribed window (the session changed under it).
    pub(crate) fn publish_preferences(&self, service: &PreferencesService) {
        if let Some(hub) = &self.hub {
            hub.publish(service);
        }
    }

    /// Asks a connected preferences window to come forward, on `page` when it names one; `false`
    /// when none is connected, and the page then waits for the window that is starting.
    pub(crate) fn activate_preferences(&self, page: Option<SectionId>) -> bool {
        self.hub.as_ref().is_some_and(|hub| hub.activate(page))
    }

    pub(crate) fn activate_integration_install(&self, await_window: bool) -> bool {
        self.hub
            .as_ref()
            .is_some_and(|hub| hub.activate_integration_install(await_window))
    }

    /// Whether a second start asked this instance to open Preferences since the last call.
    pub(crate) fn take_open_preferences(&self) -> bool {
        self.preferences.swap(false, Ordering::Relaxed)
    }

    /// Drains queued control commands into `pending`.
    pub(crate) fn run_jobs(&self, session: &RefCell<App>, pending: &RefCell<PendingOps>) {
        self.starting.store(false, Ordering::Relaxed);
        let Some(receiver) = &self.receiver else {
            return;
        };
        let mut pending = pending.borrow_mut();
        let mut session = session.borrow_mut();
        // The local socket sends no grant, so nothing here is ever admitted
        // by one.
        // Jobs that arrive meanwhile wake the loop again: it has its other work between them.
        for job in receiver.try_iter().take(QUEUE_CAPACITY) {
            pending.submit(&mut session, &|_| false, job, Instant::now());
        }
    }
}

impl ControlPort {
    /// Stops the listener: sets `stop`, wakes the blocked `accept` and removes the socket or port
    /// file. Returns the listener thread so a caller can wait for it to end; `Drop` lets it go,
    /// because the thread may be answering a client that waits on this very thread.
    fn shutdown(&mut self) -> Option<JoinHandle<()>> {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(wake) = self.wake_listener.take() {
            wake();
        }
        // A controller that started since may have opened its own port at the same place.
        if let Some((path, opened)) = self.cleanup_path.take()
            && written(&path) == opened
        {
            let _ = std::fs::remove_file(path);
        }
        self.thread.take()
    }
}

impl Drop for ControlPort {
    fn drop(&mut self) {
        let _ = self.shutdown();
    }
}

/// Whether the request `line` carries the port's secret; a port without one checked the peer
/// itself. Only the secret is read here: the whole of a large line costs memory, and who sent it
/// is not known yet. The time it takes tells nothing about how much of the secret was right.
fn admitted(line: &str, expected: Option<&str>) -> bool {
    #[derive(serde::Deserialize)]
    struct Presented {
        token: String,
    }
    let Some(expected) = expected else {
        return true;
    };
    serde_json::from_str(line.trim()).is_ok_and(|Presented { token }| {
        token.len() == expected.len()
            && token
                .bytes()
                .zip(expected.bytes())
                .fold(0, |differences, (a, b)| differences | (a ^ b))
                == 0
    })
}

/// Whether `line` opens a preferences session the caller is allowed to open.
fn opens_session(line: &str, expected_token: Option<&str>) -> bool {
    admitted(line, expected_token)
        && WireCommand::parse_line(line)
            .is_some_and(|(_, command)| matches!(command, WireCommand::PreferencesSession))
}

fn handle_client_line(
    line: &str,
    expected_token: Option<&str>,
    sender: &SyncSender<ControlJob>,
    waker: &LoopWaker,
    starting: &AtomicBool,
    preferences: &AtomicBool,
) -> ControlReply {
    if !admitted(line, expected_token) {
        return ControlReply {
            ok: false,
            error: Some("unauthorized control request".to_owned()),
            ..ControlReply::default()
        };
    }
    let Some((_, command)) = WireCommand::parse_line(line) else {
        return ControlReply {
            ok: false,
            error: Some("invalid control request".to_owned()),
            ..ControlReply::default()
        };
    };
    let request = match command {
        WireCommand::OpenPreferences => {
            preferences.store(true, Ordering::Relaxed);
            waker.wake();
            return ControlReply {
                ok: true,
                error: None,
                action: Some("open_preferences".to_owned()),
                ..ControlReply::default()
            };
        }
        WireCommand::PreferencesSession => {
            return ControlReply {
                ok: false,
                error: Some("a preferences session is not a one-shot request".to_owned()),
                ..ControlReply::default()
            };
        }
        WireCommand::Reload => Request::Local(tessera_control::LocalRequest::Reload),
        WireCommand::RunAction { action } => {
            Request::Local(tessera_control::LocalRequest::RunAction(action))
        }
        WireCommand::ReadSync => Request::Local(tessera_control::LocalRequest::ReadSync),
        WireCommand::SetSyncFolder { folder } => {
            Request::Local(tessera_control::LocalRequest::SetSyncFolder(folder))
        }
        WireCommand::DisableSync => Request::Local(tessera_control::LocalRequest::DisableSync),
        WireCommand::SyncNow => Request::Local(tessera_control::LocalRequest::SyncNow),
        WireCommand::ResolveSyncConflict { key, take_remote } => {
            Request::Local(tessera_control::LocalRequest::ResolveSyncConflict { key, take_remote })
        }
        WireCommand::ReadLayoutSuggestions => {
            Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions)
        }
        WireCommand::ApplyLayoutSuggestion { output } => {
            Request::Local(tessera_control::LocalRequest::ApplyLayoutSuggestion(output))
        }
        WireCommand::ReadProfiles => Request::Local(tessera_control::LocalRequest::ReadProfiles),
        WireCommand::UseProfile { name } => {
            Request::Local(tessera_control::LocalRequest::UseProfile(name))
        }
        WireCommand::ReloadAccess => Request::Local(tessera_control::LocalRequest::ReloadAccess),
        WireCommand::SaveSession { name, replace } => {
            Request::Local(tessera_control::LocalRequest::SaveSession { name, replace })
        }
        WireCommand::RestoreSession { name, launch } => {
            Request::Local(tessera_control::LocalRequest::RestoreSession { name, launch })
        }
        WireCommand::ReadSessions => Request::Local(tessera_control::LocalRequest::ReadSessions),
        WireCommand::ReadReconciliation => {
            Request::Read(tessera_control::ReadRequest::ReadReconciliation)
        }
        WireCommand::DeleteSession { name, force } => {
            Request::Local(tessera_control::LocalRequest::DeleteSession { name, force })
        }
        WireCommand::RenameSession { from, to } => {
            Request::Local(tessera_control::LocalRequest::RenameSession { from, to })
        }
    };
    if starting.load(Ordering::Relaxed) {
        return ControlReply::starting();
    }
    let (reply_tx, reply_rx) = oneshot::channel();
    if sender
        .try_send(ControlJob {
            number: None,
            request,
            deadline: CONTROL_TIMEOUT,
            reply: reply_tx,
        })
        .is_err()
    {
        return ControlReply::busy();
    }
    waker.wake();
    match reply_rx.blocking_recv() {
        Ok(Response::Json(value)) => ControlReply::from_value(&value),
        _ => ControlReply {
            ok: false,
            error: Some("daemon unavailable".to_owned()),
            ..ControlReply::default()
        },
    }
}

/// Sends a control request (`Reload`, `RunAction`, a sync request, `ReadProfiles`,
/// `UseProfile`, `ReloadAccess` or a window session request) to the running daemon.
pub fn send_control_request(request: Request) -> Result<ControlReply, AppError> {
    let dirs = crate::platform::dirs()?;
    let runtime_dir = dirs
        .runtime_dir()
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    send_control_request_in(runtime_dir, request)
}

pub fn send_control_request_in(
    runtime_dir: &Path,
    request: Request,
) -> Result<ControlReply, AppError> {
    let command = match request {
        Request::Local(tessera_control::LocalRequest::Reload) => WireCommand::Reload,
        Request::Local(tessera_control::LocalRequest::RunAction(action)) => {
            WireCommand::RunAction { action }
        }
        Request::Local(tessera_control::LocalRequest::ReadSync) => WireCommand::ReadSync,
        Request::Local(tessera_control::LocalRequest::SetSyncFolder(folder)) => {
            WireCommand::SetSyncFolder { folder }
        }
        Request::Local(tessera_control::LocalRequest::DisableSync) => WireCommand::DisableSync,
        Request::Local(tessera_control::LocalRequest::SyncNow) => WireCommand::SyncNow,
        Request::Local(tessera_control::LocalRequest::ResolveSyncConflict { key, take_remote }) => {
            WireCommand::ResolveSyncConflict { key, take_remote }
        }
        Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions) => {
            WireCommand::ReadLayoutSuggestions
        }
        Request::Local(tessera_control::LocalRequest::ApplyLayoutSuggestion(output)) => {
            WireCommand::ApplyLayoutSuggestion { output }
        }
        Request::Local(tessera_control::LocalRequest::ReadProfiles) => WireCommand::ReadProfiles,
        Request::Local(tessera_control::LocalRequest::UseProfile(name)) => {
            WireCommand::UseProfile { name }
        }
        Request::Local(tessera_control::LocalRequest::ReloadAccess) => WireCommand::ReloadAccess,
        Request::Local(tessera_control::LocalRequest::SaveSession { name, replace }) => {
            WireCommand::SaveSession { name, replace }
        }
        Request::Local(tessera_control::LocalRequest::RestoreSession { name, launch }) => {
            WireCommand::RestoreSession { name, launch }
        }
        Request::Local(tessera_control::LocalRequest::ReadSessions) => WireCommand::ReadSessions,
        Request::Read(tessera_control::ReadRequest::ReadReconciliation) => {
            WireCommand::ReadReconciliation
        }
        Request::Local(tessera_control::LocalRequest::DeleteSession { name, force }) => {
            WireCommand::DeleteSession { name, force }
        }
        Request::Local(tessera_control::LocalRequest::RenameSession { from, to }) => {
            WireCommand::RenameSession { from, to }
        }
        _ => {
            return Err(AppError::with_detail(
                message_ids::COMMAND,
                "unsupported control request",
            ));
        }
    };
    send_wire_command(runtime_dir, command)
}

/// Asks the running instance to open its Preferences window: what a second start does instead
/// of refusing, so the user lands in the window of the instance that already runs.
#[cfg(any(target_os = "linux", windows))]
pub(crate) fn request_open_preferences() -> Result<ControlReply, AppError> {
    let dirs = crate::platform::dirs()?;
    let runtime_dir = dirs
        .runtime_dir()
        .map_err(|error| AppError::with_detail(message_ids::COMMAND, error.to_string()))?;
    send_wire_command(runtime_dir, WireCommand::OpenPreferences)
}

#[cfg(test)]
mod tests;
