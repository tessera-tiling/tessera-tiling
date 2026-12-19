// SPDX-License-Identifier: GPL-3.0-or-later
//! The self-pipe that wakes the Qt loop from another thread: a trigger is one nonblocking byte
//! on a socket the loop watches, so the woken callback only runs on the Qt thread.

use std::io::{self, Read, Write};
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::sync::Arc;

/// The write end; clones wake the same loop.
#[derive(Clone)]
pub struct Waker(Arc<UnixStream>);

/// The read end's emptier, on the Qt thread.
pub struct Drain(UnixStream);

/// A new pipe: the waker, and the descriptor the Qt loop watches.
pub fn pipe() -> io::Result<(Waker, OwnedFd)> {
    let (reader, writer) = UnixStream::pair()?;
    reader.set_nonblocking(true)?;
    writer.set_nonblocking(true)?;
    Ok((Waker(Arc::new(writer)), OwnedFd::from(reader)))
}

impl Waker {
    /// Never blocks and never fails: a full pipe already holds a wake-up; a closed one has no
    /// loop left.
    pub fn wake(&self) {
        let _ = (&*self.0).write(&[1]);
    }
}

impl Drain {
    /// Drains what `fd` (from [`pipe`]) holds.
    pub fn of(fd: &OwnedFd) -> io::Result<Self> {
        Ok(Self(UnixStream::from(fd.try_clone()?)))
    }

    /// Reads every pending wake-up byte.
    pub fn drain(&mut self) {
        let mut sink = [0_u8; 64];
        while matches!(self.0.read(&mut sink), Ok(read) if read > 0) {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_wake_on_a_full_pipe_is_not_lost_or_blocking() {
        let (waker, fd) = pipe().unwrap();
        for _ in 0..1_000_000 {
            waker.wake();
            if (&*waker.0).write(&[1]).is_err() {
                break;
            }
        }
        waker.wake();
        let mut drain = Drain::of(&fd).unwrap();
        drain.drain();
        waker.wake();
        let mut one = [0_u8; 8];
        assert_eq!(drain.0.read(&mut one).unwrap(), 1);
    }
}
