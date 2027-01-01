// SPDX-License-Identifier: GPL-3.0-or-later
//! The loop with the subscriptions and the runtime of iced, and windows whose redraws the system
//! may hold back.

use std::collections::HashSet;

use iced::futures::StreamExt;
use iced::futures::channel::mpsc;
use iced::widget::image::Handle;
use iced_runtime::futures::{Runtime, subscription};

use super::turns::{answer, picture};
use super::*;

/// Longer than a frame of the pictures lasts: a loop with nothing to do for so long sleeps.
const QUIET: Duration = Duration::from_millis(300);
const LIMIT: Duration = Duration::from_secs(5);

struct Daemon {
    state: State,
    shared: Arc<Shared>,
    runtime: Runtime<iced::executor::Default, mpsc::UnboundedSender<Message>, Message>,
    messages: mpsc::UnboundedReceiver<Message>,
    /// The windows that get no redraw.
    hidden: HashSet<window::Id>,
    /// The picture each pane shows, and how many it has shown.
    shown: HashMap<u64, (Handle, usize)>,
}

impl Daemon {
    /// Opens a window for each of `plays`, with the keys 0, 1 and so on, and waits until every
    /// picture shows; one that plays has moved on by then.
    fn open(plays: &[bool]) -> (Self, Vec<window::Id>) {
        let (sender, messages) = mpsc::unbounded();
        let mut daemon = Self {
            state: State::default(),
            shared: Shared::new(),
            runtime: Runtime::new(iced::executor::Default::new().expect("an executor"), sender),
            messages,
            hidden: HashSet::new(),
            shown: HashMap::new(),
        };
        let windows = (0..).zip(plays).map(|(key, plays)| {
            let window = pane_window();
            let items = vec![picture(*plays)];
            let panes = &mut daemon.state.panes;
            panes.show(key, None, size(400., 300.), false, items);
            panes.opened(key, window);
            panes.scenes.get_mut(&key).expect("the pane").scale = Some(1.0);
            window
        });
        let windows = windows.collect();
        daemon.shared.waker.wake();
        daemon.track_and_redraw();
        daemon.run_until(|daemon| {
            (0..)
                .zip(plays)
                .all(|(key, plays)| daemon.frames(key) > usize::from(*plays))
        });
        (daemon, windows)
    }

    fn frames(&self, key: u64) -> usize {
        self.shown.get(&key).map_or(0, |(_, frames)| *frames)
    }

    /// Takes the next message as iced does; `false` when none comes for as long as [`QUIET`].
    fn turn(&mut self) -> bool {
        let next = self.messages.next();
        let next = self
            .runtime
            .block_on(async { tokio::time::timeout(QUIET, next).await });
        let Ok(Some(message)) = next else {
            return false;
        };
        let (state, shared) = (&mut self.state, &self.shared);
        self.runtime.enter(|| {
            let task = update(state, message, shared);
            answer(state, shared, task, None);
        });
        for (key, scene) in &self.state.panes.scenes {
            let image = scene
                .pictures()
                .next()
                .and_then(|picture| picture.image(false, 160, 100));
            let Some(image) = image else { continue };
            let (last, frames) = self.shown.entry(*key).or_insert((image.clone(), 1));
            if *last != image {
                (*last, *frames) = (image, *frames + 1);
            }
        }
        self.track_and_redraw();
        true
    }

    fn track_and_redraw(&mut self) {
        let subscription = subscription(&self.state, &self.shared);
        self.runtime.track(subscription::into_recipes(subscription));
        let windows: Vec<_> = self.state.panes.windows.keys().copied().collect();
        for window in windows {
            self.redraw(window);
        }
    }

    fn redraw(&mut self, window: window::Id) {
        if !self.hidden.contains(&window) {
            self.runtime.broadcast(subscription::Event::Interaction {
                window,
                event: iced::Event::Window(window::Event::RedrawRequested(Instant::now())),
                status: iced::event::Status::Ignored,
            });
        }
    }

    fn run_until(&mut self, done: impl Fn(&Self) -> bool) {
        let limit = Instant::now() + LIMIT;
        while !done(self) {
            self.turn();
            assert!(Instant::now() < limit, "the loop sleeps over waiting work");
        }
    }

    /// Runs what was asked for already, until the loop sleeps.
    fn sleeps(&mut self) -> bool {
        let limit = Instant::now() + LIMIT;
        while self.turn() {
            if Instant::now() > limit {
                return false;
            }
        }
        true
    }

    fn hide(&mut self, window: window::Id) {
        self.hidden.insert(window);
    }

    /// The system lets the window draw again.
    fn show_again(&mut self, window: window::Id) {
        self.hidden.remove(&window);
        self.redraw(window);
    }
}

#[test]
fn a_hidden_window_prepares_no_frame_until_its_first_redraw() {
    let (mut daemon, windows) = Daemon::open(&[true]);
    daemon.hide(windows[0]);
    let before = daemon.frames(0);
    // Turns that other work starts do not ask for a frame either.
    let end = Instant::now() + 2 * QUIET;
    while Instant::now() < end {
        daemon.shared.waker.wake();
        daemon.turn();
    }
    let hidden = daemon.frames(0);
    assert!(hidden <= before + 1, "{} new frames", hidden - before);
    assert!(daemon.sleeps());
    assert_eq!(daemon.frames(0), hidden);

    daemon.show_again(windows[0]);
    daemon.run_until(|daemon| daemon.frames(0) > hidden + 2);
}

#[test]
fn a_visible_window_plays_on_and_does_not_wake_a_hidden_one() {
    let (mut daemon, windows) = Daemon::open(&[true, true]);
    daemon.hide(windows[0]);
    let (hidden, visible) = (daemon.frames(0), daemon.frames(1));
    daemon.run_until(|daemon| daemon.frames(1) > visible + 5);
    assert!(daemon.frames(0) <= hidden + 1);
}

/// The redraws of a window that waits for nothing start no turn, so they do not go round.
#[test]
fn the_loop_sleeps_beside_a_window_that_waits_for_its_redraw() {
    let (mut daemon, windows) = Daemon::open(&[true, false]);
    daemon.hide(windows[0]);
    daemon.run_until(|daemon| daemon.state.panes.redraws().units() == 1);
    assert!(daemon.sleeps());
    assert_eq!(daemon.state.panes.redraws().units(), 1);
}

#[test]
fn a_window_closed_while_it_waits_leaves_nothing_armed() {
    let (mut daemon, windows) = Daemon::open(&[true]);
    daemon.hide(windows[0]);
    assert!(daemon.sleeps(), "the picture waits");
    daemon.runtime.send(Message::Closed(windows[0]));
    daemon.run_until(|daemon| daemon.state.panes.scenes.is_empty());
    assert!(daemon.sleeps());
    assert_eq!(daemon.state.panes.redraws().units(), 0);
    assert!(events::due(&daemon.state, &daemon.shared).is_none());
}
