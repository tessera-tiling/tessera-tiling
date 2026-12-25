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
use std::time::{Duration, Instant};

use tessera_ui::integration::IntegrationProvider;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::remote::{
    Link, PreferencesService, ServerMessage, decode_answer, decode_server, integration_reply,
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
/// How long a page waits for the window process that is starting to subscribe.
const AWAITED_FOR: Duration = Duration::from_secs(30);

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

#[derive(Clone, Copy)]
enum ActivationTarget {
    Page(SectionId),
    IntegrationInstall,
}

impl ActivationTarget {
    fn line(self) -> String {
        match self {
            Self::Page(page) => PreferencesService::activate_line(Some(page)),
            Self::IntegrationInstall => PreferencesService::activate_integration_install_line(),
        }
    }
}

/// The windows that hear the controller.
#[derive(Default)]
struct Windows {
    /// Each under the id of its session so that it leaves the list when its connection ends (a
    /// window that exited is then no window, not a dead one to wake).
    subscribed: Vec<Connection>,
    /// The last page asked while no window was subscribed, and when: the window process may be
    /// starting, and hears it as it subscribes.
    awaited: Option<(Instant, ActivationTarget)>,
}
type Subscribers = Arc<Mutex<Windows>>;
/// The lines of one connection, under the id of its session.
type Connection = (u64, SyncSender<String>);
static NEXT_SESSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// Takes the session `id` off `sessions`.
fn forget<T>(sessions: &mut Vec<(u64, T)>, id: u64) {
    sessions.retain(|(session, _)| *session != id);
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
        // Jobs that arrive meanwhile wake the loop again: it has its other work between them.
        for job in self.jobs.try_iter().take(QUEUE_CAPACITY) {
            match job.ask {
                Ask::Line(line, connection) => {
                    let reply = service.handle(&line);
                    answered |= reply.as_ref().is_some_and(|reply| !reply.subscribes);
                    let subscribes = reply.as_ref().is_some_and(|reply| reply.subscribes);
                    if subscribes && let Ok(mut windows) = self.subscribers.lock() {
                        windows.subscribed.push(connection.clone());
                    }
                    if job.reply.send(Answer::Answered(reply.is_some())).is_err() {
                        // The connection gave up waiting: a late answer would pass for the
                        // answer to the next request.
                        if let Ok(mut windows) = self.subscribers.lock() {
                            forget(&mut windows.subscribed, connection.0);
                        }
                    } else if let Some(reply) = reply {
                        let page = if subscribes {
                            self.awaited_line()
                        } else {
                            None
                        };
                        if std::iter::once(reply.line)
                            .chain(page)
                            .any(|line| connection.1.try_send(line).is_err())
                        {
                            end(&self.closers, connection.0);
                        }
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

    /// Asks every subscribed window to come forward, on `page` when it names one; `false` when
    /// none is subscribed. The page then waits for the window that is starting.
    pub(crate) fn activate(&self, page: Option<SectionId>) -> bool {
        let Ok(mut windows) = self.subscribers.lock() else {
            return false;
        };
        windows.push(&PreferencesService::activate_line(page), &self.closers);
        let heard = !windows.subscribed.is_empty();
        if !heard && let Some(page) = page {
            windows.awaited = Some((Instant::now(), ActivationTarget::Page(page)));
        }
        heard
    }

    /// Asks one subscribed window for the integration consent: the newest one that still takes
    /// lines, so one click opens one question. `false` when none does.
    pub(crate) fn activate_integration_install(&self, await_window: bool) -> bool {
        let Ok(mut windows) = self.subscribers.lock() else {
            return false;
        };
        let heard = windows.send_one(&ActivationTarget::IntegrationInstall.line(), &self.closers);
        if !heard && await_window {
            windows.awaited = Some((Instant::now(), ActivationTarget::IntegrationInstall));
        }
        heard
    }

    /// The line that takes the window that just subscribed to the page that waited for it, if one
    /// did.
    fn awaited_line(&self) -> Option<String> {
        let (asked, target) = self.subscribers.lock().ok()?.awaited.take()?;
        (asked.elapsed() < AWAITED_FOR).then(|| target.line())
    }

    fn push(&self, line: &str) {
        if let Ok(mut windows) = self.subscribers.lock() {
            windows.push(line, &self.closers);
        }
    }
}

impl Windows {
    /// Sends `line` to every window; one that left too many unread loses its session.
    fn push(&mut self, line: &str, closers: &Closers) {
        self.subscribed.retain(|(id, subscriber)| {
            let heard = subscriber.try_send(line.to_owned()).is_ok();
            if !heard {
                end(closers, *id);
            }
            heard
        });
    }

    /// Sends `line` to the newest subscribed window that still takes it: one consent, one
    /// window. A window whose lines no longer go out has left and is ended; `false` when none
    /// is left.
    fn send_one(&mut self, line: &str, closers: &Closers) -> bool {
        while let Some((id, subscriber)) = self.subscribed.pop() {
            if subscriber.try_send(line.to_owned()).is_ok() {
                self.subscribed.push((id, subscriber));
                return true;
            }
            end(closers, id);
        }
        false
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
    let writing = std::thread::Builder::new().spawn(move || {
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
    let Ok(writing) = writing else {
        end(&feed.closers, id);
        if let Ok(mut closers) = feed.closers.lock() {
            forget(&mut closers, id);
        }
        return;
    };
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
            let reply = integration_reply(provider.as_deref(), &request);
            if !reply.is_some_and(|reply| connection.1.try_send(reply).is_ok()) {
                break;
            }
            continue;
        }
        if !feed.answer_line(request, &connection) {
            break;
        }
    }
    if let Ok(mut windows) = feed.subscribers.lock() {
        forget(&mut windows.subscribed, id);
    }
    end(&feed.closers, id);
    drop(connection);
    let _ = writing.join();
    if let Ok(mut closers) = feed.closers.lock() {
        forget(&mut closers, id);
    }
}

/// The window's end of the connection: sends requests, keeps what the controller pushes.
pub struct SocketLink<W: Write> {
    writer: W,
    lines: Receiver<std::io::Result<String>>,
    pushed: VecDeque<String>,
    /// How long a request waits for its answer.
    wait: Duration,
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
            wait: ANSWER_WAIT,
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
    fn call(&mut self, id: u64, line: &str) -> std::io::Result<String> {
        writeln!(self.writer, "{line}")?;
        self.writer.flush()?;
        loop {
            let received = self.lines.recv_timeout(self.wait).map_err(|_| gone())??;
            match decode_answer(&received) {
                Ok((Some(answered), message)) if answered == id => {
                    // The answer carries the model after the request: one pushed before it is
                    // older.
                    if matches!(
                        message,
                        ServerMessage::Model(_) | ServerMessage::Applied { .. }
                    ) {
                        self.pushed.retain(|line| {
                            !matches!(decode_server(line), Ok(ServerMessage::Model(_)))
                        });
                    }
                    return Ok(received);
                }
                // The answer to a request that this window gave up on.
                Ok((Some(_), _)) => {}
                Ok((None, _)) => self.pushed.push_back(received),
                // The caller reads it too, and reports a controller of another version at once.
                Err(_) => return Ok(received),
            }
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
        // A line with a number is the answer to a request that this window gave up on.
        Ok(self
            .pushed
            .drain(..)
            .filter(|line| !matches!(decode_answer(line), Ok((Some(_), _))))
            .collect())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::cell::RefCell;
    use std::os::unix::net::UnixStream;
    use std::rc::Rc;

    use tessera_i18n::Localizer;
    use tessera_ui::integration::{
        Confirmed, IntegrationAction, IntegrationError, IntegrationFlow, IntegrationOutcome,
        IntegrationState, IntegrationStatus,
    };
    use tessera_ui::preferences::remote::{
        ClientMessage, Push, RemoteIntegration, RemoteSession, encode_client,
    };
    use tessera_ui::preferences::{PreferencesChange, PreferencesModel};

    use super::*;

    impl PreferencesHub {
        /// Makes the page that waits for a window `age` older.
        fn age_awaited(&self, age: Duration) {
            if let Some((asked, _)) = &mut self.subscribers.lock().expect("no panic").awaited {
                *asked = asked.checked_sub(age).expect("the clock runs long enough");
            }
        }

        /// Whether a window is connected and subscribed.
        fn has_window(&self) -> bool {
            self.subscribers
                .lock()
                .is_ok_and(|windows| !windows.subscribed.is_empty())
        }
    }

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
        assert!(controller.hub.activate(Some(SectionId::Shortcuts)));
        serve(&controller, window);
    }

    #[test]
    fn tray_integration_target_reaches_a_starting_preferences_window() {
        let controller = controller();
        assert!(!controller.hub.activate_integration_install(true));
        let window = window(&controller, |mut session| {
            session.subscribe().expect("subscribes");
            session.subscribe().expect("receives the pending target");
            assert_eq!(
                session.poll().unwrap(),
                vec![Push::ActivateIntegrationInstall]
            );
        });
        serve(&controller, window);
    }

    #[test]
    fn tray_integration_target_reaches_a_connected_preferences_window() {
        let controller = controller();
        let (ready, wait) = channel();
        let window = window(&controller, move |mut session| {
            session.subscribe().expect("subscribes");
            wait.recv().expect("activation sent");
            session.subscribe().expect("receives the target");
            assert_eq!(
                session.poll().unwrap(),
                vec![Push::ActivateIntegrationInstall]
            );
        });
        while !controller.hub.has_window() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(controller.hub.activate_integration_install(true));
        ready.send(()).unwrap();
        serve(&controller, window);
    }

    #[test]
    fn tray_integration_target_is_not_queued_for_a_local_window() {
        let controller = controller();
        assert!(!controller.hub.activate_integration_install(false));
        assert!(controller.hub.awaited_line().is_none());
    }

    #[test]
    fn tray_integration_target_reaches_only_the_newest_of_two_windows() {
        let controller = controller();
        let (first_ready, first_asked) = channel();
        let (second_ready, second_asked) = channel();
        let (go_first, wait_first) = channel::<()>();
        let (go_second, wait_second) = channel::<()>();
        let (first_told, first_heard) = channel();
        let (second_told, second_heard) = channel();
        let first = window(&controller, move |mut session| {
            session.subscribe().expect("subscribes");
            first_ready.send(()).expect("the test listens");
            wait_first.recv().expect("the request was sent");
            session.subscribe().expect("reads what was pushed");
            first_told
                .send(session.poll().expect("the link holds"))
                .expect("the test listens");
        });
        loop {
            controller.hub.run(&controller.service);
            match first_asked.recv_timeout(Duration::from_millis(2)) {
                Ok(()) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(error) => panic!("the first window ended: {error}"),
            }
        }
        let second = window(&controller, move |mut session| {
            session.subscribe().expect("subscribes");
            second_ready.send(()).expect("the test listens");
            wait_second.recv().expect("the request was sent");
            session.subscribe().expect("reads what was pushed");
            second_told
                .send(session.poll().expect("the link holds"))
                .expect("the test listens");
        });
        loop {
            controller.hub.run(&controller.service);
            match second_asked.recv_timeout(Duration::from_millis(2)) {
                Ok(()) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
                Err(error) => panic!("the second window ended: {error}"),
            }
        }
        assert!(controller.hub.activate_integration_install(true));
        go_first.send(()).expect("the first window waits");
        go_second.send(()).expect("the second window waits");
        while !first.is_finished() || !second.is_finished() {
            controller.hub.run(&controller.service);
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            first_heard
                .recv()
                .expect("the first window answered")
                .is_empty(),
            "the older window received a second question"
        );
        assert_eq!(
            second_heard.recv().expect("the second window answered"),
            [Push::ActivateIntegrationInstall]
        );
        first.join().expect("the first window thread");
        second.join().expect("the second window thread");
    }

    /// The pages a window hears about once it subscribes, after the controller was asked for
    /// each of `asked` while no window was there.
    fn heard_after(asked: &[SectionId], age: Duration) -> Vec<Push> {
        let controller = controller();
        for page in asked {
            assert!(!controller.hub.activate(Some(*page)), "no window is there");
        }
        controller.hub.age_awaited(age);
        let (told, heard) = channel();
        let window = window(&controller, move |mut session| {
            session.subscribe().expect("subscribes");
            // The answer to a request comes after everything that was pushed before it.
            session.subscribe().expect("subscribes again");
            for push in session.poll().expect("the link holds") {
                told.send(push).expect("the test listens");
            }
        });
        serve(&controller, window);
        heard.iter().collect()
    }

    /// The window process starts on the first page; the pages asked before it subscribes are not
    /// lost: it goes to the last one.
    #[test]
    fn a_window_that_subscribes_late_goes_to_the_last_page_asked() {
        assert_eq!(
            heard_after(&[SectionId::Shortcuts, SectionId::Layouts], Duration::ZERO),
            [Push::Activate(Some(SectionId::Layouts))]
        );
    }

    /// A page asked long ago was for another window: a window that starts now keeps its own page.
    #[test]
    fn a_window_that_starts_much_later_keeps_its_own_page() {
        assert_eq!(heard_after(&[SectionId::Shortcuts], AWAITED_FOR), []);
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

    /// An integration that answers each request only when the test lets it.
    struct Held(Mutex<Receiver<IntegrationState>>);

    impl Held {
        fn next(&self) -> IntegrationState {
            let states = self.0.lock().expect("one request at a time");
            states.recv().expect("the test answers")
        }
    }

    impl IntegrationProvider for Held {
        fn status(&self) -> IntegrationStatus {
            IntegrationStatus {
                state: self.next(),
                ..IntegrationStatus::unreachable()
            }
        }

        fn apply(&self, confirmed: Confirmed) -> Result<IntegrationOutcome, IntegrationError> {
            self.next();
            Ok(match confirmed.action() {
                IntegrationAction::Install => IntegrationOutcome::NextLogin,
                IntegrationAction::Remove => IntegrationOutcome::Removed {
                    cleanup_failures: Vec::new(),
                },
            })
        }
    }

    /// The window's integration over a real session, and what lets the held one answer.
    fn held_integration() -> (
        RemoteIntegration<SocketLink<UnixStream>>,
        Sender<IntegrationState>,
    ) {
        let (answer, states) = channel();
        let provider: Arc<dyn IntegrationProvider> = Arc::new(Held(Mutex::new(states)));
        let (waker, _wakes) = crate::platform::wake_channel().expect("a wake channel");
        let (feed, hub) = preferences_channel(waker);
        std::thread::spawn(move || {
            for job in hub.jobs.iter() {
                let _ = job
                    .reply
                    .send(Answer::Provider(Some(Arc::clone(&provider))));
            }
        });
        let (near, far) = UnixStream::pair().expect("a connection");
        let reading = far.try_clone().expect("a second handle");
        std::thread::spawn(move || serve_session(reading, far, || {}, &feed));
        let mut link = SocketLink::new(near.try_clone().expect("a second handle"), near);
        link.wait = Duration::from_secs(1);
        (RemoteIntegration::new(link), answer)
    }

    /// A change that outlives the wait of the window does not answer the change after it.
    #[test]
    fn a_late_integration_answer_does_not_pass_for_the_next_one() {
        let (window, answer) = held_integration();
        let confirmed = |action, state| {
            let mut flow = IntegrationFlow::default();
            flow.request(action, &state).expect("offered");
            flow.confirm().expect("asked")
        };
        let install = window.apply(confirmed(
            IntegrationAction::Install,
            IntegrationState::Absent,
        ));
        assert!(install.is_err(), "the window gave up: {install:?}");
        for _ in 0..2 {
            answer.send(IntegrationState::Connected).expect("held");
        }

        let removed = window.apply(confirmed(
            IntegrationAction::Remove,
            IntegrationState::Connected,
        ));

        assert!(
            matches!(removed, Ok(IntegrationOutcome::Removed { .. })),
            "the removal got another answer: {removed:?}"
        );
    }

    #[test]
    fn a_late_integration_status_does_not_pass_for_the_next_one() {
        let (window, answer) = held_integration();
        let _gave_up = window.status();
        for state in [IntegrationState::Absent, IntegrationState::Connected] {
            answer.send(state).expect("held");
        }

        assert_eq!(window.status().state, IntegrationState::Connected);
    }

    /// A late answer that arrives between two requests is not a push of the controller.
    #[test]
    fn a_late_answer_is_not_a_push() {
        let (near, mut far) = UnixStream::pair().expect("a connection");
        let mut link = SocketLink::new(near.try_clone().expect("a second handle"), near);
        link.wait = Duration::ZERO;
        let request = encode_client(&ClientMessage::PickCancel).replacen('{', "{\"id\":1,", 1);
        assert!(link.call(1, &request).is_err(), "nobody answers in time");
        let service = controller().service;
        let mut asked = String::new();
        BufReader::new(far.try_clone().expect("a second handle"))
            .read_line(&mut asked)
            .expect("the request");
        writeln!(
            far,
            "{}",
            service.handle(asked.trim()).expect("a reply").line
        )
        .expect("writes");
        writeln!(far, "{}", PreferencesService::activate_line(None)).expect("writes");
        drop(far);

        let mut pushed = Vec::new();
        while let Ok(lines) = link.pushed() {
            pushed.extend(lines);
        }

        assert_eq!(pushed, vec![PreferencesService::activate_line(None)]);
    }

    /// Requests that keep coming while others are answered wait for the next turn of the main
    /// loop, which has the windows of the user to look after.
    #[test]
    fn requests_that_keep_coming_leave_the_main_loop_its_turn() {
        let mut controller = controller();
        let answered = Rc::new(std::cell::Cell::new(0));
        let (feed, count) = (controller.feed.clone(), Rc::clone(&answered));
        let ask = move || {
            let line = encode_client(&ClientMessage::Apply(PreferencesChange::Quit));
            let (ask, reply) = (Ask::Line(line, (1, sync_channel(1).0)), channel().0);
            let _ = feed.jobs.try_send(Job { ask, reply });
        };
        ask();
        let model = Rc::clone(&controller.model);
        controller.service = PreferencesService::new(
            Rc::new(move || model.borrow().clone()),
            Rc::new(move |_| {
                count.set(count.get() + 1);
                // Another client asks again before this answer is out.
                if count.get() < 10 * QUEUE_CAPACITY {
                    ask();
                }
                Ok(())
            }),
        );

        controller.hub.run(&controller.service);

        assert!(answered.get() <= QUEUE_CAPACITY, "{}", answered.get());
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
