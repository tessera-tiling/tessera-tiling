// SPDX-License-Identifier: Elastic-2.0
// The stdio bridge: lines both ways, over a new connection when the daemon closed the last
// one, and a typed error without a daemon.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use tessera_mcp::bridge::{BridgeError, Trust, run, run_as};
use tessera_mcp::policy::Policy;
use tessera_mcp::server::{TesseraServer, Timeouts, serve};

use crate::common::FakePort;

/// A `Write` the test can read back from another thread.
#[derive(Clone, Default)]
struct Sink(Arc<(Mutex<Vec<u8>>, Condvar)>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let (bytes, written) = &*self.0;
        bytes.lock().unwrap().extend_from_slice(buf);
        written.notify_one();
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

impl Sink {
    fn text(&self) -> String {
        String::from_utf8(self.0.0.lock().unwrap().clone()).unwrap()
    }

    fn wait_for(&self, expected: &[u8]) {
        let (bytes, written) = &*self.0;
        let (bytes, _) = written
            .wait_timeout_while(bytes.lock().unwrap(), Duration::from_secs(5), |bytes| {
                bytes.as_slice() != expected
            })
            .unwrap();
        assert_eq!(bytes.as_slice(), expected);
    }
}

/// A temporary directory the bridge trusts: private to this user, as the
/// daemon leaves the directory of its socket (`tempfile` honours the umask).
fn private_tempdir() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().unwrap();
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    dir
}

/// Echoes every line back until the peer closes.
fn echo_daemon(listener: UnixListener) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        listener.set_nonblocking(true).unwrap();
        tessera_mcp::bridge::runtime().unwrap().block_on(async {
            let listener = tokio::net::UnixListener::from_std(listener).unwrap();
            let (stream, _) = listener.accept().await.unwrap();
            let (reader, mut writer) = stream.into_split();
            let mut lines = BufReader::new(reader).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                writer
                    .write_all(format!("echo:{line}\n").as_bytes())
                    .await
                    .unwrap();
            }
        });
    })
}

#[test]
fn bridge_copies_lines_both_ways() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = echo_daemon(UnixListener::bind(&socket).unwrap());
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    let sink = Sink::default();
    let out = sink.clone();
    let bridge = std::thread::spawn(move || run(&socket, stdin, out));

    agent.write_all(b"{\"a\":1}\n{\"b\":2}\n").unwrap();
    sink.wait_for(b"echo:{\"a\":1}\necho:{\"b\":2}\n");

    drop(agent); // the agent closing stdin ends the session
    bridge.join().unwrap().unwrap();
    daemon.join().unwrap();
}

/// The agent application on the other end of a bridge's standard streams.
struct Agent {
    stdin: UnixStream,
    stdout: BufReader<UnixStream>,
}

impl Agent {
    /// An agent, and the input and output its bridge gets.
    fn pair() -> (Self, UnixStream, UnixStream) {
        let (stdin, input) = UnixStream::pair().unwrap();
        let (stdout, output) = UnixStream::pair().unwrap();
        stdout
            .set_read_timeout(Some(Duration::from_secs(5)))
            .unwrap();
        let stdout = BufReader::new(stdout);
        (Self { stdin, stdout }, input, output)
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap();
    }

    fn receive(&mut self) -> Value {
        let mut line = String::new();
        self.stdout.read_line(&mut line).expect("an answer in time");
        serde_json::from_str(&line).expect("one JSON document per line")
    }

    fn ask(&mut self, message: &Value) -> Value {
        self.send(message);
        self.receive()
    }
}

fn initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 0, "method": "initialize", "params": {
        "protocolVersion": tessera_mcp::PROTOCOL_VERSION, "capabilities": {},
        "clientInfo": {"name": "test", "version": "0"},
    }})
}

fn initialized() -> Value {
    json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
}

fn request(id: u64, method: &str, params: &Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

/// What an agent of protocol 2026-07-28 puts in each request instead of a handshake.
fn metadata() -> Value {
    json!({"_meta": {
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "0"},
        "io.modelcontextprotocol/clientCapabilities": {},
    }})
}

/// The real server behind `listener`, with a short idle limit; it tells each connection it
/// closed.
fn idling_daemon(listener: UnixListener) -> mpsc::Receiver<()> {
    let (closed, connection_closed) = mpsc::channel();
    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();
        for stream in listener.incoming() {
            let stream = stream.unwrap();
            stream.set_nonblocking(true).unwrap();
            let server = TesseraServer::new(Arc::new(FakePort::default()), Policy::read_only());
            let timeouts = Timeouts {
                idle: Duration::from_millis(200),
                ..Timeouts::default()
            };
            runtime.block_on(async {
                let (read, write) = tokio::net::UnixStream::from_std(stream)
                    .unwrap()
                    .into_split();
                let _ = serve(server, read, write, timeouts).await;
            });
            if closed.send(()).is_err() {
                return;
            }
        }
    });
    connection_closed
}

/// An agent starts its bridge once, so an idle pause must cost it nothing, whichever way it
/// opened the session.
#[test]
fn a_request_after_an_idle_close_is_answered_over_a_new_connection() {
    for (opening, params) in [
        (vec![initialize(), initialized()], json!({})),
        (vec![], metadata()),
    ] {
        let dir = private_tempdir();
        let socket = dir.path().join("mcp.sock");
        let connection_closed = idling_daemon(UnixListener::bind(&socket).unwrap());
        let (mut agent, input, output) = Agent::pair();
        let bridge = std::thread::spawn(move || run(&socket, input, output));

        for message in &opening {
            agent.send(message);
        }
        if !opening.is_empty() {
            assert_eq!(agent.receive()["id"], 0);
        }
        for id in [1, 2] {
            let mut answer = agent.ask(&request(id, "tools/list", &params));
            if answer["method"] == "notifications/tools/list_changed" {
                answer = agent.receive();
            }
            assert_eq!(answer["id"], id, "{answer}");
            assert!(answer["result"]["tools"].is_array(), "{answer}");
            connection_closed
                .recv_timeout(Duration::from_secs(5))
                .expect("the idle limit closes the connection");
        }
        drop(agent);
        bridge.join().unwrap().unwrap();
    }
}

/// Reads `lines` lines of one connection, answers each request among them and closes.
fn answering_connection(listener: &UnixListener, lines: usize) -> Vec<Value> {
    let (stream, _) = listener.accept().unwrap();
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    (0..lines)
        .map(|_| {
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let message: Value = serde_json::from_str(&line).unwrap();
            if message["method"] == "subscriptions/listen" {
                let params = json!({"notifications": {}, "_meta": {
                    "io.modelcontextprotocol/subscriptionId": message["id"],
                }});
                let method = "notifications/subscriptions/acknowledged";
                let answer = json!({"jsonrpc": "2.0", "method": method, "params": params});
                writeln!(&stream, "{answer}").unwrap();
            } else if let Some(id) = message.get("id") {
                let answer = json!({"jsonrpc": "2.0", "id": id, "result": {}});
                writeln!(&stream, "{answer}").unwrap();
            }
            message
        })
        .collect()
}

#[test]
fn a_new_connection_gets_the_handshake_and_the_standing_subscriptions() {
    let subscribe = |id, uri| request(id, "resources/subscribe", &json!({"uri": uri}));
    let standing = [
        initialize(),
        initialized(),
        subscribe(1, "tessera://session/state"),
        request(
            2,
            "subscriptions/listen",
            &json!({"notifications": {"toolsListChanged": true}}),
        ),
    ];
    let ended = [
        subscribe(3, "tessera://session/rules"),
        request(
            4,
            "resources/unsubscribe",
            &json!({"uri": "tessera://session/rules"}),
        ),
    ];
    let first: Vec<Value> = standing.iter().chain(&ended).cloned().collect();
    let ping = request(9, "ping", &json!({}));

    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let (closed, connection_closed) = mpsc::channel();
    let lines = [first.len(), standing.len() + 1];
    let daemon = std::thread::spawn(move || {
        lines.map(|lines| {
            let seen = answering_connection(&listener, lines);
            closed.send(()).unwrap();
            seen
        })
    });
    let (mut agent, input, output) = Agent::pair();
    let bridge = std::thread::spawn(move || run(&socket, input, output));

    for message in &first {
        agent.send(message);
        if message.get("id").is_some() {
            agent.receive();
        }
    }
    connection_closed.recv().unwrap();
    // The agent sees the answer to its own request and none to a repeated line. The tools may
    // have changed while nobody could tell it.
    let notice = "notifications/tools/list_changed";
    agent.send(&ping);
    assert_eq!(
        agent.receive(),
        json!({"jsonrpc": "2.0", "method": notice}),
        "the session of `initialize`"
    );
    let subscription = json!({"_meta": {"io.modelcontextprotocol/subscriptionId": 2}});
    assert_eq!(
        agent.receive(),
        json!({"jsonrpc": "2.0", "method": notice, "params": subscription})
    );
    assert_eq!(agent.receive()["id"], 9);
    drop(agent);
    bridge.join().unwrap().unwrap();
    let [opened, reopened] = daemon.join().unwrap();
    assert_eq!(opened, first);
    let repeated: Vec<Value> = standing.into_iter().chain([ping]).collect();
    assert_eq!(reopened, repeated);
}

/// A refusal costs the agent one answer, not its session.
#[test]
fn a_refused_reconnect_answers_the_request_with_the_reason_and_the_next_one_tries_again() {
    let (daemon, first) = UnixStream::pair().unwrap();
    let (second, mut later) = UnixStream::pair().unwrap();
    let mut reopened = vec![Ok(second), Err("MCP is off".to_owned())];
    let (mut agent, input, output) = Agent::pair();
    let bridge =
        std::thread::spawn(move || relay(first, || reopened.pop().unwrap(), input, output));

    agent.send(&request(1, "ping", &json!({})));
    let mut line = String::new();
    BufReader::new(daemon.try_clone().unwrap())
        .read_line(&mut line)
        .unwrap();
    writeln!(&daemon, r#"{{"jsonrpc":"2.0","id":1,"result":{{}}}}"#).unwrap();
    assert_eq!(agent.receive()["id"], 1);
    drop(daemon);

    // Nobody waits for the answer to a notification, so it asks for no connection.
    agent.send(&json!({"jsonrpc": "2.0", "method": "notifications/progress"}));
    let refused = agent.ask(&request(2, "ping", &json!({})));
    assert_eq!(refused["id"], 2);
    assert_eq!(refused["error"]["message"], "MCP is off");

    writeln!(later, r#"{{"jsonrpc":"2.0","id":3,"result":{{}}}}"#).unwrap();
    let answer = agent.ask(&request(3, "ping", &json!({})));
    assert_eq!((&answer["id"], &answer["result"]), (&json!(3), &json!({})));
    drop(later);
    drop(agent);
    bridge.join().unwrap().unwrap();
}

/// The agent cannot see that the connection behind the bridge ended, so a request the daemon
/// took and never answered must not wait for ever.
#[test]
fn a_request_in_flight_fails_when_the_daemon_closes() {
    let (daemon, first) = UnixStream::pair().unwrap();
    let (mut agent, input, output) = Agent::pair();
    let bridge =
        std::thread::spawn(move || relay(first, || Err("not reached".to_owned()), input, output));
    let mut requests = BufReader::new(daemon.try_clone().unwrap()).lines();

    agent.send(&request(1, "ping", &json!({})));
    agent.send(&request(2, "tools/call", &json!({"name": "list_windows"})));
    assert_eq!(requests.by_ref().take(2).count(), 2);
    writeln!(&daemon, r#"{{"jsonrpc":"2.0","id":1,"result":{{}}}}"#).unwrap();
    drop((daemon, requests));

    assert_eq!(agent.receive()["id"], 1);
    let lost = agent.receive();
    assert_eq!(lost["id"], 2);
    assert_eq!(
        lost["error"]["message"],
        BridgeError::ClosedWithoutReply.to_string()
    );
    drop(agent);
    bridge.join().unwrap().unwrap();
}

/// Reads requests until the peer half-closes, then sends the in-flight replies.
fn draining_daemon(listener: UnixListener) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

        listener.set_nonblocking(true).unwrap();
        tessera_mcp::bridge::runtime().unwrap().block_on(async {
            let listener = tokio::net::UnixListener::from_std(listener).unwrap();
            let (stream, _) = listener.accept().await.unwrap();
            let (reader, mut writer) = stream.into_split();
            let mut lines = BufReader::new(reader).lines();
            let mut requests = Vec::new();
            while let Some(line) = lines.next_line().await.unwrap() {
                requests.push(line);
            }
            for request in requests {
                writer
                    .write_all(format!("reply:{request}\n").as_bytes())
                    .await
                    .unwrap();
            }
        });
    })
}

#[test]
fn bridge_relays_the_replies_that_follow_the_end_of_input() {
    // `printf '<init>\n<call>\n' | tessera mcp`: the requests, then end of input.
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = draining_daemon(UnixListener::bind(&socket).unwrap());
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    let sink = Sink::default();
    let out = sink.clone();
    let bridge = std::thread::spawn(move || run(&socket, stdin, out));

    agent.write_all(b"{\"a\":1}\n{\"b\":2}\n").unwrap();
    drop(agent);

    bridge.join().unwrap().unwrap();
    assert_eq!(sink.text(), "reply:{\"a\":1}\nreply:{\"b\":2}\n");
    daemon.join().unwrap();
}

/// An input that breaks is not an end of input: the session ends with the
/// error, without waiting for a daemon that would still answer.
struct BrokenInput;

impl std::io::Read for BrokenInput {
    fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("input broke"))
    }
}

#[test]
fn bridge_ends_with_the_error_when_the_input_fails() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = echo_daemon(UnixListener::bind(&socket).unwrap());
    let result = run(&socket, BrokenInput, Sink::default());
    assert!(matches!(result, Err(BridgeError::Io(_))), "{result:?}");
    daemon.join().unwrap();
}

#[test]
fn bridge_reports_a_missing_daemon_with_a_typed_error() {
    let dir = private_tempdir();
    let socket = dir.path().join("absent.sock");
    let (_agent, stdin) = UnixStream::pair().unwrap();
    match run(&socket, stdin, Sink::default()) {
        Err(BridgeError::DaemonNotRunning(path)) => assert_eq!(path, socket),
        other => panic!("expected DaemonNotRunning, got {other:?}"),
    }
}

/// Accepts, reads until the peer half-closes (or hangs up), then closes
/// without a byte: what the daemon does at its connection cap.
fn silent_daemon(listener: UnixListener, hang_up_at_once: bool) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        use tokio::io::{AsyncBufReadExt, BufReader};

        listener.set_nonblocking(true).unwrap();
        tessera_mcp::bridge::runtime().unwrap().block_on(async {
            let listener = tokio::net::UnixListener::from_std(listener).unwrap();
            let (stream, _) = listener.accept().await.unwrap();
            if !hang_up_at_once {
                let mut lines = BufReader::new(stream).lines();
                while let Ok(Some(_)) = lines.next_line().await {}
            }
        });
    })
}

#[test]
fn bridge_reports_a_daemon_that_hangs_up_on_a_request_without_replying() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = silent_daemon(UnixListener::bind(&socket).unwrap(), true);
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    let sink = Sink::default();
    let out = sink.clone();
    let bridge = std::thread::spawn(move || run(&socket, stdin, out));

    agent
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n")
        .unwrap();
    // The agent keeps stdin open: only the daemon hanging up ends the bridge.
    let result = bridge.join().unwrap();
    assert!(
        matches!(result, Err(BridgeError::ClosedWithoutReply)),
        "{result:?}"
    );
    assert_eq!(sink.text(), "");
    daemon.join().unwrap();
    drop(agent);
}

/// Same hang-up, but the input ends right after the request: `forward_lines`
/// returns, so only the `id` classification tells a request from a notification.
#[test]
fn bridge_reports_a_silent_close_after_a_request_followed_by_end_of_input() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = silent_daemon(UnixListener::bind(&socket).unwrap(), false);
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    let bridge = std::thread::spawn(move || run(&socket, stdin, Sink::default()));

    agent
        .write_all(b"{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"initialize\"}\n")
        .unwrap();
    drop(agent);
    let result = bridge.join().unwrap();
    assert!(
        matches!(result, Err(BridgeError::ClosedWithoutReply)),
        "{result:?}"
    );
    daemon.join().unwrap();
}

#[test]
fn bridge_reports_a_daemon_that_hangs_up_before_the_agent_sent_anything() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = silent_daemon(UnixListener::bind(&socket).unwrap(), true);
    let (agent, stdin) = UnixStream::pair().unwrap();
    let result = run(&socket, stdin, Sink::default());
    assert!(
        matches!(result, Err(BridgeError::ClosedWithoutReply)),
        "{result:?}"
    );
    daemon.join().unwrap();
    drop(agent);
}

/// Notifications get no reply: a stream of only those, then end of input, is
/// a clean session even though the daemon closes without a byte.
#[test]
fn bridge_accepts_a_quiet_close_after_a_notification_only_input() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let daemon = silent_daemon(UnixListener::bind(&socket).unwrap(), false);
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    let bridge = std::thread::spawn(move || run(&socket, stdin, Sink::default()));

    agent
        .write_all(b"{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n")
        .unwrap();
    drop(agent);
    bridge.join().unwrap().unwrap();
    daemon.join().unwrap();
}

fn foreign(uid: u32) -> u32 {
    uid.wrapping_add(1)
}

#[test]
fn bridge_refuses_an_endpoint_of_another_uid_before_connecting() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    listener.set_nonblocking(true).unwrap();
    let own = Trust::own();
    let (_agent, stdin) = UnixStream::pair().unwrap();
    let sink = Sink::default();
    let result = run_as(
        &socket,
        Trust {
            endpoint: foreign(own.endpoint),
            peer: own.peer,
        },
        stdin,
        sink.clone(),
    );
    assert!(
        matches!(result, Err(BridgeError::Untrusted(_))),
        "{result:?}"
    );
    assert_eq!(
        listener.accept().unwrap_err().kind(),
        std::io::ErrorKind::WouldBlock,
        "connected to an untrusted endpoint"
    );
    assert_eq!(sink.text(), "");
}

#[test]
fn bridge_refuses_a_daemon_process_of_another_uid_and_relays_nothing() {
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut seen = String::new();
        BufReader::new(stream).read_line(&mut seen).unwrap();
        seen
    });
    let own = Trust::own();
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    writeln!(
        agent,
        "{{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"ping\"}}"
    )
    .unwrap();
    drop(agent);
    let result = run_as(
        &socket,
        Trust {
            endpoint: own.endpoint,
            peer: foreign(own.peer),
        },
        stdin,
        Sink::default(),
    );
    match result {
        Err(BridgeError::Untrusted(tessera_mcp::ipc::IpcError::Peer(
            tessera_control::peer::PeerError::Foreign { peer, owner },
        ))) => {
            assert_eq!(peer, own.peer);
            assert_eq!(owner, foreign(own.peer));
        }
        other => panic!("expected ForeignPeer, got {other:?}"),
    }
    assert_eq!(
        daemon.join().unwrap(),
        "",
        "the request must not be relayed"
    );
}

/// A line of `MAX_FRAME_BYTES + 1` bytes is refused, not buffered: the bridge
/// ends with an `InvalidData` error and the daemon never sees the line.
#[test]
fn bridge_refuses_an_input_line_above_the_frame_limit() {
    use tessera_mcp::server::MAX_FRAME_BYTES;
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let daemon = std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut received = Vec::new();
        let _ = std::io::Read::read_to_end(&mut &stream, &mut received);
        received.len()
    });
    let (mut agent, stdin) = UnixStream::pair().unwrap();
    let bridge = std::thread::spawn(move || run(&socket, stdin, Sink::default()));
    let mut line = vec![b'a'; MAX_FRAME_BYTES + 1];
    line.push(b'\n');
    let _ = agent.write_all(&line);
    let result = bridge.join().unwrap();
    match result {
        Err(BridgeError::Io(error)) => assert_eq!(error.kind(), std::io::ErrorKind::InvalidData),
        other => panic!("expected InvalidData, got {other:?}"),
    }
    assert!(daemon.join().unwrap() <= MAX_FRAME_BYTES);
    drop(agent);
}

/// Same ceiling for the daemon -> stdout direction.
#[test]
fn bridge_refuses_a_daemon_line_above_the_frame_limit() {
    use tessera_mcp::server::MAX_FRAME_BYTES;
    let dir = private_tempdir();
    let socket = dir.path().join("mcp.sock");
    let listener = UnixListener::bind(&socket).unwrap();
    let daemon = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut line = vec![b'a'; MAX_FRAME_BYTES + 1];
        line.push(b'\n');
        let _ = stream.write_all(&line);
        let _ = std::io::Read::read(&mut stream, &mut [0u8; 1]);
    });
    let (agent, stdin) = UnixStream::pair().unwrap();
    let sink = Sink::default();
    let result = run(&socket, stdin, sink.clone());
    match result {
        Err(BridgeError::Io(error)) => assert_eq!(error.kind(), std::io::ErrorKind::InvalidData),
        other => panic!("expected InvalidData, got {other:?}"),
    }
    assert_eq!(sink.text(), "");
    drop(agent);
    daemon.join().unwrap();
}

fn relay(
    first: UnixStream,
    mut reopen: impl FnMut() -> Result<UnixStream, String>,
    input: impl std::io::Read + Send + 'static,
    output: impl Write,
) -> Result<(), BridgeError> {
    let convert = |socket: UnixStream| {
        socket.set_nonblocking(true).unwrap();
        tokio::net::UnixStream::from_std(socket).unwrap()
    };
    tessera_mcp::bridge::runtime()?.block_on(async {
        tessera_mcp::bridge::relay(convert(first), || reopen().map(convert), input, output).await
    })
}
