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
    CONTROL_TIMEOUT, ControlReply, Listening, WireCommand, handle_client_line, opens_session,
};

#[cfg(unix)]
const CONTROL_SOCKET_NAME: &str = "tessera-control.sock";
#[cfg(not(unix))]
const CONTROL_TCP_FILE: &str = "tessera-control.port";

/// The connections that may wait at once without having said what they want.
pub(super) const WAITING: usize = 64;
/// The commands the port answers at once, and the preferences sessions it serves at once.
pub(super) const COMMANDS: usize = 32;
const SESSIONS: usize = 16;
/// The pause after the system refused to hand over a connection (no file handle left).
const ACCEPT_PAUSE: Duration = Duration::from_millis(100);

/// A new secret for the port: 128 bits of the operating system's randomness, as hexadecimal
/// digits. It takes no argument, so nothing another user can read enters it.
#[cfg(any(not(unix), test))]
pub(super) fn secret() -> std::io::Result<String> {
    let bits = crate::platform::machine_id_bits()?;
    Ok(format!("{:032x}", u128::from_be_bytes(bits)))
}

fn failed(error: impl std::fmt::Display) -> AppError {
    AppError::with_detail(message_ids::COMMAND, error.to_string())
}

/// The socket in `runtime_dir`, only when the program behind it runs as this user: a folder that
/// other users can write to could hold a socket of theirs. It needs no secret.
#[cfg(unix)]
pub(super) fn connect(runtime_dir: &Path) -> Result<(ControlStream, Option<String>), AppError> {
    let stream = ControlStream::connect(runtime_dir.join(CONTROL_SOCKET_NAME)).map_err(failed)?;
    tessera_control::peer::verify_peer(&stream).map_err(failed)?;
    Ok((stream, None))
}

/// The port that `runtime_dir`'s file names, and the secret it asks for.
#[cfg(not(unix))]
pub(super) fn connect(runtime_dir: &Path) -> Result<(ControlStream, Option<String>), AppError> {
    let content = std::fs::read_to_string(runtime_dir.join(CONTROL_TCP_FILE)).map_err(failed)?;
    let mut lines = content.lines().map(str::trim);
    let port = lines.next().and_then(|port| port.parse::<u16>().ok());
    let token = lines.next().filter(|token| !token.is_empty());
    let (Some(port), Some(token)) = (port, token) else {
        return Err(failed("malformed control port file"));
    };
    let stream = ControlStream::connect(("127.0.0.1", port)).map_err(failed)?;
    Ok((stream, Some(token.to_owned())))
}

#[cfg(unix)]
pub(super) fn bind_and_spawn(
    runtime_dir: &Path,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
    stop: Arc<AtomicBool>,
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
) -> Result<Listening, std::io::Error> {
    use std::os::unix::fs::PermissionsExt;
    use std::os::unix::net::{UnixListener, UnixStream};

    std::fs::create_dir_all(runtime_dir)?;
    let _ = std::fs::set_permissions(runtime_dir, std::fs::Permissions::from_mode(0o700));
    let socket_path = runtime_dir.join(CONTROL_SOCKET_NAME);
    if socket_path.exists() {
        let _ = std::fs::remove_file(&socket_path);
    }
    let listener = UnixListener::bind(&socket_path)?;
    let _ = std::fs::set_permissions(&socket_path, std::fs::Permissions::from_mode(0o600));
    let port = Port::new(None, sender, waker, preferences, feed);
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
    preferences: Arc<AtomicBool>,
    feed: PreferencesFeed,
) -> Result<Listening, std::io::Error> {
    use std::net::TcpListener;

    std::fs::create_dir_all(runtime_dir)?;
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let address = listener.local_addr()?;
    let port = address.port();
    let token = secret()?;
    let port_file = runtime_dir.join(CONTROL_TCP_FILE);
    std::fs::write(&port_file, format!("{port}\n{token}\n"))?;
    let port = Port::new(Some(token), sender, waker, preferences, feed);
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
    token: Option<String>,
    sender: SyncSender<ControlJob>,
    waker: LoopWaker,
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
        token: Option<String>,
        sender: SyncSender<ControlJob>,
        waker: LoopWaker,
        preferences: Arc<AtomicBool>,
        feed: PreferencesFeed,
    ) -> Self {
        Self {
            token,
            sender,
            waker,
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
        if opens_session(&line, self.token.as_deref()) {
            self.serve_preferences(stream);
            return;
        }
        // Held until the answer is out: a client that never reads it still takes a place.
        let place = place(&self.commands, COMMANDS);
        let reply = if place.is_some() {
            handle_client_line(
                &line,
                self.token.as_deref(),
                &self.sender,
                &self.waker,
                &self.preferences,
            )
        } else {
            ControlReply::busy()
        };
        answer(stream, &reply);
    }

    /// Turns the connection into a preferences session. Buffered bytes after the first line
    /// belong to the session: the window waits for the acknowledgement before it sends more.
    fn serve_preferences(&self, stream: &ControlStream) {
        let Some(_place) = place(&self.sessions, SESSIONS) else {
            return answer(stream, &ControlReply::busy());
        };
        let (Ok(reading), Ok(writing), Ok(closing)) =
            (stream.try_clone(), stream.try_clone(), stream.try_clone())
        else {
            return;
        };
        let _ = writeln!(Bounded::new(stream), "{{\"ok\":true}}");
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

fn answer(stream: &ControlStream, reply: &ControlReply) {
    let _ = writeln!(Bounded::new(stream), "{}", reply.to_json_value());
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
        self.stream.write(bytes)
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
    let (stream, token) = connect(runtime_dir)?;
    let mut writer = stream.try_clone().map_err(failed)?;
    writeln!(
        writer,
        "{}",
        WireCommand::PreferencesSession.to_json_line(token.as_deref())
    )
    .and_then(|()| writer.flush())
    .map_err(failed)?;
    let mut ack = String::new();
    {
        let _ = stream.set_read_timeout(Some(CONTROL_TIMEOUT));
        BufReader::new(&stream)
            .read_line(&mut ack)
            .map_err(failed)?;
        let _ = stream.set_read_timeout(None);
    }
    if !ControlReply::from_json_str(&ack).is_ok_and(|reply| reply.ok) {
        return Err(failed("the controller refused the preferences session"));
    }
    Ok((stream, writer))
}

pub(super) fn send_wire_command(
    runtime_dir: &Path,
    command: WireCommand,
) -> Result<ControlReply, AppError> {
    let (mut stream, token) = connect(runtime_dir)?;
    stream
        .set_read_timeout(Some(CONTROL_TIMEOUT))
        .and_then(|()| stream.set_write_timeout(Some(CONTROL_TIMEOUT)))
        .map_err(failed)?;
    writeln!(stream, "{}", command.to_json_line(token.as_deref()))
        .and_then(|()| stream.flush())
        .map_err(failed)?;
    let mut reply = String::new();
    BufReader::new(&stream)
        .read_line(&mut reply)
        .map_err(failed)?;
    ControlReply::from_json_str(&reply).map_err(failed)
}
