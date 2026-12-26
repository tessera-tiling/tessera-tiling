// SPDX-License-Identifier: Elastic-2.0
//! The `tessera mcp` stdio bridge: an agent speaks MCP on stdin/stdout and the
//! daemon speaks it on a local socket. The bridge copies lines both ways, so
//! protocol bytes never touch stderr.
//!
//! An agent starts its bridge once and does not start it again, while the daemon
//! closes a connection that idles. The bridge therefore outlives a connection: it
//! remembers the lines that opened the session and repeats them when the next
//! request needs a new one. Those lines and the requests still unanswered are all
//! it reads of the protocol.

use std::io::{self, BufRead, BufReader, Read, Write};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use tokio::io::{
    AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader as AsyncReader, ReadHalf, WriteHalf,
};
use tokio::sync::mpsc;
#[cfg(unix)]
type Client = tokio::net::UnixStream;
#[cfg(windows)]
type Client = tokio::net::windows::named_pipe::NamedPipeClient;
type Reader = AsyncReader<ReadHalf<Client>>;
use std::thread;

#[cfg(unix)]
use rustix::process::geteuid;
use serde_json::{Value, json};

use crate::ipc::{self, IpcError};
use crate::server::{HANDSHAKE_TIMEOUT, MAX_FRAME_BYTES};

#[derive(Debug, thiserror::Error)]
pub enum BridgeError {
    /// Nothing listens on the socket (missing file or refused connection).
    #[error("no Tessera MCP daemon at {0}")]
    DaemonNotRunning(PathBuf),
    /// The daemon hung up without a single reply to a client that needed one
    /// (connection cap reached, or the peer was refused).
    #[error("the Tessera MCP daemon closed the connection without replying")]
    ClosedWithoutReply,
    /// The socket or its directory belongs to someone else, or the process
    /// that answered is not this user's: nothing was relayed.
    #[error("the MCP socket is not trusted: {0}")]
    Untrusted(IpcError),
    #[error("MCP bridge I/O failed: {0}")]
    Io(#[from] io::Error),
}

/// Connects to `socket` and relays until the input ends or fails.
///
/// The end of `input` only half-closes the socket: the daemon answers what it
/// already received before it hangs up, and those replies are relayed too.
/// The thread reading `input` may stay blocked after an error: the process
/// exits right after, which releases it.
///
/// A daemon that hangs up later is reached again for the next request. One that
/// hangs up without a single byte is an error
/// ([`BridgeError::ClosedWithoutReply`]), unless the input ended having sent
/// only notifications: those get no reply.
pub fn run(
    socket: &Path,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<(), BridgeError> {
    run_as(socket, Trust::own(), input, output)
}

#[cfg(unix)]
/// Whose uid the bridge accepts on the daemon's end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trust {
    /// Owner of the socket's directory and of the socket file.
    pub endpoint: u32,
    /// Uid the kernel reports (`SO_PEERCRED`) for the process that answers.
    pub peer: u32,
}

#[cfg(unix)]
impl Trust {
    /// This process's euid for both: a daemon of the same user.
    pub fn own() -> Self {
        let uid = geteuid().as_raw();
        Self {
            endpoint: uid,
            peer: uid,
        }
    }
}

/// [`run`] against explicit uids, so the refusal of a foreign endpoint or
/// peer can be tested without a second user. Nothing is written to a socket
/// that fails a check.
pub fn run_as(
    socket: &Path,
    trust: Trust,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<(), BridgeError> {
    runtime()?.block_on(async {
        let reopen = || connect(socket, trust.clone()).map_err(|error| error.to_string());
        relay(connect(socket, trust.clone())?, reopen, input, output).await
    })
}

/// Opens the daemon's socket once its directory, file and answering process
/// pass the `trust` checks. A socket that is missing or refuses the
/// connection is [`BridgeError::DaemonNotRunning`].
#[cfg(unix)]
pub fn connect(socket: &Path, trust: Trust) -> Result<Client, BridgeError> {
    let not_running = |error: &io::Error| {
        matches!(
            error.kind(),
            io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
        )
    };
    ipc::verify_endpoint_as(socket, trust.endpoint).map_err(|error| match error {
        IpcError::Io(io) if not_running(&io) => BridgeError::DaemonNotRunning(socket.to_owned()),
        IpcError::Io(io) => BridgeError::Io(io),
        untrusted => BridgeError::Untrusted(untrusted),
    })?;
    let stream = UnixStream::connect(socket).map_err(|error| {
        if not_running(&error) {
            BridgeError::DaemonNotRunning(socket.to_owned())
        } else {
            BridgeError::Io(error)
        }
    })?;
    // The path check above can race a swap; the kernel's word on who answers
    // this connection cannot.
    tessera_control::peer::verify_peer_as(&stream, trust.peer)
        .map_err(|refused| BridgeError::Untrusted(refused.into()))?;
    stream.set_nonblocking(true)?;
    Ok(Client::from_std(stream)?)
}

#[cfg(windows)]
#[derive(Debug, Clone)]
pub enum Trust {
    Current,
    User(String),
}

#[cfg(windows)]
impl Trust {
    pub fn own() -> Self {
        Self::Current
    }
}

/// Open at Tokio's identification level. Only return the checked handle, never
/// reopen by name after verifying the owner.
#[cfg(windows)]
pub fn connect(socket: &Path, trust: Trust) -> Result<Client, BridgeError> {
    use tokio::net::windows::named_pipe::ClientOptions;
    use windows::Win32::Foundation::ERROR_PIPE_BUSY;
    let untrusted = |error| BridgeError::Untrusted(IpcError::Io(error));
    let user = match trust {
        Trust::Current => ipc::current_user().map_err(untrusted)?,
        Trust::User(user) => user,
    };
    let pipe = ClientOptions::new().open(socket).map_err(|error| {
        if error.kind() == io::ErrorKind::PermissionDenied {
            untrusted(error)
        } else if error.kind() == io::ErrorKind::NotFound
            || error.raw_os_error() == Some(ERROR_PIPE_BUSY.0 as i32)
        {
            BridgeError::DaemonNotRunning(socket.to_owned())
        } else {
            BridgeError::Io(error)
        }
    })?;
    ipc::verify_server_session(&pipe).map_err(untrusted)?;
    let owner = ipc::pipe_owner(&pipe).map_err(untrusted)?;
    ipc::pipe_policy::check_owner(&user, &owner).map_err(untrusted)?;
    Ok(pipe)
}

pub fn runtime() -> io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

async fn finish(daemon: &mut WriteHalf<Client>) -> io::Result<()> {
    #[cfg(unix)]
    {
        daemon.shutdown().await
    }
    #[cfg(windows)]
    {
        // write_all on an empty slice would elide the message.
        daemon.write(&[]).await.map(|_| ())
    }
}

async fn next_line(reader: &mut Reader) -> Line {
    let mut line = Vec::new();
    let limit = MAX_FRAME_BYTES as u64 + 1;
    let read = reader.take(limit).read_until(b'\n', &mut line).await?;
    check_size(&line, read)?;
    Ok((read > 0).then_some(line))
}

/// How many lines may wait for the relay before their reader pauses.
const QUEUED_LINES: usize = 64;

/// A JSON-RPC error of the server's own range: the request reached no session.
const UNREACHABLE: i32 = -32000;

const LISTEN: &str = "subscriptions/listen";
/// What ties a notice to the listen request that asked for it.
const SUBSCRIPTION_ID: &str = "io.modelcontextprotocol/subscriptionId";

/// One line, or `None` where its source ended.
type Line = io::Result<Option<Vec<u8>>>;

enum Event {
    Agent(Line),
    /// From the connection of that number.
    Daemon(usize, Line),
}

/// Relays between `input`, `output` and a daemon [`connect`] reached, with
/// the end-of-session rules of [`run`]. `reopen` reaches the daemon again, or
/// says why it cannot: the waiting request is answered with that reason, and the
/// next one tries again.
pub async fn relay(
    daemon: Client,
    reopen: impl FnMut() -> Result<Client, String>,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<(), BridgeError> {
    let (events, mut received) = mpsc::channel(QUEUED_LINES);
    let agent = events.clone();
    thread::spawn(move || {
        read_lines(BufReader::new(input), |line| {
            agent.blocking_send(Event::Agent(line))
        })
    });
    let mut relay = Relay {
        events,
        reopen,
        output,
        daemon: None,
        connection: 0,
        session: Session::default(),
        pending: Vec::new(),
        input_open: true,
        requested: false,
        replied: false,
    };
    let (reader, writer) = tokio::io::split(daemon);
    relay.adopt(writer, AsyncReader::new(reader));
    while let Some(event) = received.recv().await {
        match event {
            Event::Agent(Ok(Some(line))) => relay.forward(&line).await?,
            Event::Agent(Ok(None)) => {
                relay.input_open = false;
                // No more requests come; the replies to the last ones still follow.
                if let Some(daemon) = &mut relay.daemon
                    && let Err(error) = finish(daemon).await
                    && !hung_up(&error)
                {
                    return Err(error.into());
                }
            }
            Event::Daemon(_, Ok(Some(line))) => relay.deliver(&line)?,
            Event::Daemon(connection, Ok(None)) => relay.closed(connection)?,
            Event::Daemon(connection, Err(error)) if hung_up(&error) => relay.closed(connection)?,
            Event::Agent(Err(error)) | Event::Daemon(_, Err(error)) => return Err(error.into()),
        }
        if !relay.input_open && relay.daemon.is_none() {
            break;
        }
    }
    Ok(())
}

struct Relay<F, W> {
    events: mpsc::Sender<Event>,
    reopen: F,
    output: W,
    /// The open connection, `None` after the daemon closed it.
    daemon: Option<WriteHalf<Client>>,
    /// Its number; a line of an earlier connection can still arrive after it.
    connection: usize,
    session: Session,
    /// The requests without an answer, each with the connection it went to.
    pending: Vec<(usize, Value)>,
    input_open: bool,
    /// Whether the agent sent anything that needs an answer.
    requested: bool,
    /// Whether the daemon ever answered.
    replied: bool,
}

/// The lines that put a new connection where the last one was.
#[derive(Default)]
struct Session {
    /// `initialize` and the notification after it; empty for an agent that
    /// carries its metadata in every request instead.
    opening: Vec<Vec<u8>>,
    /// Each standing subscription, by its resource or by the id of its request.
    subscriptions: Vec<(Value, Vec<u8>)>,
}

impl Session {
    fn record(&mut self, message: &Value, line: &[u8]) {
        let params = &message["params"];
        match message["method"].as_str() {
            Some("initialize" | "notifications/initialized") => self.opening.push(line.to_vec()),
            Some("resources/subscribe") => self.subscribe(&params["uri"], line),
            Some("resources/unsubscribe") => self.unsubscribe(&params["uri"]),
            Some(LISTEN) => self.subscribe(&message["id"], line),
            Some("notifications/cancelled") => self.unsubscribe(&params["requestId"]),
            _ => {}
        }
    }

    fn subscribe(&mut self, key: &Value, line: &[u8]) {
        self.unsubscribe(key);
        self.subscriptions.push((key.clone(), line.to_vec()));
    }

    fn unsubscribe(&mut self, key: &Value) {
        self.subscriptions.retain(|(known, _)| known != key);
    }

    /// The notice of another tool list, in the form each part of the session takes it.
    fn tool_notices(&self) -> Vec<Value> {
        let notice = json!({"jsonrpc": "2.0", "method": "notifications/tools/list_changed"});
        let opened = (!self.opening.is_empty()).then(|| notice.clone());
        let listening = self.subscriptions.iter().filter_map(|(id, line)| {
            let request: Value = serde_json::from_slice(line).ok()?;
            let wanted = request["params"]["notifications"]["toolsListChanged"] == true;
            wanted.then(|| {
                let mut notice = notice.clone();
                notice["params"] = json!({"_meta": {SUBSCRIPTION_ID: id}});
                notice
            })
        });
        opened.into_iter().chain(listening).collect()
    }

    fn lines(&self) -> impl Iterator<Item = &Vec<u8>> {
        let subscriptions = self.subscriptions.iter().map(|(_, line)| line);
        self.opening.iter().chain(subscriptions)
    }
}

impl<F: FnMut() -> Result<Client, String>, W: Write> Relay<F, W> {
    /// Agent -> daemon, over a new connection when the last one is gone.
    ///
    /// `shortcut: a JSON-RPC batch array counts as no request; MCP dropped batches in 2025-06-18, revisit if a client still sends them.`
    async fn forward(&mut self, line: &[u8]) -> Result<(), BridgeError> {
        let message: Value = serde_json::from_slice(line).unwrap_or_default();
        let method = message["method"].as_str();
        let id = message.get("id");
        self.requested |= id.is_some();
        if method == Some("initialize") {
            self.session = Session::default();
        }
        let request = id.filter(|_| method.is_some());
        let mut reopened = false;
        loop {
            if self.daemon.is_none() {
                // Nobody waits for the answer to a notification: it opens nothing.
                let Some(id) = request else { break };
                if let Err(reason) = self.resume().await {
                    return self.refuse(id, &reason);
                }
                reopened = true;
            }
            let Some(daemon) = &mut self.daemon else {
                break;
            };
            match daemon.write_all(line).await {
                // Closed since the last line, so this one was never read.
                Err(error) if hung_up(&error) && self.replied && !reopened => self.daemon = None,
                Err(error) if !hung_up(&error) => return Err(error.into()),
                // Of a write that failed the reader of the connection tells the end.
                _ => {
                    if let Some(id) = request.filter(|_| method != Some(LISTEN)) {
                        self.pending.push((self.connection, id.clone()));
                    }
                    break;
                }
            }
        }
        self.session.record(&message, line);
        Ok(())
    }

    /// Daemon -> agent.
    fn deliver(&mut self, line: &[u8]) -> Result<(), BridgeError> {
        self.replied = true;
        let message: Value = serde_json::from_slice(line).unwrap_or_default();
        if message["method"].is_null()
            && let Some(id) = message.get("id")
        {
            self.pending.retain(|(_, waiting)| waiting != id);
            // The answer to a standing subscription is its end.
            self.session.unsubscribe(id);
        }
        self.write(line)
    }

    /// The daemon closed `connection`: what it left unanswered fails now, because
    /// the agent cannot see that the connection behind the bridge is gone.
    fn closed(&mut self, connection: usize) -> Result<(), BridgeError> {
        if !self.replied && (self.requested || self.input_open) {
            return Err(BridgeError::ClosedWithoutReply);
        }
        if connection == self.connection {
            self.daemon = None;
        }
        let (lost, waiting) = std::mem::take(&mut self.pending)
            .into_iter()
            .partition(|(number, _)| *number == connection);
        self.pending = waiting;
        let lost: Vec<(usize, Value)> = lost;
        lost.iter()
            .try_for_each(|(_, id)| self.refuse(id, &BridgeError::ClosedWithoutReply.to_string()))
    }

    /// Reaches the daemon again and repeats the session; the agent got the answers
    /// to those lines before. A change of the tools in between was told to nobody, so
    /// the agent is asked to read the list again.
    async fn resume(&mut self) -> Result<(), String> {
        let daemon = (self.reopen)()?;
        let (read, mut write) = tokio::io::split(daemon);
        let mut reader = AsyncReader::new(read);
        tokio::time::timeout(HANDSHAKE_TIMEOUT, self.replay(&mut write, &mut reader))
            .await
            .map_err(|error| error.to_string())?
            .map_err(|error| error.to_string())?;
        self.adopt(write, reader);
        for notice in self.session.tool_notices() {
            self.write(format!("{notice}\n").as_bytes())
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    async fn replay(
        &mut self,
        daemon: &mut WriteHalf<Client>,
        reader: &mut Reader,
    ) -> io::Result<()> {
        for line in self.session.lines() {
            daemon.write_all(line).await?;
            let sent: Value = serde_json::from_slice(line)?;
            let Some(id) = sent.get("id") else { continue };
            loop {
                let answer = next_line(reader)
                    .await?
                    .ok_or_else(|| io::Error::other(BridgeError::ClosedWithoutReply))?;
                if answers(&serde_json::from_slice(&answer)?, id) {
                    break;
                }
                self.output.write_all(&answer)?;
            }
        }
        Ok(())
    }

    /// Makes `daemon` the open connection and relays what `reader` gets from it.
    fn adopt(&mut self, daemon: WriteHalf<Client>, mut reader: Reader) {
        self.connection += 1;
        self.daemon = Some(daemon);
        let (events, connection) = (self.events.clone(), self.connection);
        tokio::spawn(async move {
            loop {
                let line = next_line(&mut reader).await;
                let last = !matches!(line, Ok(Some(_)));
                if events.send(Event::Daemon(connection, line)).await.is_err() || last {
                    break;
                }
            }
        });
    }

    fn refuse(&mut self, id: &Value, reason: &str) -> Result<(), BridgeError> {
        let error = json!({"code": UNREACHABLE, "message": reason});
        let answer = json!({"jsonrpc": "2.0", "id": id, "error": error});
        self.write(format!("{answer}\n").as_bytes())
    }

    /// Flushed per line, so the agent sees each message at once.
    fn write(&mut self, line: &[u8]) -> Result<(), BridgeError> {
        self.output.write_all(line)?;
        Ok(self.output.flush()?)
    }
}

/// Whether `message` settles the request `id`: its answer, or for a listen
/// request, which stays open, the acknowledgment.
fn answers(message: &Value, id: &Value) -> bool {
    message["method"].is_null() && message["id"] == *id
        || message["method"] == "notifications/subscriptions/acknowledged"
            && message["params"]["_meta"][SUBSCRIPTION_ID] == *id
}

fn hung_up(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::BrokenPipe | io::ErrorKind::ConnectionReset
    )
}

/// Sends each line of `source`, then its end or its failure.
fn read_lines<E>(mut source: impl BufRead, send: impl Fn(Line) -> Result<(), E>) {
    loop {
        let mut line = Vec::new();
        let read = read_bounded_line(&mut source, &mut line).map(|read| (read > 0).then_some(line));
        let last = !matches!(read, Ok(Some(_)));
        if send(read).is_err() || last {
            return;
        }
    }
}

/// Reads one line into `line`, refusing one longer than [`MAX_FRAME_BYTES`]
/// (the daemon's own transport ceiling) instead of buffering it. `Take` caps
/// the read, so memory stays bounded whatever the peer sends.
fn read_bounded_line(reader: &mut impl BufRead, line: &mut Vec<u8>) -> io::Result<usize> {
    let limit = MAX_FRAME_BYTES as u64 + 1;
    let read = reader.by_ref().take(limit).read_until(b'\n', line)?;
    check_size(line, read)?;
    Ok(read)
}

fn check_size(line: &[u8], read: usize) -> io::Result<()> {
    if read > MAX_FRAME_BYTES && line.last() != Some(&b'\n') {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("line exceeds {MAX_FRAME_BYTES} bytes"),
        ));
    }
    Ok(())
}
