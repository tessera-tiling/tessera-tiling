// SPDX-License-Identifier: GPL-3.0-or-later
//! Non-blocking self-pipe waking the session loop when a background thread queues work.
//!
//! Pattern: Pure Fabrication / Indirection (GRASP): one owner for the non-blocking
//! `UnixStream::pair` and 64-byte drain loop shared by the compositor bridges, the
//! native observer and the application wake channel.

pub use crate::limits::{MAX_DRAIN_READS, WAKE_DRAIN_BUFFER_BYTES};
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::sync::Arc;

/// Cloning handle that any producer thread can use to wake the loop without blocking.
#[derive(Clone, Debug)]
pub struct WakeSender(Arc<UnixStream>);

impl WakeSender {
    /// Signals the pipe with one byte. Never blocks: a full buffer already holds a wake-up.
    pub fn wake(&self) {
        loop {
            match (&*self.0).write(&[1]) {
                Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
                _ => break,
            }
        }
    }
}

/// Non-blocking stream pair whose read end becomes readable when [`WakeSender::wake`] is called.
///
/// Keeps a clone of [`WakeSender`] so the write end never closes while the reader lives
/// (a closed socket is permanently readable and would make the event loop spin).
#[derive(Debug)]
pub struct WakePipe {
    reader: UnixStream,
    sender: WakeSender,
}

impl WakePipe {
    /// Creates a non-blocking `UnixStream::pair`.
    pub fn new() -> io::Result<Self> {
        Self::with_factory(UnixStream::pair)
    }

    /// Creates a [`WakePipe`] from an injected stream factory (used by descriptor-exhaustion tests).
    pub fn with_factory(
        factory: impl FnOnce() -> io::Result<(UnixStream, UnixStream)>,
    ) -> io::Result<Self> {
        let (reader, writer) = factory()?;
        reader.set_nonblocking(true)?;
        writer.set_nonblocking(true)?;
        let sender = WakeSender(Arc::new(writer));
        Ok(Self { reader, sender })
    }

    /// Returns a cloneable sender for producer threads.
    #[must_use]
    pub fn sender(&self) -> WakeSender {
        self.sender.clone()
    }

    /// Borrows the read descriptor for [`crate::SessionDriver::wake_fd`].
    #[must_use]
    pub fn wake_fd(&self) -> BorrowedFd<'_> {
        self.reader.as_fd()
    }

    /// Duplicates the read descriptor for a runtime watcher that takes ownership.
    ///
    /// The duplicate MUST NOT outlive this `WakePipe` (nor every [`WakeSender`]): the
    /// write end closes once they are gone, and the duplicate then reads EOF, which
    /// is permanently readable and would spin a watcher. Keep the `WakePipe` alive
    /// at least as long as the watcher.
    pub fn try_clone_reader(&self) -> io::Result<OwnedFd> {
        self.reader.try_clone().map(OwnedFd::from)
    }

    /// Signals the pipe directly.
    pub fn wake(&self) {
        self.sender.wake();
    }

    /// Consumes pending wake bytes so the descriptor stops being readable.
    ///
    /// Reads at most [`MAX_DRAIN_READS`] chunks, so a producer that keeps writing
    /// cannot hold the loop in here. When the cap is hit the descriptor stays readable
    /// and the loop wakes again, which keeps the wake-up level-triggered.
    ///
    /// A persistent read error or EOF is logged and reported as
    /// [`DrainOutcome::Failed`]: the descriptor then stays readable, so a watcher
    /// that keeps reacting to it would spin and should stop watching instead.
    pub fn drain(&self) -> DrainOutcome {
        drain_reader(&mut &self.reader, MAX_DRAIN_READS)
    }
}

/// What a [`WakePipe::drain`] left behind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DrainOutcome {
    /// Nothing is pending any more.
    Drained,
    /// The read cap was reached; bytes may remain and the descriptor stays readable.
    Capped,
    /// The read failed for good (error kind given); the descriptor may stay readable.
    Failed(io::ErrorKind),
}

fn drain_reader(reader: &mut impl Read, max_reads: usize) -> DrainOutcome {
    let mut buf = [0_u8; WAKE_DRAIN_BUFFER_BYTES];
    for _ in 0..max_reads {
        match reader.read(&mut buf) {
            Ok(0) => {
                tracing::warn!("wake pipe reached EOF: the write end is closed");
                return DrainOutcome::Failed(io::ErrorKind::UnexpectedEof);
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                return DrainOutcome::Drained;
            }
            Err(error) => {
                tracing::warn!(%error, "wake pipe drain failed");
                return DrainOutcome::Failed(error.kind());
            }
        }
    }
    DrainOutcome::Capped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wake_pipe_is_readable_after_wake_and_silent_after_drain() {
        let pipe = WakePipe::new().expect("wake pipe");
        let mut probe = [0_u8; 1];
        assert_eq!(
            (&pipe.reader).read(&mut probe).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );

        let sender = pipe.sender();
        sender.wake();
        sender.wake();
        assert_eq!((&pipe.reader).read(&mut probe).unwrap(), 1);

        pipe.drain();
        assert_eq!(
            (&pipe.reader).read(&mut probe).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn a_wake_pipe_propagates_factory_failure() {
        let err = WakePipe::with_factory(|| Err(io::Error::from_raw_os_error(24))).unwrap_err();
        assert_eq!(err.raw_os_error(), Some(24));
    }

    /// Yields the scripted results in order. Once they run out it reports `WouldBlock`,
    /// or, when `endless` is set, reads a full buffer forever.
    struct Scripted {
        steps: std::collections::VecDeque<io::Result<usize>>,
        endless: bool,
        reads: usize,
    }

    impl Read for Scripted {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.reads += 1;
            match self.steps.pop_front() {
                Some(step) => step,
                None if self.endless => Ok(buf.len()),
                None => Err(io::Error::from(io::ErrorKind::WouldBlock)),
            }
        }
    }

    fn scripted(steps: Vec<io::Result<usize>>, endless: bool) -> Scripted {
        Scripted {
            steps: steps.into(),
            endless,
            reads: 0,
        }
    }

    #[test]
    fn drain_stops_at_the_read_cap_when_bytes_keep_arriving() {
        let mut reader = scripted(Vec::new(), true);
        assert_eq!(drain_reader(&mut reader, 10), DrainOutcome::Capped);
        assert_eq!(reader.reads, 10);
    }

    #[test]
    fn drain_retries_interrupted_reads_and_then_drains() {
        let mut reader = scripted(
            vec![
                Err(io::Error::from(io::ErrorKind::Interrupted)),
                Err(io::Error::from(io::ErrorKind::Interrupted)),
                Ok(1),
            ],
            false,
        );
        assert_eq!(drain_reader(&mut reader, 64), DrainOutcome::Drained);
        assert_eq!(reader.reads, 4);
    }

    #[test]
    fn drain_reports_a_persistent_error_instead_of_swallowing_it() {
        let mut reader = scripted(
            vec![Err(io::Error::from(io::ErrorKind::PermissionDenied))],
            false,
        );
        assert_eq!(
            drain_reader(&mut reader, 64),
            DrainOutcome::Failed(io::ErrorKind::PermissionDenied)
        );
        assert_eq!(reader.reads, 1);
    }

    #[test]
    fn drain_reports_eof_as_failure() {
        let mut reader = scripted(vec![Ok(0)], false);
        assert_eq!(
            drain_reader(&mut reader, 64),
            DrainOutcome::Failed(io::ErrorKind::UnexpectedEof)
        );
    }

    #[test]
    fn a_full_socket_buffer_does_not_block_wakes_and_drains_to_empty() {
        let pipe = WakePipe::new().expect("wake pipe");
        let sender = pipe.sender();
        for _ in 0..100_000 {
            sender.wake();
        }
        assert_eq!(pipe.drain(), DrainOutcome::Drained);
        let mut probe = [0_u8; 1];
        assert_eq!(
            (&pipe.reader).read(&mut probe).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
    }

    #[test]
    fn a_capped_drain_leaves_the_descriptor_readable_for_the_next_wake() {
        let pipe = WakePipe::new().expect("wake pipe");
        let sender = pipe.sender();
        for _ in 0..50_000 {
            sender.wake();
        }
        assert_eq!(drain_reader(&mut &pipe.reader, 2), DrainOutcome::Capped);
        let mut probe = [0_u8; 1];
        assert_eq!((&pipe.reader).read(&mut probe).unwrap(), 1);
    }

    #[test]
    fn a_cloned_reader_reads_eof_once_the_pipe_and_senders_are_gone() {
        let pipe = WakePipe::new().expect("wake pipe");
        let clone = pipe.try_clone_reader().expect("clone");
        drop(pipe);
        let mut stream = UnixStream::from(clone);
        let mut probe = [0_u8; 1];
        assert_eq!(stream.read(&mut probe).unwrap(), 0);
    }
}
