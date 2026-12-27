// SPDX-License-Identifier: GPL-3.0-or-later
//! The control port's socket on each OS: a Unix domain socket in the runtime directory,
//! or a loopback TCP port elsewhere.

use std::io::{BufRead, BufReader, Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{Builder, JoinHandle};
use std::time::{Duration, Instant};

use crate::control::ControlJob;
use crate::platform::LoopWaker;
use crate::platform::preferences_session::{PreferencesFeed, read_request, serve_session};
use crate::{AppError, message_ids};

use super::{
    CONTROL_TIMEOUT, ControlReply, Listening, START_WAIT, WireCommand, admitted,
    handle_client_line, opens_session,
};

#[cfg(unix)]
const CONTROL_SOCKET_NAME: &str = "tessera-control.sock";
#[cfg_attr(unix, allow(dead_code, reason = "a Unix system has a socket"))]
pub(super) fn port_path(dir: &Path, session: u32) -> std::path::PathBuf {
    dir.join(format!("tessera-control-{session}.port"))
}

#[cfg(windows)]
pub(super) use crate::platform::native::session_scope;

#[cfg(not(any(windows, unix)))]
pub(super) fn session_scope() -> std::io::Result<u32> {
    Ok(0)
}

/// The connections that may wait at once without having said what they want.
pub(super) const WAITING: usize = 64;
/// The commands the port answers at once: each one has room in the queue to the main loop.
pub(super) const COMMANDS: usize = super::QUEUE_CAPACITY;
/// The preferences sessions it serves at once.
const SESSIONS: usize = 16;
/// The pause after the system refused to hand over a connection (no file handle left).
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);
/// The pause before a command asks a controller that is starting again.
const START_RETRY: Duration = Duration::from_millis(100);

/// The most bytes of an answer that a client reads. The one about sync holds both texts of every
/// conflict, so it is far larger than a request.
const ANSWER_LIMIT: u64 = 64 * 1024 * 1024;

/// The field of an answer that holds [`Secrets::proof`].
const PROOF: &str = "proof";

/// What the file of the port holds beside its number, for who can read it. Empty where the system
/// itself tells each end who the other one is.
#[derive(Default)]
pub(super) struct Secrets {
    /// What a request carries.
    pub(super) token: Option<String>,
    /// What the answer to such a request carries, and no request does: the file outlives a
    /// Tessera that crashed, and another program can then hold its port.
    pub(super) proof: Option<String>,
}

/// A new secret for the port: 128 bits of the operating system's randomness, as hexadecimal
/// digits. It takes no argument, so nothing another user can read enters it.
#[cfg_attr(unix, allow(dead_code, reason = "a Unix socket needs no secret"))]
pub(super) fn secret() -> std::io::Result<String> {
    let bits = crate::platform::machine_id_bits()?;
    Ok(format!("{:032x}", u128::from_be_bytes(bits)))
}

fn failed(error: impl std::fmt::Display) -> AppError {
    AppError::with_detail(message_ids::COMMAND, error.to_string())
}

/// Why the port cannot be reached. A controller that was killed leaves its socket or port file, so
/// a refused connection says the same as a missing file: none runs.
fn not_reached(error: std::io::Error) -> AppError {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    match error.kind() {
        ConnectionRefused | NotFound => AppError::new(message_ids::NOT_RUNNING),
        _ => failed(error),
    }
}

/// Refuses `dir` when it is a link or the folder of another user than `owner`, who could put a
/// socket of their own there.
#[cfg(unix)]
pub(super) fn folder_of(dir: &Path, owner: u32) -> std::io::Result<()> {
    use std::os::unix::fs::MetadataExt;
    // Without a slash at the end: with one the system follows the link.
    let seen = std::fs::symlink_metadata(dir.components().as_path())?;
    if seen.is_dir() && seen.uid() == owner {
        return Ok(());
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::PermissionDenied,
        "the runtime folder is not a folder of this user",
    ))
}

#[cfg(unix)]
pub(super) fn prepare_runtime(runtime_dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(runtime_dir)?;
    folder_of(runtime_dir, rustix::process::geteuid().as_raw())?;
    std::fs::set_permissions(runtime_dir, std::fs::Permissions::from_mode(0o700))
}

/// The socket in `runtime_dir`, only when the program behind it runs as this user: a folder that
/// other users can write to could hold a socket of theirs. It needs no secret.
#[cfg(unix)]
pub(super) fn connect(runtime_dir: &Path) -> Result<(ControlStream, Secrets), AppError> {
    let stream = folder_of(runtime_dir, rustix::process::geteuid().as_raw())
        .and_then(|()| ControlStream::connect(runtime_dir.join(CONTROL_SOCKET_NAME)))
        .map_err(not_reached)?;
    tessera_control::peer::verify_peer(&stream).map_err(failed)?;
    Ok((stream, Secrets::default()))
}

/// The port that `runtime_dir`'s file names, and the secrets beside it. The file of a Tessera from
/// before the proof has none: that one still answers after an update, until it restarts.
#[cfg(not(unix))]
pub(super) fn connect(runtime_dir: &Path) -> Result<(ControlStream, Secrets), AppError> {
    connect_tcp(runtime_dir, session_scope().map_err(failed)?)
}

#[cfg_attr(unix, allow(dead_code, reason = "a Unix system has a socket"))]
pub(super) fn connect_tcp(
    dir: &Path,
    session: u32,
) -> Result<(std::net::TcpStream, Secrets), AppError> {
    let content = std::fs::read_to_string(port_path(dir, session)).map_err(not_reached)?;
    let mut lines = content.lines().map(str::trim);
    let port = lines.next().and_then(|port| port.parse::<u16>().ok());
    let mut secret = || lines.next().filter(|line| !line.is_empty());
    let secrets = Secrets {
        token: secret().map(str::to_owned),
        proof: secret().map(str::to_owned),
    };
    let (Some(port), Some(_)) = (port, &secrets.token) else {
        return Err(failed("malformed control port file"));
    };
    let stream = std::net::TcpStream::connect(("127.0.0.1", port)).map_err(not_reached)?;
    Ok((stream, secrets))
}

#[cfg(unix)]
pub(super) fn bind_and_spawn(
    runtime_dir: &Path,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
    stop: Arc<AtomicBool>,
    starting: Arc<AtomicBool>,
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
) -> Result<Listening, std::io::Error> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    prepare_runtime(runtime_dir)?;
    let socket_path = runtime_dir.join(CONTROL_SOCKET_NAME);
    // Bound under another name: under its own one the socket is never seen without its mode. Both
    // names are equally long, so a path that is too long for a client is refused here.
    let unnamed = runtime_dir.join("tessera-control.next");
    let _ = std::fs::remove_file(&unnamed);
    let listener = UnixListener::bind(&unnamed)?;
    std::fs::set_permissions(&unnamed, std::fs::Permissions::from_mode(0o600))?;
    std::fs::rename(&unnamed, &socket_path)?;
    let port = Port::new(
        Secrets::default(),
        sender,
        waker,
        starting,
        preferences,
        feed,
    );
    let thread = listen(port, stop, move || {
        let (stream, _) = listener.accept()?;
        Ok(tessera_control::peer::verify_peer(&stream)
            .is_ok()
            .then_some(stream))
    })?;
    let target = socket_path.clone();
    let wake: Box<dyn Fn() + Send> = Box::new(move || {
        let _ = UnixStream::connect(&target);
    });
    Ok((thread, socket_path, wake))
}

#[cfg(not(unix))]
pub(super) fn bind_and_spawn(
    runtime_dir: &Path,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
    stop: Arc<AtomicBool>,
    starting: Arc<AtomicBool>,
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
) -> Result<Listening, std::io::Error> {
    use std::net::TcpListener;

    std::fs::create_dir_all(runtime_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let port = address.port();
    let (token, proof) = (secret()?, secret()?);
    let port_file = port_path(runtime_dir, session_scope()?);
    std::fs::write(&port_file, format!("{port}\n{token}\n{proof}\n"))?;
    let secrets = Secrets {
        token: Some(token),
        proof: Some(proof),
    };
    let port = Port::new(secrets, sender, waker, starting, preferences, feed);
    let thread = listen(port, stop, move || {
        listener.accept().map(|(stream, _)| Some(stream))
    })?;
    let wake: Box<dyn Fn() + Send> = Box::new(move || {
        let _ = std::net::TcpStream::connect(address);
    });
    Ok((thread, port_file, wake))
}

/// Accepts connections until `stop`, each served on a thread of its own: `accept` answers `None`
/// for one that another user opened.
fn listen(
    port: Port,
    stop: Arc<AtomicBool>,
    accept: impl Fn() -> std::io::Result<Option<ControlStream>> + Send + 'static,
) -> std::io::Result<JoinHandle<()>> {
    use std::io::ErrorKind::{ConnectionAborted, ConnectionReset, Interrupted};
    let port = Arc::new(port);
    Builder::new()
        .name("tessera-control".to_owned())
        .spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                match accept() {
                    Ok(_) if stop.load(Ordering::Relaxed) => break,
                    Ok(Some(stream)) => port.start(stream),
                    Ok(None) => {}
                    // The client left before its turn: it takes no listener with it.
                    Err(error)
                        if matches!(
                            error.kind(),
                            ConnectionAborted | ConnectionReset | Interrupted
                        ) => {}
                    Err(_) => std::thread::sleep(ACCEPT_PAUSE),
                }
            }
        })
}

/// What the connections of the port share.
struct Port {
    secrets: Secrets,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
    /// Whether the main loop has not taken its first turn yet.
    starting: Arc<AtomicBool>,
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
    /// The connections that have not said what they want, the oldest first.
    waiting: Mutex<Vec<Arc<ControlStream>>>,
    commands: Arc<()>,
    sessions: Arc<()>,
}

/// One of the `most` places that the clones of `places` stand for, until it is dropped.
fn place(places: &Arc<()>, most: usize) -> Option<Arc<()>> {
    let place = Arc::clone(places);
    (Arc::strong_count(places) <= most + 1).then_some(place)
}

impl Port {
    fn new(
        secrets: Secrets,
        sender: SyncSender<ControlJob>,
        waker: LoopWaker,
        starting: Arc<AtomicBool>,
        preferences: Arc<AtomicBool>,
        feed: PreferencesFeed,
    ) -> Self {
        Self {
            secrets,
            sender,
            waker,
            starting,
            preferences,
            feed,
            waiting: Mutex::default(),
            commands: Arc::default(),
            sessions: Arc::default(),
        }
    }

    /// Serves `stream` on a thread of its own. When too many connections wait, the oldest one
    /// goes: a client of ours sends its request at once, so what waits long is not one.
    fn start(self: &Arc<Self>, stream: ControlStream) {
        let stream = Arc::new(stream);
        {
            let mut waiting = self.waiting.lock().unwrap_or_else(PoisonError::into_inner);
            if waiting.len() >= WAITING {
                let _ = waiting.remove(0).shutdown(std::net::Shutdown::Both);
            }
            waiting.push(Arc::clone(&stream));
        }
        let (port, served) = (Arc::clone(self), Arc::clone(&stream));
        let started = Builder::new()
            .name("tessera-control-client".to_owned())
            .spawn(move || port.serve(&served));
        if started.is_err() {
            self.heard(&stream);
        }
    }

    /// Takes `stream` off the connections that wait.
    fn heard(&self, stream: &Arc<ControlStream>) {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|waiting| !Arc::ptr_eq(waiting, stream));
    }

    /// Reads the one line of `stream` that says what it wants, and does it.
    fn serve(&self, stream: &Arc<ControlStream>) {
        let _ = stream.set_nonblocking(false);
        let mut line = String::new();
        let read = read_request(&mut BufReader::new(Bounded::new(stream)), &mut line);
        self.heard(stream);
        if read.is_err() || line.trim().is_empty() {
            return;
        }
        let token = self.secrets.token.as_deref();
        if opens_session(&line, token) {
            self.serve_preferences(stream);
            return;
        }
        // Held until the answer is out: a client that never reads it still takes a place.
        let place = place(&self.commands, COMMANDS);
        let reply = if place.is_some() {
            handle_client_line(
                &line,
                token,
                &self.sender,
                &self.waker,
                &self.starting,
                &self.preferences,
            )
        } else {
            ControlReply::busy()
        };
        let proof = self.secrets.proof.as_deref();
        answer(stream, &reply, proof.filter(|_| admitted(&line, token)));
    }

    /// Turns the connection into a preferences session. Buffered bytes after the first line
    /// belong to the session: the window waits for the acknowledgement before it sends more.
    fn serve_preferences(&self, stream: &ControlStream) {
        let proof = self.secrets.proof.as_deref();
        if self.starting.load(Ordering::Relaxed) {
            return answer(stream, &ControlReply::starting(), proof);
        }
        let Some(_place) = place(&self.sessions, SESSIONS) else {
            return answer(stream, &ControlReply::busy(), proof);
        };
        let (Ok(reading), Ok(writing), Ok(closing)) =
            (stream.try_clone(), stream.try_clone(), stream.try_clone())
        else {
            return;
        };
        let opened = ControlReply {
            ok: true,
            ..ControlReply::default()
        };
        answer(stream, &opened, proof);
        let _ = stream.set_read_timeout(None);
        let _ = stream.set_write_timeout(Some(CONTROL_TIMEOUT));
        serve_session(
            reading,
            writing,
            move || {
                let _ = closing.shutdown(std::net::Shutdown::Both);
            },
            &self.feed,
        );
    }
}

/// Writes `reply`, with the `proof` of the port for a client that knows its secret.
fn answer(stream: &ControlStream, reply: &ControlReply, proof: Option<&str>) {
    let mut answer = reply.to_json_value();
    if let Some(proof) = proof {
        answer[PROOF] = proof.into();
    }
    // Built first: the many pieces of a large answer, each sent alone, can outlast its time.
    let _ = Bounded::new(stream).write_all(format!("{answer}\n").as_bytes());
}

/// Reads the answer on `stream`, and believes it only with `proof`, when the port has one. Only
/// the proof is read before that, as the port does with the secret of a request.
fn read_answer(stream: &ControlStream, proof: Option<&str>) -> Result<ControlReply, AppError> {
    #[derive(serde::Deserialize)]
    struct Shown {
        proof: String,
    }
    let mut line = String::new();
    BufReader::new(Bounded::new(stream).take(ANSWER_LIMIT))
        .read_line(&mut line)
        .map_err(failed)?;
    if !line.ends_with('\n') {
        return Err(failed("the answer on the control port is not complete"));
    }
    if let Some(proof) = proof
        && !serde_json::from_str::<Shown>(&line).is_ok_and(|shown| shown.proof == proof)
    {
        return Err(failed("the program on the control port is not Tessera"));
    }
    let mut answer: serde_json::Value = serde_json::from_str(&line).map_err(failed)?;
    // Taken out: a command can print the rest.
    if let Some(answer) = answer.as_object_mut() {
        answer.remove(PROOF);
    }
    Ok(ControlReply::from_value(&answer))
}

/// A stream that ends [`CONTROL_TIMEOUT`] after it began, however slowly the other side sends or
/// reads: a timeout of the socket alone starts again with every byte.
struct Bounded<'a> {
    stream: &'a ControlStream,
    until: Instant,
}

impl<'a> Bounded<'a> {
    fn new(stream: &'a ControlStream) -> Self {
        Self {
            stream,
            until: Instant::now() + CONTROL_TIMEOUT,
        }
    }

    fn left(&self) -> std::io::Result<Option<Duration>> {
        match self.until.saturating_duration_since(Instant::now()) {
            Duration::ZERO => Err(std::io::ErrorKind::TimedOut.into()),
            left => Ok(Some(left)),
        }
    }
}

// macOS refuses a timeout for a socket whose other side is gone, and that one never blocks.
impl Read for Bounded<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let _ = self.stream.set_read_timeout(self.left()?);
        self.stream.read(buffer)
    }
}

impl Write for Bounded<'_> {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let _ = self.stream.set_write_timeout(self.left()?);
        // A small part: a Unix socket starts its timeout again inside one call, whenever it has room.
        self.stream.write(&bytes[..bytes.len().min(8 * 1024)])
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.stream.flush()
    }
}

/// The stream a preferences window speaks the controller's protocol on.
#[cfg(unix)]
pub(super) type ControlStream = std::os::unix::net::UnixStream;
#[cfg(not(unix))]
pub(super) type ControlStream = std::net::TcpStream;

/// Connects to `runtime_dir`'s controller and turns the connection into a preferences session:
/// the handshake line is acknowledged before the session's own wire starts.
pub(super) fn open_preferences_stream(
    runtime_dir: &Path,
) -> Result<(ControlStream, ControlStream), AppError> {
    let (stream, secrets) = connect(runtime_dir)?;
    let mut writer = stream.try_clone().map_err(failed)?;
    writeln!(
        writer,
        "{}",
        WireCommand::PreferencesSession.to_json_line(secrets.token.as_deref())
    )
    .and_then(|()| writer.flush())
    .map_err(failed)?;
    let opened = read_answer(&stream, secrets.proof.as_deref())?;
    let _ = stream.set_read_timeout(None);
    if !opened.ok {
        return Err(opened.into_error("the controller refused the preferences session"));
    }
    Ok((stream, writer))
}

/// Sends `command`, and waits for a controller that is still starting. The read of the diagnostic
/// report does not wait: a slow start is what it is read for.
pub(super) fn send_wire_command(
    runtime_dir: &Path,
    command: WireCommand,
) -> Result<ControlReply, AppError> {
    let wait = match command {
        WireCommand::ReadReconciliation => Duration::ZERO,
        _ => START_WAIT,
    };
    send_within(runtime_dir, &command, wait)
}

/// Sends `command` until the controller has started, for at most `wait`.
pub(super) fn send_within(
    runtime_dir: &Path,
    command: &WireCommand,
    wait: Duration,
) -> Result<ControlReply, AppError> {
    let until = Instant::now() + wait;
    loop {
        match send_once(runtime_dir, command) {
            Ok(reply) if reply.is_starting() && Instant::now() < until => {}
            // A concurrent Linux launch can hold the claim before publishing its listener.
            #[cfg(target_os = "linux")]
            Err(error)
                if matches!(command, WireCommand::OpenPreferences)
                    && error.message_id() == message_ids::NOT_RUNNING
                    && Instant::now() < until => {}
            result => return result,
        }
        std::thread::sleep(START_RETRY);
    }
}

fn send_once(runtime_dir: &Path, command: &WireCommand) -> Result<ControlReply, AppError> {
    let (mut stream, secrets) = connect(runtime_dir)?;
    stream
        .set_write_timeout(Some(CONTROL_TIMEOUT))
        .map_err(failed)?;
    writeln!(stream, "{}", command.to_json_line(secrets.token.as_deref()))
        .and_then(|()| stream.flush())
        .map_err(failed)?;
    read_answer(&stream, secrets.proof.as_deref())
}
