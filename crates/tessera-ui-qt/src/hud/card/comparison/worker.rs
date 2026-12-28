// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::sync::{Arc, Condvar, LazyLock, Mutex, mpsc};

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

struct Queue {
    pending: Mutex<Option<Job>>,
    ready: Condvar,
}

fn worker() -> Option<&'static Arc<Queue>> {
    static WORKER: LazyLock<Option<Arc<Queue>>> = LazyLock::new(|| {
        let queue = Arc::new(Queue {
            pending: Mutex::new(None),
            ready: Condvar::new(),
        });
        let thread_queue = Arc::clone(&queue);
        std::thread::Builder::new()
            .name("tessera-qt-picture".into())
            .spawn(move || {
                loop {
                    let job = {
                        let mut pending = thread_queue.pending.lock().expect("picture queue");
                        while pending.is_none() {
                            pending = thread_queue.ready.wait(pending).expect("picture queue");
                        }
                        pending.take().expect("pending picture")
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
                }
            })
            .ok()
            .map(|_| queue)
    });
    WORKER.as_ref()
}

pub(super) fn submit(
    comparison: &CardComparison,
    drawn: DrawnValues,
    room: u32,
    scale: u32,
    reduced: bool,
    direction: TextDirection,
) -> Option<mpsc::Receiver<Option<Result>>> {
    let queue = worker()?;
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
    *queue.pending.lock().ok()? = Some(job);
    queue.ready.notify_one();
    Some(receive)
}
