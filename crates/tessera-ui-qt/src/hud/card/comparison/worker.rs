// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::{
    Arc, Condvar, Mutex,
    atomic::{AtomicU64, Ordering},
    mpsc,
};

pub(super) struct Result {
    pub key: String,
    pub value: serde_json::Value,
    pub complete: bool,
    pub committed: bool,
}

impl Drop for Result {
    fn drop(&mut self) {
        if !self.committed {
            shim::clear_swap_frames(&self.key);
        }
    }
}

struct Job {
    comparison: CardComparison,
    drawn: DrawnValues,
    room: u32,
    scale: u32,
    reduced: bool,
    direction: TextDirection,
    accent: Option<[u8; 3]>,
    generation: u64,
    result: mpsc::SyncSender<Option<Result>>,
}

#[derive(Default)]
struct State {
    pending: Option<Job>,
    stopped: bool,
}

struct Queue {
    state: Mutex<State>,
    ready: Condvar,
    generation: AtomicU64,
}

pub(super) struct Worker {
    queue: Arc<Queue>,
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Worker {
    fn start() -> Option<Self> {
        let queue = Arc::new(Queue {
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
            generation: AtomicU64::new(0),
        });
        let thread_queue = Arc::clone(&queue);
        let thread = std::thread::Builder::new()
            .name("tessera-qt-picture".into())
            .spawn(move || {
                loop {
                    let job = {
                        let mut state = thread_queue.state.lock().expect("picture queue");
                        while state.pending.is_none() && !state.stopped {
                            state = thread_queue.ready.wait(state).expect("picture queue");
                        }
                        if state.stopped {
                            return;
                        }
                        state.pending.take().expect("pending picture")
                    };
                    let current =
                        || thread_queue.generation.load(Ordering::Acquire) == job.generation;
                    if !current() {
                        continue;
                    }
                    tessera_ui::plugin::notify_accent(job.accent);
                    for still in [true, false] {
                        if !current() || (!still && job.reduced) {
                            break;
                        }
                        let prepared = super::prepare_comparison(
                            &job.comparison,
                            &job.drawn,
                            job.room,
                            job.scale,
                            still,
                            job.direction,
                        );
                        let failed = prepared.is_none();
                        let mut result = prepared.map(|(key, value)| Result {
                            key,
                            value,
                            complete: !still || job.reduced,
                            committed: false,
                        });
                        loop {
                            if !current() {
                                drop(result);
                                break;
                            }
                            match job.result.try_send(result) {
                                Ok(()) => break,
                                Err(mpsc::TrySendError::Disconnected(value)) => {
                                    drop(value);
                                    break;
                                }
                                Err(mpsc::TrySendError::Full(value)) => {
                                    result = value;
                                    std::thread::park_timeout(Duration::from_millis(2));
                                }
                            }
                        }
                        if failed || !current() {
                            break;
                        }
                    }
                }
            })
            .ok()?;
        Some(Self {
            queue,
            thread: Some(thread),
        })
    }

    fn cancel(&self) {
        self.queue.generation.fetch_add(1, Ordering::AcqRel);
        self.queue.state.lock().expect("picture queue").pending = None;
        if let Some(thread) = &self.thread {
            thread.thread().unpark();
        }
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancel();
        {
            let mut state = self.queue.state.lock().expect("picture queue");
            state.stopped = true;
            self.queue.ready.notify_one();
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[doc(hidden)]
#[derive(Default)]
pub struct ComparisonWorker {
    worker: Rc<RefCell<Option<Worker>>>,
}

impl ComparisonWorker {
    pub(super) fn weak(&self) -> std::rc::Weak<RefCell<Option<Worker>>> {
        Rc::downgrade(&self.worker)
    }
}

pub(super) fn cancel(worker: &std::rc::Weak<RefCell<Option<Worker>>>) {
    if let Some(worker) = worker.upgrade() {
        if let Some(worker) = worker.borrow().as_ref() {
            worker.cancel();
        }
    }
}

pub(super) fn submit(
    worker: &std::rc::Weak<RefCell<Option<Worker>>>,
    comparison: &CardComparison,
    drawn: DrawnValues,
    room: u32,
    scale: u32,
    reduced: bool,
    direction: TextDirection,
) -> Option<mpsc::Receiver<Option<Result>>> {
    let worker = worker.upgrade()?;
    let mut worker = worker.borrow_mut();
    if worker.is_none() {
        *worker = Worker::start();
    }
    let worker = worker.as_ref()?;
    worker.cancel();
    let generation = worker.queue.generation.load(Ordering::Acquire);
    let (send, receive) = mpsc::sync_channel(1);
    let job = Job {
        comparison: comparison.clone(),
        drawn,
        room,
        scale,
        reduced,
        direction,
        accent: tessera_ui::accent::raw_accent_in_force(true),
        generation,
        result: send,
    };
    worker.queue.state.lock().ok()?.pending = Some(job);
    worker.queue.ready.notify_one();
    Some(receive)
}
