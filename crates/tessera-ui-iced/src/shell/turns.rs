// SPDX-License-Identifier: GPL-3.0-or-later
//! What starts a turn of the daemon loop: a post from any thread, and the one timer the core
//! armed. Without either the loop sleeps.

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::task::Poll;
use std::time::Instant;

use iced::Subscription;
use iced::futures::task::AtomicWaker;
use iced::futures::{Stream, stream};
use tessera_ui::application::ArmedTimer;

#[derive(Debug, Default)]
struct Post {
    waits: AtomicBool,
    listener: AtomicWaker,
}

/// Starts a turn of the loop from any thread. Posts that come before the turn share it.
#[derive(Clone, Debug, Default)]
pub(crate) struct LoopWaker(Arc<Post>);

/// The subscription of a loop is told by the loop it wakes.
impl Hash for LoopWaker {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

impl LoopWaker {
    /// Called after the work is where the turn finds it.
    pub(crate) fn wake(&self) {
        self.0.waits.store(true, Ordering::Release);
        self.0.listener.wake();
    }

    /// Whether a post waits for its turn, which this call starts.
    pub(crate) fn take(&self) -> bool {
        self.0.waits.swap(false, Ordering::AcqRel)
    }

    /// One item for each turn the posts ask for; a post made before the loop listens counts.
    pub(super) fn posts(self) -> impl Stream<Item = ()> + Send + 'static {
        stream::poll_fn(move |context| {
            // Registered first: a post between the two lines wakes the task again.
            self.0.listener.register(context.waker());
            if self.take() {
                Poll::Ready(Some(()))
            } else {
                Poll::Pending
            }
        })
    }
}

/// One item at `at`, and the end.
pub(super) fn once_at(at: Instant) -> impl Stream<Item = ()> + Send + 'static {
    stream::once(async move { tokio::time::sleep_until(at.into()).await })
}

/// The turns of a loop: each post through `waker`, and `armed`.
pub(crate) fn turns(waker: &LoopWaker, armed: Option<ArmedTimer>) -> Subscription<()> {
    let posts = Subscription::run_with(waker.clone(), |waker| waker.clone().posts());
    let timer = armed.map(|armed| Subscription::run_with(armed, |armed| once_at(armed.at)));
    Subscription::batch([posts].into_iter().chain(timer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use iced::futures::{FutureExt, StreamExt};
    use std::sync::mpsc::{Sender, channel};
    use std::task::{Context, Wake, Waker};
    use std::time::Duration;

    /// A sleeping task that says when it is woken.
    struct Sleeper(Sender<()>);

    impl Wake for Sleeper {
        fn wake(self: Arc<Self>) {
            let _ = self.0.send(());
        }
    }

    #[test]
    fn posts_share_one_turn_and_none_is_lost() {
        let waker = LoopWaker::default();
        waker.wake();
        waker.wake();
        let mut posts = Box::pin(waker.clone().posts());
        assert_eq!(posts.next().now_or_never(), Some(Some(())));

        let (woken, wakes) = channel();
        let task = Waker::from(Arc::new(Sleeper(woken)));
        let mut context = Context::from_waker(&task);
        assert!(
            posts.as_mut().poll_next(&mut context).is_pending(),
            "the loop sleeps"
        );
        assert!(wakes.try_recv().is_err(), "nothing was posted yet");
        std::thread::spawn(move || waker.wake()).join().unwrap();
        assert!(
            wakes.try_recv().is_ok(),
            "a post reaches a loop that already sleeps"
        );
        assert_eq!(
            posts.as_mut().poll_next(&mut context),
            Poll::Ready(Some(()))
        );
    }

    #[test]
    fn the_timer_starts_one_turn_not_before_its_time() {
        let executor = iced::executor::Default::new().expect("an executor");
        let at = Instant::now() + Duration::from_millis(20);
        let turns = executor.block_on(once_at(at).map(|()| Instant::now()).collect::<Vec<_>>());
        assert_eq!(turns.len(), 1);
        assert!(turns[0] >= at);
    }
}
