// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::{mpsc, Arc, Condvar, Mutex};

pub(super) struct Result {
    pub key: String,
    pub value: serde_json::Value,
    pub complete: bool,
}

struct Job {
    comparison: CardComparison,
    drawn: DrawnValues,
    room: u32,
    scale: u32,
    reduced: bool,
    direction: TextDirection,
    accent: Option<[u8; 3]>,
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
}

struct Worker {
    queue: Arc<Queue>,
    thread: std::thread::JoinHandle<()>,
}

impl Worker {
    fn start() -> Option<Self> {
        let queue = Arc::new(Queue {
            state: Mutex::new(State::default()),
            ready: Condvar::new(),
        });
        let thread_queue = Arc::clone(&queue);
        let thread = std::thread::Builder::new()
            .name("tessera-qt-picture".into())
            .spawn(move || loop {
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
                tessera_ui::plugin::notify_accent(job.accent);
                for still in [true, false] {
                    if !still && job.reduced {
                        break;
                    }
                    let Some((key, value)) = super::prepare_comparison(
                        &job.comparison,
                        &job.drawn,
                        job.room,
                        job.scale,
                        still,
                        job.direction,
                    ) else {
                        let _ = job.result.send(None);
                        break;
                    };
                    let result = Result {
                        key,
                        value,
                        complete: !still || job.reduced,
                    };
                    if let Err(error) = job.result.send(Some(result)) {
                        if let Some(result) = error.0 {
                            shim::clear_swap_frames(&result.key);
                        }
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { queue, thread })
    }

    fn stop(self) {
        {
            let mut state = self.queue.state.lock().expect("picture queue");
            state.stopped = true;
            state.pending = None;
            self.queue.ready.notify_one();
        }
        let _ = self.thread.join();
    }
}

thread_local! {
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
}

pub(super) fn shutdown() {
    WORKER.with(|worker| {
        if let Some(worker) = worker.borrow_mut().take() {
            worker.stop();
        }
    });
}

pub(super) fn submit(
    comparison: &CardComparison,
    drawn: DrawnValues,
    room: u32,
    scale: u32,
    reduced: bool,
    direction: TextDirection,
) -> Option<mpsc::Receiver<Option<Result>>> {
    WORKER.with(|worker| {
        let mut worker = worker.borrow_mut();
        if worker.is_none() {
            *worker = Worker::start();
        }
        let queue = &worker.as_ref()?.queue;
        let (send, receive) = mpsc::sync_channel(0);
        let job = Job {
            comparison: comparison.clone(),
            drawn,
            room,
            scale,
            reduced,
            direction,
            accent: tessera_ui::accent::raw_accent_in_force(true),
            result: send,
        };
        queue.state.lock().ok()?.pending = Some(job);
        queue.ready.notify_one();
        Some(receive)
    })
}
