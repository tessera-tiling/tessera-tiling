// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ControlPort, ControlReply, WireCommand, send_control_request_in, send_wire_command};
use tessera_control::{Request, Response};

#[test]
fn every_sync_command_round_trips_the_wire_line() {
    let commands = [
        WireCommand::ReadSync,
        WireCommand::SetSyncFolder {
            folder: "/home/me/Dropbox".to_owned(),
        },
        WireCommand::DisableSync,
        WireCommand::SyncNow,
        WireCommand::ResolveSyncConflict {
            key: "layouts/a.js".to_owned(),
            take_remote: true,
        },
    ];
    for command in commands {
        let line = command.to_json_line(Some("t"));
        let (token, parsed) = WireCommand::parse_line(&line).expect("the line parses");
        assert_eq!(token.as_deref(), Some("t"));
        assert_eq!(parsed.to_json_line(Some("t")), line);
    }
}

/// The secret follows from nothing that another user can read: two starts share none.
#[test]
fn the_secret_of_the_port_is_random() {
    let (first, second) = (
        super::transport::secret().expect("randomness"),
        super::transport::secret().expect("randomness"),
    );

    assert!(first != second, "two starts share the secret");
    assert_eq!(first.len(), 32, "128 bits as hexadecimal digits");
}

/// Only the whole secret opens the port, for a command and for a session alike.
#[rstest::rstest]
#[case::the_secret(Some("0a1b"), true)]
#[case::another_of_its_length(Some("0a1c"), false)]
#[case::its_start(Some("0a1"), false)]
#[case::longer(Some("0a1b0"), false)]
#[case::empty(Some(""), false)]
#[case::none(None, false)]
fn only_the_secret_opens_the_port(#[case] token: Option<&str>, #[case] admitted: bool) {
    let (sender, _jobs) = std::sync::mpsc::sync_channel(1);
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let asked = std::sync::atomic::AtomicBool::new(false);
    let line = WireCommand::OpenPreferences.to_json_line(token);

    let reply =
        super::handle_client_line(&line, Some("0a1b"), &sender, &waker, &false.into(), &asked);

    assert_eq!(reply.ok, admitted);
    assert_eq!(
        asked.into_inner(),
        admitted,
        "a refused request runs nothing"
    );
    let session = WireCommand::PreferencesSession.to_json_line(token);
    assert_eq!(super::opens_session(&session, Some("0a1b")), admitted);
}

/// Nothing of a request is read before its secret is right: reading a large one costs memory.
#[rstest::rstest]
#[case::another_shape(r#"[{"":0},{"":0}]"#)]
#[case::an_unknown_command(r#"{"op":"nothing","token":"0a1c"}"#)]
#[case::no_json("nope")]
fn a_request_without_the_secret_is_refused_unread(#[case] line: &str) {
    let (sender, _jobs) = std::sync::mpsc::sync_channel(1);
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let asked = std::sync::atomic::AtomicBool::new(false);

    let reply =
        super::handle_client_line(line, Some("0a1b"), &sender, &waker, &false.into(), &asked);

    assert_eq!(reply.error.as_deref(), Some("unauthorized control request"));
}

/// The folder and the socket are closed to other users, also when the folder was open.
#[cfg(unix)]
#[test]
fn the_socket_and_its_folder_are_closed_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    let dir = tempfile::tempdir().expect("runtime directory");
    std::fs::set_permissions(dir.path(), std::fs::Permissions::from_mode(0o777)).unwrap();
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode();

    assert_eq!(mode(dir.path()) & 0o777, 0o700);
    assert_eq!(
        mode(&dir.path().join("tessera-control.sock")) & 0o777,
        0o600
    );
}

/// The socket has its mode as soon as it has its name.
#[cfg(unix)]
#[test]
fn the_socket_is_never_seen_open_to_other_users() {
    use std::os::unix::fs::PermissionsExt;
    for _ in 0..200 {
        let dir = tempfile::tempdir().expect("runtime directory");
        let socket = dir.path().join("tessera-control.sock");
        let first_seen = std::thread::spawn(move || {
            loop {
                if let Ok(seen) = std::fs::metadata(&socket) {
                    return seen.permissions().mode() & 0o777;
                }
                std::hint::spin_loop();
            }
        });
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let port = ControlPort::start_in(dir.path(), waker);
        assert!(port.thread.is_some(), "the port is open");
        assert_eq!(first_seen.join().expect("the watcher"), 0o600);
    }
}

/// A connection to the port in `dir` that has sent `line`, and reads for ten seconds at most.
fn client(dir: &std::path::Path, line: &str) -> super::transport::ControlStream {
    use std::io::Write;
    let (mut stream, _) = super::transport::connect(dir).expect("the port listens");
    stream
        .set_read_timeout(Some(std::time::Duration::from_secs(10)))
        .expect("a bounded read");
    stream.write_all(line.as_bytes()).expect("writes");
    stream
}

/// Clients that say nothing, or stop in the middle of a request, take no turn from the others.
#[rstest::rstest]
#[case::one_that_says_nothing(1, "")]
#[case::one_that_sends_half_a_request(1, "{\"op\":\"open_pre")]
#[case::more_than_the_port_lets_wait(crate::platform::control::transport::WAITING + 1, "{")]
fn a_client_that_never_finishes_its_request_blocks_nobody(
    #[case] clients: usize,
    #[case] sent: &str,
) {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let _held: Vec<_> = (0..clients).map(|_| client(dir.path(), sent)).collect();
    let asked = std::time::Instant::now();

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert!(reply.ok, "{reply:?}");
    assert!(port.take_open_preferences());
    assert!(
        asked.elapsed() < super::CONTROL_TIMEOUT / 2,
        "the command waited for a client that says nothing: {:?}",
        asked.elapsed()
    );
}

/// The port keeps few connections that never said what they want: the oldest one goes.
#[test]
fn the_oldest_silent_client_makes_room_for_a_new_one() {
    use std::io::Read;
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let mut oldest = client(dir.path(), "");
    let asked = std::time::Instant::now();
    let _held: Vec<_> = (0..super::transport::WAITING)
        .map(|_| client(dir.path(), ""))
        .collect();

    let _ = oldest.read(&mut [0]);

    assert!(
        asked.elapsed() < super::CONTROL_TIMEOUT / 2,
        "the oldest connection stayed open"
    );
}

/// A script that starts many commands at once loses none of them: also when every one connected
/// before the first one spoke, and when the main loop is busy until the last one has.
#[test]
fn a_burst_of_commands_loses_none() {
    use std::io::{BufRead, BufReader, Write};
    const BURST: usize = 40;
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let jobs = port.receiver.as_ref().expect("the port listens");
    let mut clients: Vec<_> = (0..BURST).map(|_| client(dir.path(), "")).collect();
    let (_, secrets) = super::transport::connect(dir.path()).expect("the port listens");
    let line = WireCommand::ReadProfiles.to_json_line(secrets.token.as_deref());

    for client in &mut clients {
        let _ = writeln!(client, "{line}");
    }
    let asked: Vec<_> = (0..BURST)
        .map_while(|_| jobs.recv_timeout(std::time::Duration::from_secs(2)).ok())
        .collect();
    for job in asked {
        let _ = job
            .reply
            .send(Response::Json(serde_json::json!({ "ok": true })));
    }

    let answered = clients
        .into_iter()
        .filter(|client| {
            let mut answer = String::new();
            BufReader::new(client).read_line(&mut answer).is_ok()
                && ControlReply::from_json_str(&answer).is_ok_and(|reply| reply.ok)
        })
        .count();
    assert_eq!(answered, BURST);
}

/// Commands that keep coming while others are answered wait for the next turn of the main loop,
/// which has the windows of the user to look after.
#[test]
fn commands_that_keep_coming_leave_the_main_loop_its_turn() {
    use std::future::Future;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    /// A program that asks again as soon as it has its answer.
    struct Busy {
        jobs: std::sync::mpsc::SyncSender<super::ControlJob>,
        answer: Mutex<Option<tokio::sync::oneshot::Receiver<Response>>>,
        asked: AtomicUsize,
    }
    impl Busy {
        fn ask(self: Arc<Self>) {
            if self.asked.fetch_add(1, Ordering::Relaxed) >= 10 * super::QUEUE_CAPACITY {
                return;
            }
            let (reply, mut answer) = tokio::sync::oneshot::channel();
            let waker = Arc::clone(&self).into();
            let pending = std::pin::Pin::new(&mut answer)
                .poll(&mut std::task::Context::from_waker(&waker))
                .is_pending();
            assert!(pending, "nobody answered yet");
            *self.answer.lock().expect("no panic") = Some(answer);
            let request = Request::Local(tessera_control::LocalRequest::ReadProfiles);
            let _ = self.jobs.try_send(super::ControlJob {
                number: None,
                request,
                deadline: super::CONTROL_TIMEOUT,
                reply,
            });
        }
    }
    impl std::task::Wake for Busy {
        fn wake(self: Arc<Self>) {
            self.ask();
        }
    }

    let dir = tempfile::tempdir().expect("configuration directory");
    let config = dir.path().join("tessera.yml");
    std::fs::write(&config, "layouts: [tall]\n").expect("writes");
    let factory: &'static _ = Box::leak(Box::new(tessera_app_test_support::harness::Factory(
        Arc::default(),
    )));
    let (session, _) = crate::wiring::App::load_with_registry_and_env(
        config,
        "en",
        &tessera_backend::BackendRegistry::new().register(factory),
        Box::new(crate::wiring::SystemClock),
        crate::wiring::StartupEnv::hermetic(),
    )
    .expect("the configuration loads");
    let (jobs, receiver) = std::sync::mpsc::sync_channel(super::QUEUE_CAPACITY);
    let mut port = ControlPort::disabled();
    port.receiver = Some(receiver);
    port.starting.store(true, Ordering::Relaxed);
    let busy = Arc::new(Busy {
        jobs,
        answer: Mutex::default(),
        asked: AtomicUsize::new(0),
    });
    Arc::clone(&busy).ask();

    port.run_jobs(
        &std::cell::RefCell::new(session),
        &std::cell::RefCell::new(super::PendingOps::default()),
    );

    let asked = busy.asked.load(Ordering::Relaxed);
    assert!(asked > 1, "the program asked again");
    assert!(asked <= super::QUEUE_CAPACITY + 1, "{asked}");
    assert!(
        !port.starting.load(Ordering::Relaxed),
        "the first turn of the main loop ends the start"
    );
}

/// A port whose file outlived Tessera can belong to another program: what it says is not believed.
#[cfg(not(unix))]
#[rstest::rstest]
#[case::no_proof(r#"{"ok":true,"pid":1}"#)]
#[case::another_proof(r#"{"ok":true,"pid":1,"proof":"0a1b"}"#)]
fn a_program_on_the_port_of_an_old_file_is_not_believed(#[case] answer: &'static str) {
    use std::io::{BufRead, BufReader, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let taken = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let number = taken.local_addr().expect("its number").port();
    std::fs::write(
        super::transport::port_path(
            dir.path(),
            super::transport::session_scope().expect("session"),
        ),
        format!("{number}\ntoken\nproof\n"),
    )
    .expect("the old file");
    let stranger = std::thread::spawn(move || {
        (0..2)
            .map(|_| {
                let (mut stream, _) = taken.accept().expect("a client");
                let mut asked = String::new();
                BufReader::new(&stream)
                    .read_line(&mut asked)
                    .expect("a request");
                writeln!(stream, "{answer}").expect("answers");
                asked
            })
            .collect::<String>()
    });

    let command = send_wire_command(dir.path(), WireCommand::OpenPreferences);
    let session = super::transport::open_preferences_stream(dir.path());

    assert!(command.is_err(), "{command:?}");
    assert!(session.is_err());
    let asked = stranger.join().expect("the other program ends");
    assert!(
        !asked.contains("proof"),
        "the command told the proof: {asked}"
    );
}

/// The proof goes only to who knows the secret, and never into the answer a command shows.
#[cfg(not(unix))]
#[test]
fn the_port_proves_itself_only_to_who_knows_its_secret() {
    use std::io::{BufRead, BufReader};
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);

    let admitted = send_wire_command(dir.path(), WireCommand::OpenPreferences);
    let guessed = WireCommand::OpenPreferences.to_json_line(Some("0a1b"));
    let mut refused = String::new();
    BufReader::new(client(dir.path(), &format!("{guessed}\n")))
        .read_line(&mut refused)
        .expect("an answer");

    let admitted = admitted.expect("the port proved itself");
    assert!(admitted.ok, "{admitted:?}");
    assert!(!admitted.to_json_value().to_string().contains("proof"));
    assert!(super::transport::open_preferences_stream(dir.path()).is_ok());
    assert!(refused.contains("unauthorized"), "{refused}");
    assert!(!refused.contains("proof"), "{refused}");
}

/// A client that never reads its answer holds its own connection, not the port.
#[test]
fn a_client_that_never_reads_its_answer_blocks_nobody() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let (_, secrets) = super::transport::connect(dir.path()).expect("the port listens");
    let line = WireCommand::ReadProfiles.to_json_line(secrets.token.as_deref());
    let _deaf = client(dir.path(), &format!("{line}\n"));
    let job = port
        .receiver
        .as_ref()
        .expect("the port listens")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the request reaches the session");
    let more_than_a_socket_holds = "x".repeat(16 * 1024 * 1024);
    job.reply
        .send(Response::Json(serde_json::json!({
            "ok": true,
            "profiles": more_than_a_socket_holds,
        })))
        .expect("the connection waits");
    let asked = std::time::Instant::now();

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert!(reply.ok, "{reply:?}");
    assert!(
        asked.elapsed() < super::CONTROL_TIMEOUT / 2,
        "the command waited for a client that never reads: {:?}",
        asked.elapsed()
    );
}

/// A client that takes a little now and then does not buy more time either: at the limit the port
/// gives up the answer, and with it the thread and its place.
#[test]
fn a_client_that_reads_its_answer_slowly_is_given_up_at_the_time_limit() {
    use std::io::Read;
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let (_, secrets) = super::transport::connect(dir.path()).expect("the port listens");
    let line = WireCommand::ReadProfiles.to_json_line(secrets.token.as_deref());
    let mut slow = client(dir.path(), &format!("{line}\n"));
    let job = port
        .receiver
        .as_ref()
        .expect("the port listens")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the request reaches the session");
    let more_than_a_socket_holds = "x".repeat(16 * 1024 * 1024);
    job.reply
        .send(Response::Json(serde_json::json!({
            "ok": true,
            "profiles": more_than_a_socket_holds,
        })))
        .expect("the connection waits");
    let asked = std::time::Instant::now();

    let mut part = [0; 4096];
    while asked.elapsed() < super::CONTROL_TIMEOUT + std::time::Duration::from_secs(1) {
        let _ = slow.read(&mut part).expect("a part of the answer");
        // The pace of the client is what is tested; no result waits for it.
        std::thread::park_timeout(std::time::Duration::from_millis(20));
    }
    let mut rest = Vec::new();
    slow.read_to_end(&mut rest).expect("the port closed");

    assert!(
        !rest.ends_with(b"\n"),
        "the port still wrote after its time limit"
    );
}

/// A client that never reads keeps its place until its time is over, so such clients cannot pile
/// up beyond the commands the port answers at once.
#[test]
fn clients_that_never_read_count_among_the_commands_in_progress() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let jobs = port.receiver.as_ref().expect("the port listens");
    let (_, secrets) = super::transport::connect(dir.path()).expect("the port listens");
    let line = WireCommand::ReadProfiles.to_json_line(secrets.token.as_deref());
    let more_than_a_socket_holds = "x".repeat(4 * 1024 * 1024);
    let _deaf: Vec<_> = (0..super::transport::COMMANDS)
        .map(|_| {
            let deaf = client(dir.path(), &format!("{line}\n"));
            let job = jobs
                .recv_timeout(std::time::Duration::from_secs(5))
                .expect("the request reaches the session");
            job.reply
                .send(Response::Json(serde_json::json!({
                    "ok": true,
                    "profiles": more_than_a_socket_holds,
                })))
                .expect("the connection waits");
            deaf
        })
        .collect();

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert_eq!(reply.error.as_deref(), Some("daemon busy"));
}

/// A byte now and then does not buy more time: the limit counts from the connection.
#[test]
fn a_client_that_sends_byte_by_byte_is_closed_at_the_time_limit() {
    use std::io::{ErrorKind, Read, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let connected = std::time::Instant::now();
    let mut slow = client(dir.path(), "{");
    slow.set_read_timeout(Some(super::CONTROL_TIMEOUT / 20))
        .expect("a bounded read");

    // The read ends at its timeout while the port waits, and at once when the port closed.
    while slow.write_all(b" ").is_ok()
        && slow
            .read(&mut [0])
            .is_err_and(|error| matches!(error.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut))
    {
        assert!(
            connected.elapsed() < super::CONTROL_TIMEOUT * 2,
            "every byte bought the client more time"
        );
    }
}

/// A request without an end is dropped at the size limit, not kept in memory.
#[test]
fn a_request_without_an_end_is_dropped_at_the_limit() {
    use std::io::{Read, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let _port = ControlPort::start_in(dir.path(), waker);
    let mut endless = client(dir.path(), "");
    endless
        .set_write_timeout(Some(std::time::Duration::from_secs(10)))
        .expect("a bounded write");
    // The system can hold several megabytes on the way, so only far more shows that the port read on.
    let chunk = vec![b'x'; 1024 * 1024];

    let sent = (0..64)
        .take_while(|_| endless.write_all(&chunk).is_ok())
        .count();

    let mut answer = Vec::new();
    let _ = endless.read_to_end(&mut answer);
    assert!(sent < 64, "the port took a request of 64 megabytes");
    assert!(answer.is_empty(), "a request without an end has no answer");
}

#[test]
fn a_reply_keeps_the_answer_beyond_its_known_fields() {
    let reply =
        ControlReply::from_json_str(r#"{"ok":true,"sync":{"enabled":true}}"#).expect("a reply");

    let echoed = ControlReply::from_json_str(&reply.to_json_value().to_string()).expect("a reply");

    assert!(echoed.ok);
    assert_eq!(
        echoed.body.and_then(|body| body.get("sync").cloned()),
        Some(serde_json::json!({ "enabled": true }))
    );
}

#[test]
fn a_second_start_asks_the_running_instance_to_open_preferences_once() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    assert!(!port.take_open_preferences(), "nothing asked yet");

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the control port answers");

    assert!(reply.ok, "the request is accepted: {reply:?}");
    assert_eq!(reply.action.as_deref(), Some("open_preferences"));
    assert!(
        port.take_open_preferences(),
        "the instance is asked to open Preferences"
    );
    assert!(!port.take_open_preferences(), "one request opens it once");
}

#[test]
fn layout_suggestions_cross_the_control_port_with_their_report() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let runtime_dir = dir.path().to_owned();
    let client = std::thread::spawn(move || {
        super::send_control_request_in(
            &runtime_dir,
            Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions),
        )
    });

    let job = port
        .receiver
        .as_ref()
        .expect("the port is listening")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the request reaches the session");
    assert_eq!(
        job.request,
        Request::Local(tessera_control::LocalRequest::ReadLayoutSuggestions)
    );
    let report = serde_json::json!([{ "output": "dp-1", "suggestion": "row" }]);
    let _ = job.reply.send(Response::Json(
        serde_json::json!({ "ok": true, "outputs": report }),
    ));

    let reply = client
        .join()
        .expect("the client thread ends")
        .expect("the control port answers");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.outputs, Some(report));
}

/// Sends `request` from a client thread and answers the job the daemon receives with `answer`.
fn round_trip(
    request: Request,
    answer: serde_json::Value,
) -> (Request, Result<super::ControlReply, crate::AppError>) {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::start_in(dir.path(), waker);
    let path = dir.path().to_owned();
    let client = std::thread::spawn(move || send_control_request_in(&path, request));
    let job = port
        .receiver
        .as_ref()
        .expect("the port listens")
        .recv_timeout(std::time::Duration::from_secs(5))
        .expect("the daemon receives the request");
    job.reply
        .send(Response::Json(answer))
        .expect("the client waits");
    (job.request, client.join().expect("the client ends"))
}

/// An answer that breaks off is an error, also when what arrived reads as a whole one.
#[cfg(unix)]
#[test]
fn an_answer_that_breaks_off_is_not_believed() {
    use std::io::{BufRead, BufReader, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let listener = std::os::unix::net::UnixListener::bind(dir.path().join("tessera-control.sock"))
        .expect("a socket");
    let broken = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().expect("a client");
        let mut asked = String::new();
        BufReader::new(&stream)
            .read_line(&mut asked)
            .expect("a request");
        stream.write_all(br#"{"ok":true}"#).expect("answers");
    });

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences);

    broken.join().expect("the other end closes");
    let error = reply.expect_err("the answer has no end");
    assert!(format!("{error:?}").contains("not complete"), "{error:?}");
}

/// The answer about sync holds both texts of every conflict, so it can be larger than any request.
#[test]
fn an_answer_larger_than_a_request_may_be_arrives_whole() {
    let conflicts = serde_json::json!({ "ok": true, "conflicts": "x".repeat(4 * 1024 * 1024) });

    let (_, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::ReadSync),
        conflicts.clone(),
    );

    let body = reply
        .expect("the control port answers")
        .body
        .expect("a body");
    assert!(body["conflicts"] == conflicts["conflicts"], "cut");
}

#[test]
fn the_profile_requests_reach_the_daemon_and_carry_its_whole_answer() {
    let report = serde_json::json!({ "profiles": [{ "name": "work" }], "active": "work" });
    let (request, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::ReadProfiles),
        report.clone(),
    );
    assert!(matches!(
        request,
        Request::Local(tessera_control::LocalRequest::ReadProfiles)
    ));
    let reply = reply.expect("the control port answers");
    assert_eq!(
        reply.body.as_ref().and_then(|body| body.get("profiles")),
        report.get("profiles")
    );
    assert_eq!(
        reply.body.as_ref().and_then(|body| body.get("active")),
        report.get("active")
    );

    let (request, _) = round_trip(
        Request::Local(tessera_control::LocalRequest::UseProfile(Some(
            "work".to_owned(),
        ))),
        serde_json::json!({ "ok": true, "active": "work" }),
    );
    assert!(
        matches!(request, Request::Local(tessera_control::LocalRequest::UseProfile(Some(name))) if name == "work")
    );

    let (request, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::UseProfile(None)),
        serde_json::json!({ "ok": true, "active": null }),
    );
    assert!(matches!(
        request,
        Request::Local(tessera_control::LocalRequest::UseProfile(None))
    ));
    assert!(reply.expect("the control port answers").ok);
}

#[test]
fn the_session_requests_reach_the_daemon_and_carry_its_whole_answer() {
    let report = serde_json::json!({
        "ok": true,
        "sessions": [{ "name": "work", "saved_at_unix": 7, "entries": 2 }],
        "restoring": false,
    });
    let (request, reply) = round_trip(
        Request::Local(tessera_control::LocalRequest::ReadSessions),
        report.clone(),
    );
    assert!(matches!(
        request,
        Request::Local(tessera_control::LocalRequest::ReadSessions)
    ));
    let reply = reply.expect("the control port answers");
    assert!(reply.ok);
    assert_eq!(
        reply.body.as_ref().and_then(|body| body.get("sessions")),
        report.get("sessions")
    );

    let ok = serde_json::json!({ "ok": true });
    for request in [
        Request::Local(tessera_control::LocalRequest::SaveSession {
            name: "work".into(),
            replace: true,
        }),
        Request::Local(tessera_control::LocalRequest::RestoreSession {
            name: "work".into(),
            launch: true,
        }),
        Request::Local(tessera_control::LocalRequest::DeleteSession {
            name: "work".into(),
            force: true,
        }),
        Request::Local(tessera_control::LocalRequest::RenameSession {
            from: "work".into(),
            to: "home".into(),
        }),
    ] {
        let (received, reply) = round_trip(request.clone(), ok.clone());
        assert_eq!(received, request);
        assert!(reply.expect("the control port answers").ok);
    }
}

#[test]
fn a_licence_reload_crosses_the_wire() {
    let line = WireCommand::ReloadAccess.to_json_line(Some("t"));
    let (token, command) = WireCommand::parse_line(&line).expect("a known command");
    assert_eq!(token.as_deref(), Some("t"));
    assert!(matches!(command, WireCommand::ReloadAccess));
}

#[test]
fn a_reply_keeps_the_error_id_and_the_licence_report() {
    let reply = ControlReply::from_json_str(
        r#"{"ok":false,"error":"error-pro-required","error_id":"error-pro-required","license":{"status":"free"},"exit_status":4}"#,
    )
    .expect("a reply");
    assert_eq!(reply.error_id.as_deref(), Some("error-pro-required"));
    assert_eq!(reply.license, Some(serde_json::json!({"status": "free"})));
    let error = reply.into_error("fallback");
    assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_PRO_REQUIRED);
    assert_eq!(error.exit_code(), 4);
    let round = ControlReply::from_json_str(&reply_json(
        &ControlReply::from_json_str(
            r#"{"ok":false,"error_id":"error-pro-required","license":{"status":"free"},"exit_status":4}"#,
        )
        .expect("a reply"),
    ))
    .expect("a reply");
    assert_eq!(round.error_id.as_deref(), Some("error-pro-required"));
    assert_eq!(round.license, Some(serde_json::json!({"status": "free"})));
    assert_eq!(round.exit_status, Some(4));
}

#[test]
fn a_reply_without_an_error_id_is_a_command_failure() {
    let reply = ControlReply::from_json_str(r#"{"ok":false,"error":"boom"}"#).expect("a reply");
    let error = reply.into_error("fallback");
    assert_eq!(error.message_id(), crate::message_ids::COMMAND);
    assert_eq!(error.exit_code(), 1);
}

fn reply_json(reply: &ControlReply) -> String {
    reply.to_json_value().to_string()
}

#[test]
fn stopping_the_port_ends_the_blocked_listener_without_polling() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let mut port = ControlPort::start_in(dir.path(), waker);

    let listener = port.shutdown().expect("the listener thread is running");

    listener
        .join()
        .expect("stopping wakes the blocked accept and the listener ends");
}

#[test]
fn the_reconciliation_read_reaches_the_daemon_and_carries_its_view() {
    let view = serde_json::json!({ "pending": [2], "orders": [], "resync_required": false });
    let (request, reply) = round_trip(
        Request::Read(tessera_control::ReadRequest::ReadReconciliation),
        view.clone(),
    );
    assert!(matches!(
        request,
        Request::Read(tessera_control::ReadRequest::ReadReconciliation)
    ));
    let body = reply.expect("the control port answers").body;
    assert_eq!(
        body.as_ref().and_then(|body| body.get("pending")),
        view.get("pending")
    );
}

#[cfg(windows)]
#[test]
fn two_sessions_have_a_port_each_even_after_an_upgrade() {
    let dir = tempfile::tempdir().expect("runtime directory");
    std::fs::write(dir.path().join("tessera-control.port"), "old file").expect("legacy port");
    let error = super::transport::connect(dir.path())
        .err()
        .expect("no session file");
    assert_eq!(error.message_id(), crate::message_ids::NOT_RUNNING);
}

#[test]
fn two_sessions_have_a_port_each() {
    use super::transport::{connect_tcp, port_path};
    use std::io::{Read, Write};
    let dir = tempfile::tempdir().expect("runtime directory");
    let first = port_path(dir.path(), 1);
    let second = port_path(dir.path(), 2);
    assert_ne!(first, second);
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listen");
    let number = listener.local_addr().expect("address").port();
    std::fs::write(&second, format!("{number}\nsecond\nproof\n")).expect("second port");
    std::fs::write(&first, "invalid").expect("first port");
    std::fs::remove_file(first).expect("first session stops");
    assert!(connect_tcp(dir.path(), 1).is_err());
    let (mut client, secrets) = connect_tcp(dir.path(), 2).expect("second still running");
    assert_eq!(secrets.token.as_deref(), Some("second"));
    let (mut server, _) = listener.accept().expect("connection");
    client.write_all(b"ping").expect("command");
    let mut bytes = [0; 4];
    server.read_exact(&mut bytes).expect("receive");
    assert_eq!(&bytes, b"ping");
    server.write_all(b"pong").expect("answer");
    client.read_exact(&mut bytes).expect("reply");
    assert_eq!(&bytes, b"pong");
}

/// While the controller starts no main loop answers. A command waits for it and then runs; the
/// read of the diagnostic report says at once that the controller is starting.
#[test]
fn a_command_waits_for_a_controller_that_is_starting() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
    let port = ControlPort::open(dir.path(), waker, true);

    let report = send_wire_command(dir.path(), WireCommand::ReadReconciliation)
        .expect("the port answers during the start");
    assert!(report.is_starting(), "{report:?}");

    let late = std::time::Duration::from_millis(250);
    let refused = super::transport::send_within(dir.path(), &WireCommand::ReadSync, late)
        .expect("the port answers during the start");
    assert_eq!(
        refused.into_error("sync").message_id(),
        crate::message_ids::STARTING
    );

    let path = dir.path().to_path_buf();
    let client = std::thread::spawn(move || send_wire_command(&path, WireCommand::ReadSync));
    let jobs = port.receiver.as_ref().expect("an open port");
    assert!(jobs.recv_timeout(late).is_err(), "the command did not wait");
    assert!(!client.is_finished(), "the command did not wait");
    port.starting
        .store(false, std::sync::atomic::Ordering::Relaxed);
    let job = jobs
        .recv_timeout(super::START_WAIT)
        .expect("the command arrives after the start");
    let _ = job
        .reply
        .send(Response::Json(serde_json::json!({ "ok": true })));
    let reply = client.join().expect("the client").expect("an answer");
    assert!(reply.ok, "{reply:?}");
}

/// A killed controller leaves its socket: the reader is told that none runs, not of the socket.
#[cfg(unix)]
#[test]
fn a_leftover_socket_reads_as_no_running_controller() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let missing = send_wire_command(dir.path(), WireCommand::ReadSync).unwrap_err();
    let socket = dir.path().join("tessera-control.sock");
    drop(std::os::unix::net::UnixListener::bind(&socket).expect("binds"));
    assert!(socket.exists());

    let refused = send_wire_command(dir.path(), WireCommand::ReadSync).unwrap_err();

    for error in [missing, refused] {
        assert_eq!(error.message_id(), crate::message_ids::NOT_RUNNING);
        assert_eq!(error.detail(), None);
    }
}

/// A controller that ends late leaves the port of the one that started after it alone.
#[test]
fn a_port_that_closes_late_keeps_the_file_of_the_next_one() {
    let dir = tempfile::tempdir().expect("runtime directory");
    let port = || {
        let (waker, wakes) = crate::platform::wake_channel().expect("a wake channel");
        (ControlPort::start_in(dir.path(), waker), wakes)
    };
    let mut ending = port();
    // The time of a file can be as coarse as a tick of the system clock: this one is older.
    let (_, opened) = ending.0.cleanup_path.as_mut().expect("an open port");
    *opened = opened.map(|time| time - std::time::Duration::from_secs(1));
    let (next, _wakes) = port();

    drop(ending);

    let reply = send_wire_command(dir.path(), WireCommand::OpenPreferences)
        .expect("the next controller answers");
    assert!(reply.ok, "{reply:?}");
    assert!(next.take_open_preferences());
}

#[cfg(unix)]
mod runtime_folder;
