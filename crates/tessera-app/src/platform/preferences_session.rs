// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences session on the control port: a window in its own process connects, reads the
//! model, sends its changes and hears the controller's updates, all over one long-lived
//! connection of line-delimited wire envelopes ([`tessera_ui::preferences::remote`]).
//!
//! The controller's session lives on the main thread and is not `Send`, so a connection thread
//! only carries lines: it queues each request for the main loop ([`PreferencesHub::run`]) and
//! writes back what the loop answers, and the loop pushes updates to every subscriber.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tessera_ui::integration::IntegrationProvider;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::remote::{
    Link, PreferencesService, ServerMessage, Wants, decode_server, integration_reply,
    is_integration_request,
};

use crate::platform::LoopWaker;

/// How long a connection waits for the main loop to answer one request.
const ANSWER_WAIT: Duration = Duration::from_secs(10);
const QUEUE_CAPACITY: usize = 32;
/// The lines a window may leave unread before the controller ends its session. The window's own
/// thread reads them as they come, so only one that hangs gets this far behind.
const UNREAD_LINES: usize = 64;
/// The most bytes of one request line.
const REQUEST_LIMIT: u64 = 1024 * 1024;

/// Reads one request line into `line`; an error when it has no end within the limit.
pub(crate) fn read_request(reader: &mut impl BufRead, line: &mut String) -> std::io::Result<usize> {
    let count = reader.by_ref().take(REQUEST_LIMIT).read_line(line)?;
    if count as u64 == REQUEST_LIMIT && !line.ends_with('\n') {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    Ok(count)
}

/// What a connection asks of the main loop.
enum Ask {
    /// One request line; the loop writes the answer to the connection itself, so that it keeps
    /// its place among the updates.
    Line(String, Connection),
    /// The controller's integration provider, for a change that runs on the connection's thread.
    Provider,
}

/// What the main loop answers.
enum Answer {
    /// Whether the line was a request.
    Answered(bool),
    Provider(Option<Arc<dyn IntegrationProvider>>),
}

/// One request waiting for the main loop.
struct Job {
    ask: Ask,
    reply: Sender<Answer>,
}

/// The lines of one connection, under the id of its session.
type Connection = (u64, SyncSender<String>);
/// The subscribed windows; each leaves the list when its connection ends (a window that exited
/// is then no window, not a dead one to wake).
type Subscribers = Arc<Mutex<Vec<Connection>>>;
static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Takes the session `id` off `sessions`.
fn forget<T>(sessions: &Mutex<Vec<(u64, T)>>, id: u64) {
    if let Ok(mut sessions) = sessions.lock() {
        sessions.retain(|(session, _)| *session != id);
    }
}

/// What closes each running connection from outside its reading thread. A closer holds the
/// socket open, so it leaves the list when its session ends.
type Closers = Arc<Mutex<Vec<(u64, Box<dyn Fn() + Send>)>>>;

/// Closes the connection of session `id`, so that its thread and its window learn of the end.
fn end(closers: &Closers, id: u64) {
    if let Ok(closers) = closers.lock() {
        for (_, close) in closers.iter().filter(|(session, _)| *session == id) {
            close();
        }
    }
}

/// The side the connection threads share with the main loop.
#[derive(Clone)]
pub(crate) struct PreferencesFeed {
    jobs: SyncSender<Job>,
    subscribers: Subscribers,
    closers: Closers,
    waker: LoopWaker,
}

/// The main loop's end: answers the queued requests and pushes updates.
pub(crate) struct PreferencesHub {
    jobs: Receiver<Job>,
    subscribers: Subscribers,
    closers: Closers,
}

impl Drop for PreferencesHub {
    /// A controller that stops closes every window's connection, so the windows end with it.
    fn drop(&mut self) {
        if let Ok(mut closers) = self.closers.lock() {
            for (_, close) in closers.drain(..) {
                close();
            }
        }
    }
}

/// A feed for the connection threads and the hub for the main loop.
pub(crate) fn preferences_channel(waker: LoopWaker) -> (PreferencesFeed, PreferencesHub) {
    let (jobs_tx, jobs_rx) = sync_channel(QUEUE_CAPACITY);
    let subscribers: Subscribers = Arc::default();
    let closers: Closers = Arc::default();
    (
        PreferencesFeed {
            jobs: jobs_tx,
            subscribers: Arc::clone(&subscribers),
            closers: Arc::clone(&closers),
            waker,
        },
        PreferencesHub {
            jobs: jobs_rx,
            subscribers,
            closers,
        },
    )
}

impl PreferencesHub {
    /// Answers every queued request from `service`, on the calling (main) thread. `true` when a
    /// change was among them, so the loop pushes the new model to the other subscribers.
    pub(crate) fn run(&self, service: &PreferencesService) -> bool {
        let mut answered = false;
        for job in self.jobs.try_iter() {
            match job.ask {
                Ask::Line(line, connection) => {
                    let reply = service.handle(&line);
                    answered |= reply.as_ref().is_some_and(|reply| !reply.subscribes);
                    if reply.as_ref().is_some_and(|reply| reply.subscribes)
                        && let Ok(mut subscribers) = self.subscribers.lock()
                    {
                        subscribers.push(connection.clone());
                    }
                    if job.reply.send(Answer::Answered(reply.is_some())).is_err() {
                        // The connection gave up waiting: a late answer would pass for the
                        // answer to the next request.
                        forget(&self.subscribers, connection.0);
                    } else if let Some(reply) = reply
                        && connection.1.try_send(reply.line).is_err()
                    {
                        end(&self.closers, connection.0);
                    }
                }
                Ask::Provider => {
                    let _ = job
                        .reply
                        .send(Answer::Provider(service.integration_provider()));
                }
            }
        }
        // What the controller owes a window later (the end of a pick) goes out to it now.
        for line in service.drain_outbox() {
            self.push(&line);
        }
        answered
    }

    /// Pushes the controller's model to every subscribed window.
    pub(crate) fn publish(&self, service: &PreferencesService) {
        self.push(&service.update_line());
    }

    /// Asks every subscribed window to come forward, on `page` when it names one.
    pub(crate) fn activate(&self, page: Option<SectionId>) {
        self.push(&PreferencesService::activate_line(page));
    }

    /// Whether a window is connected and subscribed.
    pub(crate) fn has_window(&self) -> bool {
        self.subscribers
            .lock()
            .is_ok_and(|subscribers| !subscribers.is_empty())
    }

    fn push(&self, line: &str) {
        if let Ok(mut subscribers) = self.subscribers.lock() {
            subscribers.retain(|(id, subscriber)| {
                let heard = subscriber.try_send(line.to_owned()).is_ok();
                if !heard {
                    end(&self.closers, *id);
                }
                heard
            });
        }
    }
}

impl PreferencesFeed {
    fn ask(&self, ask: Ask) -> Option<Answer> {
        let (reply_tx, reply_rx) = channel();
        self.jobs
            .try_send(Job {
                ask,
                reply: reply_tx,
            })
            .ok()?;
        self.waker.wake();
        reply_rx.recv_timeout(ANSWER_WAIT).ok()
    }

    /// Whether the main loop answered `line` on `connection`.
    fn answer_line(&self, line: String, connection: &Connection) -> bool {
        matches!(
            self.ask(Ask::Line(line, connection.clone())),
            Some(Answer::Answered(true))
        )
    }

    /// `Some(None)` when the controller offers no integration.
    fn ask_provider(&self) -> Option<Option<Arc<dyn IntegrationProvider>>> {
        match self.ask(Ask::Provider)? {
            Answer::Provider(provider) => Some(provider),
            Answer::Answered(_) => None,
        }
    }

    /// Answers an integration request on `connection` when the controller has none.
    fn answer_no_integration(&self, connection: &Connection) -> bool {
        self.answer_line(
            tessera_ui::preferences::remote::encode_client(
                &tessera_ui::preferences::remote::ClientMessage::IntegrationStatus,
            ),
            connection,
        )
    }
}

/// Serves one connection until the window disconnects or sends what is not a request.
pub(crate) fn serve_session(
    reader: impl Read,
    writer: impl Write + Send + 'static,
    close: impl Fn() + Send + 'static,
    feed: &PreferencesFeed,
) {
    let id = NEXT_SESSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if let Ok(mut closers) = feed.closers.lock() {
        closers.push((id, Box::new(close)));
    }
    let (out, lines) = sync_channel::<String>(UNREAD_LINES);
    let closers = Arc::clone(&feed.closers);
    let writing = std::thread::spawn(move || {
        let mut writer = writer;
        for line in lines {
            if writeln!(writer, "{line}")
                .and_then(|()| writer.flush())
                .is_err()
            {
                // A window that misses a line would hear nothing more and not know it.
                end(&closers, id);
                break;
            }
        }
    });
    let connection: Connection = (id, out);
    let mut reader = BufReader::new(reader);
    let mut line = String::new();
    loop {
        line.clear();
        if !matches!(read_request(&mut reader, &mut line), Ok(count) if count > 0) {
            break;
        }
        let request = line.trim().to_owned();
        if is_integration_request(&request) {
            // The change may take long: it runs here, never on the controller's main thread.
            let Some(provider) = feed.ask_provider() else {
                break;
            };
            let reply = provider
                .as_deref()
                .and_then(|p| integration_reply(p, &request));
            let answered = match reply {
                Some(reply) => connection.1.try_send(reply).is_ok(),
                None => feed.answer_no_integration(&connection),
            };
            if !answered {
                break;
            }
            continue;
        }
        if !feed.answer_line(request, &connection) {
            break;
        }
    }
    forget(&feed.subscribers, id);
    end(&feed.closers, id);
    drop(connection);
    let _ = writing.join();
    forget(&feed.closers, id);
}

/// The window's end of the connection: sends requests, keeps what the controller pushes.
pub struct SocketLink<W: Write> {
    writer: W,
    lines: Receiver<std::io::Result<String>>,
    pushed: VecDeque<String>,
}

impl<W: Write> SocketLink<W> {
    /// A link over the halves of one connection; a thread reads the lines of `reader`.
    pub fn new(reader: impl Read + Send + 'static, writer: W) -> Self {
        let (lines_tx, lines) = channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(reader);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if lines_tx.send(Ok(line.trim().to_owned())).is_err() {
                            break;
                        }
                    }
                    Err(error) => {
                        let _ = lines_tx.send(Err(error));
                        break;
                    }
                }
            }
        });
        Self {
            writer,
            lines,
            pushed: VecDeque::new(),
        }
    }
}

fn gone() -> std::io::Error {
    std::io::Error::new(
        std::io::ErrorKind::UnexpectedEof,
        "the controller went away",
    )
}

impl<W: Write> Link for SocketLink<W> {
    fn call(&mut self, line: &str, wants: Wants) -> std::io::Result<String> {
        writeln!(self.writer, "{line}")?;
        self.writer.flush()?;
        loop {
            let received = self.lines.recv_timeout(ANSWER_WAIT).map_err(|_| gone())??;
            let answers =
                decode_server(&received).map_or(true, |message| wants.answered_by(&message));
            if answers {
                // The answer carries the model after the request: one pushed before it is older.
                if matches!(wants, Wants::Model | Wants::Applied) {
                    self.pushed
                        .retain(|line| !matches!(decode_server(line), Ok(ServerMessage::Model(_))));
                }
                return Ok(received);
            }
            self.pushed.push_back(received);
        }
    }

    fn pushed(&mut self) -> std::io::Result<Vec<String>> {
        loop {
            match self.lines.try_recv() {
                Ok(line) => self.pushed.push_back(line?),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    if self.pushed.is_empty() {
                        return Err(gone());
                    }
                    break;
                }
            }
        }
        Ok(self.pushed.drain(..).collect())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::cell::RefCell;
    use std::os::unix::net::UnixStream;
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::remote::{ClientMessage, Push, RemoteSession, encode_client};
    use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

    use super::*;

    struct Controller {
        model: Rc<RefCell<PreferencesModel>>,
        service: PreferencesService,
        hub: PreferencesHub,
        feed: PreferencesFeed,
    }

    fn controller() -> Controller {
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
                Rc::new(move |change| {
                    if let PreferencesChange::SetMainPaneCount(count) = change {
                        model.borrow_mut().main_pane_count = count;
                    }
                    Ok(())
                })
            },
        );
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let (feed, hub) = preferences_channel(waker);
        Controller {
            model,
            service,
            hub,
            feed,
        }
    }

    /// A window thread connected to the controller; it runs `act` and ends.
    fn window<T: Send + 'static>(
        controller: &Controller,
        act: impl FnOnce(RemoteSession<SocketLink<UnixStream>>) -> T + Send + 'static,
    ) -> std::thread::JoinHandle<T> {
        let (near, far) = UnixStream::pair().expect("a connection");
        let feed = controller.feed.clone();
        let reading = far.try_clone().expect("a second handle");
        let closing = far.try_clone().expect("a third handle");
        std::thread::spawn(move || {
            serve_session(
                reading,
                far,
                move || {
                    let _ = closing.shutdown(std::net::Shutdown::Both);
                },
                &feed,
            )
        });
        std::thread::spawn(move || {
            let reader = near.try_clone().expect("a second handle");
            let session = RemoteSession::connect(SocketLink::new(reader, near)).expect("connects");
            act(session)
        })
    }

    /// Runs the controller's main loop until `done`.
    fn serve(controller: &Controller, window: std::thread::JoinHandle<()>) {
        while !window.is_finished() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        window.join().expect("the window thread");
    }

    #[test]
    fn a_window_reads_the_snapshot_and_changes_the_controller_through_the_socket() {
        let controller = controller();
        controller.model.borrow_mut().main_pane_count = 5;
        let window = window(&controller, |mut session| {
            assert_eq!(session.model().main_pane_count, 5);
            assert_eq!(
                session
                    .apply(PreferencesChange::SetMainPaneCount(3))
                    .unwrap(),
                Ok(())
            );
            assert_eq!(session.model().main_pane_count, 3);
        });
        serve(&controller, window);
        assert_eq!(controller.model.borrow().main_pane_count, 3);
    }

    #[test]
    fn a_subscribed_window_hears_the_controller_and_an_activation() {
        let controller = controller();
        let window = window(&controller, |mut session| {
            session.subscribe().expect("subscribes");
            let mut heard = Vec::new();
            for _ in 0..500 {
                heard.extend(session.poll().expect("the link holds"));
                if heard.len() >= 2 {
                    break;
                }
                std::thread::sleep(Duration::from_millis(5));
            }
            assert_eq!(
                heard,
                vec![Push::Model, Push::Activate(Some(SectionId::Shortcuts))]
            );
            assert_eq!(session.model().main_pane_count, 7);
        });
        while !controller.hub.has_window() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        controller.model.borrow_mut().main_pane_count = 7;
        controller.hub.publish(&controller.service);
        controller.hub.activate(Some(SectionId::Shortcuts));
        serve(&controller, window);
    }

    /// The window applies what waits after it read the answer: the answer is the newer model.
    #[test]
    fn a_model_from_before_an_answer_is_dropped_and_an_activation_stays() {
        let controller = controller();
        let window = window(&controller, |mut session| {
            session.subscribe().expect("subscribes");
            let answer = session.apply(PreferencesChange::SetMainPaneCount(3));
            assert_eq!(answer.expect("the link holds"), Ok(()));
            assert_eq!(
                session.poll().expect("the link holds"),
                vec![Push::Activate(None)]
            );
            assert_eq!(session.model().main_pane_count, 3);
        });
        while !controller.hub.has_window() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        controller.hub.publish(&controller.service);
        controller.hub.activate(None);
        serve(&controller, window);
    }

    #[test]
    fn an_answer_reaches_the_window_before_a_model_pushed_after_it() {
        let controller = controller();
        let (mut near, far) = UnixStream::pair().expect("a connection");
        let feed = controller.feed.clone();
        let reading = far.try_clone().expect("a second handle");
        let server = std::thread::spawn(move || serve_session(reading, far, || {}, &feed));
        near.set_read_timeout(Some(Duration::from_secs(5)))
            .expect("a bounded read");
        let mut lines = BufReader::new(near.try_clone().expect("a second handle")).lines();
        let mut read = || decode_server(&lines.next().expect("a line").expect("reads")).unwrap();
        writeln!(near, "{}", encode_client(&ClientMessage::Subscribe)).expect("writes");
        while !controller.hub.has_window() {
            controller.hub.run(&controller.service);
        }
        assert!(matches!(read(), ServerMessage::Model(_)));
        for count in 0..200 {
            let change = ClientMessage::Apply(PreferencesChange::SetMainPaneCount(count));
            writeln!(near, "{}", encode_client(&change)).expect("writes");
            while !controller.hub.run(&controller.service) {}
            controller.hub.publish(&controller.service);
            assert!(
                matches!(read(), ServerMessage::Applied { .. }),
                "the push of round {count} came before the answer"
            );
            assert!(matches!(read(), ServerMessage::Model(_)));
        }
        near.shutdown(std::net::Shutdown::Both).expect("closes");
        server.join().expect("the server ends");
    }

    #[test]
    fn a_connection_that_gave_up_gets_no_late_answer_and_leaves_no_window() {
        let controller = controller();
        let (out, lines) = sync_channel(UNREAD_LINES);
        let (reply, gave_up) = channel();
        drop(gave_up);
        let ask = Ask::Line(encode_client(&ClientMessage::Subscribe), (1, out));
        assert!(controller.feed.jobs.try_send(Job { ask, reply }).is_ok());
        controller.hub.run(&controller.service);
        assert!(!controller.hub.has_window());
        assert_eq!(lines.try_iter().count(), 0);
    }

    /// A window that hangs costs a bounded number of lines, and then it is no window.
    #[test]
    fn a_window_that_never_reads_is_dropped() {
        let controller = controller();
        let (mut near, far) = UnixStream::pair().expect("a connection");
        let feed = controller.feed.clone();
        let reading = far.try_clone().expect("a second handle");
        let closing = far.try_clone().expect("a third handle");
        let close = move || {
            let _ = closing.shutdown(std::net::Shutdown::Both);
        };
        let server = std::thread::spawn(move || serve_session(reading, far, close, &feed));
        writeln!(near, "{}", encode_client(&ClientMessage::Subscribe)).expect("writes");
        while !controller.hub.has_window() {
            controller.hub.run(&controller.service);
        }

        let pushed = (0..10_000)
            .take_while(|_| {
                controller.hub.publish(&controller.service);
                controller.hub.has_window()
            })
            .count();

        assert!(pushed < 10_000, "the controller keeps every line in memory");
        server.join().expect("the session ends with it");
    }

    #[test]
    fn a_line_that_is_not_a_request_closes_the_connection() {
        let controller = controller();
        let (near, far) = UnixStream::pair().expect("a connection");
        let feed = controller.feed.clone();
        let reading = far.try_clone().expect("a second handle");
        let server = std::thread::spawn(move || serve_session(reading, far, || {}, &feed));
        let mut near = near;
        writeln!(near, "nope").expect("writes");
        while !server.is_finished() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        server.join().expect("the server ends");
    }

    /// The window learns that its session ended, and the controller keeps no socket of it.
    #[test]
    fn a_session_that_ended_closes_its_socket() {
        let controller = controller();
        let (mut near, far) = UnixStream::pair().expect("a connection");
        near.set_read_timeout(Some(Duration::from_millis(500)))
            .expect("a bounded read");
        let feed = controller.feed.clone();
        let reading = far.try_clone().expect("a second handle");
        let closing = far.try_clone().expect("a third handle");
        let close = move || {
            let _ = closing.shutdown(std::net::Shutdown::Both);
        };
        let server = std::thread::spawn(move || serve_session(reading, far, close, &feed));
        writeln!(near, "nope").expect("writes");
        while !server.is_finished() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        server.join().expect("the server ends");
        assert_eq!(near.read(&mut [0]).ok(), Some(0));
    }

    /// A window that exited is no window: the next open must start one, not wake a dead one.
    #[test]
    fn a_window_that_disconnected_is_no_longer_connected() {
        let controller = controller();
        let (mut near, far) = UnixStream::pair().expect("a connection");
        let feed = controller.feed.clone();
        let reading = far.try_clone().expect("a second handle");
        let server = std::thread::spawn(move || serve_session(reading, far, || {}, &feed));
        let subscribe = tessera_ui::preferences::remote::encode_client(
            &tessera_ui::preferences::remote::ClientMessage::Subscribe,
        );
        writeln!(near, "{subscribe}").expect("writes");
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        while !controller.hub.has_window() {
            assert!(std::time::Instant::now() < deadline, "never subscribed");
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        drop(near);
        while !server.is_finished() {
            assert!(
                std::time::Instant::now() < deadline,
                "the session never ended"
            );
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        server.join().expect("the server ends");
        assert!(!controller.hub.has_window());
    }
}
