// SPDX-License-Identifier: GPL-3.0-or-later
//! The wake channel's substrate on this operating system: a pipe on Unix, an event the waiter
//! thread sleeps on with `WaitForMultipleObjects` on Windows, none elsewhere (the fixed poll
//! reads every queue within `POLL_INTERVAL`). The loop only sees the neutral surface below;
//! `wake_channel` answers [`WakeUnavailable::Unsupported`] where there is no channel.
#![allow(unsafe_code)]
use crate::runtime::wakeup::WakeUnavailable;
#[cfg(any(unix, windows))]
use tessera_ui::WakeTrigger;
use tessera_ui::{ApplicationHandle, UiRuntimeError, WakeRegistration};

#[cfg(unix)]
pub type WakeFd = std::os::fd::OwnedFd;
#[cfg(windows)]
pub type WakeFd = std::os::windows::io::OwnedHandle;

/// Owns the UI registration and stops the waiter without joining on the UI thread.
pub(crate) struct DescriptorWatch {
    _registration: WakeRegistration,
    #[cfg(unix)]
    control: std::os::unix::net::UnixStream,
    /// Manual-reset stop event shared with the waiter thread; set on drop and when the
    /// callback declines further watches.
    #[cfg(windows)]
    stop: std::sync::Arc<std::os::windows::io::OwnedHandle>,
}

#[cfg(unix)]
impl Drop for DescriptorWatch {
    fn drop(&mut self) {
        use std::io::Write;
        let _ = (&self.control).write(b"s");
    }
}

#[cfg(windows)]
impl Drop for DescriptorWatch {
    fn drop(&mut self) {
        set_event(&self.stop);
    }
}

/// Creates the waiter's manual-reset stop event, initially unset.
#[cfg(windows)]
fn stop_event() -> std::io::Result<std::sync::Arc<std::os::windows::io::OwnedHandle>> {
    create_event(true)
}

/// Creates the wake channel's auto-reset event, initially unset.
#[cfg(windows)]
fn channel_event() -> std::io::Result<std::sync::Arc<std::os::windows::io::OwnedHandle>> {
    create_event(false)
}

#[cfg(windows)]
fn create_event(
    manual_reset: bool,
) -> std::io::Result<std::sync::Arc<std::os::windows::io::OwnedHandle>> {
    use std::os::windows::io::{FromRawHandle, OwnedHandle};
    use windows::Win32::System::Threading::CreateEventW;
    // SAFETY: default security, unnamed, initially unset; a failure is `Err`, never a null
    // handle, and the fresh handle closes with `OwnedHandle`.
    let handle =
        unsafe { CreateEventW(None, manual_reset, false, None) }.map_err(std::io::Error::from)?;
    // SAFETY: the handle above is live and owned.
    Ok(std::sync::Arc::new(unsafe {
        OwnedHandle::from_raw_handle(handle.0)
    }))
}

/// Sets a stop or wake event. Never blocks.
#[cfg(windows)]
fn set_event(handle: &std::os::windows::io::OwnedHandle) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::SetEvent;
    // SAFETY: `handle` is a live event borrowed from its owner.
    let _ = unsafe { SetEvent(HANDLE(handle.as_raw_handle())) };
}

/// Watches a readiness descriptor the way the Unix waiter watches its pipe: a thread sleeps
/// in `WaitForMultipleObjects` on the descriptor and the stop event, and posts to the UI
/// thread whenever the descriptor is readable. There is no `MsgWaitForMultipleObjects` here
/// because the waiter owns no message queue; the UI thread's own pump still drains messages,
/// and the registration posts to it through `register_wake`.
#[cfg(windows)]
pub(crate) fn watch_readable(
    runtime: &ApplicationHandle,
    fd: WakeFd,
    mut callback: impl FnMut() -> bool + 'static,
) -> Result<DescriptorWatch, UiRuntimeError> {
    let stop = stop_event()?;
    let (registration, trigger) = runtime.timers().register_wake(Box::new({
        let stop = std::sync::Arc::clone(&stop);
        move || {
            let keep = callback();
            if !keep {
                set_event(&stop);
            }
            keep
        }
    }))?;
    std::thread::Builder::new()
        .name("tessera-wake".into())
        .spawn({
            let stop = std::sync::Arc::clone(&stop);
            move || wait_readable(fd, stop, trigger)
        })?;
    Ok(DescriptorWatch {
        _registration: registration,
        stop,
    })
}

#[cfg(unix)]
pub(crate) fn watch_readable(
    runtime: &ApplicationHandle,
    fd: WakeFd,
    mut callback: impl FnMut() -> bool + 'static,
) -> Result<DescriptorWatch, UiRuntimeError> {
    use std::io::Write;
    use std::os::unix::net::UnixStream;
    let (control, worker) = UnixStream::pair()?;
    control.set_nonblocking(true)?;
    let acknowledgement = control.try_clone()?;
    let (registration, trigger) = runtime.timers().register_wake(Box::new(move || {
        let keep = callback();
        let _ = (&acknowledgement).write(if keep { b"r" } else { b"s" });
        keep
    }))?;
    std::thread::Builder::new()
        .name("tessera-wake".into())
        .spawn(move || wait_readable(fd, worker, trigger))?;
    Ok(DescriptorWatch {
        _registration: registration,
        control,
    })
}

#[cfg(not(any(unix, windows)))]
pub(crate) fn watch_readable(
    _runtime: &ApplicationHandle,
    _fd: WakeFd,
    _callback: impl FnMut() -> bool + 'static,
) -> Result<DescriptorWatch, UiRuntimeError> {
    Err(UiRuntimeError::Unsupported)
}

#[cfg(unix)]
fn wait_readable(fd: WakeFd, mut control: std::os::unix::net::UnixStream, trigger: WakeTrigger) {
    use rustix::event::{PollFd, PollFlags, poll};
    use std::io::Read;
    let mut armed = true;
    loop {
        let mut fds = vec![PollFd::new(&control, PollFlags::IN)];
        if armed {
            fds.push(PollFd::new(&fd, PollFlags::IN));
        }
        match poll(&mut fds, None) {
            Err(rustix::io::Errno::INTR) => continue,
            Err(_) => return,
            Ok(_) => {}
        }
        let control_events = fds[0].revents();
        let backend_events = fds.get(1).map_or(PollFlags::empty(), PollFd::revents);
        drop(fds);
        if control_events.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
            return;
        }
        if control_events.contains(PollFlags::IN) {
            let mut bytes = [0; 64];
            match control.read(&mut bytes) {
                Ok(0) | Err(_) => return,
                Ok(count) => {
                    if bytes[..count].contains(&b's') {
                        return;
                    }
                    armed = true;
                }
            }
        }
        if backend_events.intersects(PollFlags::HUP | PollFlags::ERR | PollFlags::NVAL) {
            // Let the loop observe the dead descriptor before the waiter exits.
            trigger.trigger();
            return;
        }
        if backend_events.contains(PollFlags::IN) {
            trigger.trigger();
            armed = false;
        }
    }
}

/// Sleeps until the descriptor or the stop event is signaled and posts to the UI thread.
///
/// `WaitForMultipleObjects` (not `MsgWaitForMultipleObjects`): the waiter owns no message
/// queue, so there is nothing to pump for; the UI thread's own pump still drains messages,
/// and the post reaches it through `register_wake`. The auto-reset descriptor (or wake
/// channel) stays latched across the post, so no signal is lost while the tick runs.
#[cfg(windows)]
fn wait_readable(
    fd: WakeFd,
    stop: std::sync::Arc<std::os::windows::io::OwnedHandle>,
    trigger: WakeTrigger,
) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::{HANDLE, WAIT_FAILED, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{INFINITE, WaitForMultipleObjects};
    let handles = [HANDLE(fd.as_raw_handle()), HANDLE(stop.as_raw_handle())];
    loop {
        // SAFETY: both handles are live owned events; `bWaitAll` is false and no timeout is
        // armed, so the result names the first signaled handle.
        let waited = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if waited == WAIT_FAILED {
            // Let the loop observe the dead descriptor before the waiter exits.
            trigger.trigger();
            return;
        }
        if waited == WAIT_OBJECT_0 {
            trigger.trigger();
            continue;
        }
        // The stop event (or an abandonment, which events never report): the watch is over.
        return;
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use tessera_backend::{DrainOutcome, WakePipe, WakeSender};

    /// Wakes the loop from another thread.
    ///
    /// The thread that queued an input notifies the loop, which then reads the
    /// queue on its own thread. Waking twice before the loop runs costs one tick.
    #[derive(Clone, Debug)]
    pub struct LoopWaker(WakeSender);

    impl LoopWaker {
        /// Makes the loop run a tick soon. Never blocks: a full channel already
        /// holds a wake-up the loop has not seen.
        pub fn wake(&self) {
            self.0.wake();
        }
    }

    /// The loop's end of a [`wake_channel`]: readable once a [`LoopWaker`] woke it.
    ///
    /// Pattern: none; the receiving half of the channel. It keeps a writer of its
    /// own, so the channel never reads as closed (a closed socket is always
    /// readable, and the loop would spin).
    #[derive(Debug)]
    pub struct WakeReceiver(WakePipe);

    impl WakeReceiver {
        /// Consumes pending wake-ups; `false` when the read failed for good, so the
        /// descriptor may stay readable and the watch must stop.
        pub fn drain(&self) -> bool {
            !matches!(self.0.drain(), DrainOutcome::Failed(_))
        }

        /// A duplicate of the readable end for the runtime to watch.
        pub fn reader(&self) -> std::io::Result<Option<WakeFd>> {
            self.0.try_clone_reader().map(Some)
        }
    }

    /// A channel any thread can wake the loop through.
    pub fn wake_channel() -> Result<(LoopWaker, WakeReceiver), WakeUnavailable> {
        let pipe = WakePipe::new().map_err(|error| WakeUnavailable::Create(error.into()))?;
        let waker = LoopWaker(pipe.sender());
        Ok((waker, WakeReceiver(pipe)))
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use std::os::windows::io::OwnedHandle;
    use std::sync::Arc;

    /// Wakes the loop from another thread by setting the channel event.
    ///
    /// Never blocks: an auto-reset event already holding a wake-up stays signaled until the
    /// waiter takes it.
    #[derive(Clone, Debug)]
    pub struct LoopWaker {
        event: Arc<OwnedHandle>,
    }

    impl LoopWaker {
        /// Makes the loop run a tick soon. Never blocks.
        pub fn wake(&self) {
            set_event(&self.event);
        }
    }

    /// The loop's end of a [`wake_channel`]: readable once a [`LoopWaker`] woke it.
    ///
    /// An auto-reset event stands in for the Unix pipe: the wait takes the signal, which is
    /// the drain, so `drain` only reports the channel broken when the duplicate cannot be
    /// made. The duplicate keeps the watcher's end owned while the channel lives.
    #[derive(Debug)]
    pub struct WakeReceiver {
        event: Arc<OwnedHandle>,
    }

    impl WakeReceiver {
        /// Nothing to consume: the wait took the signal. Always healthy.
        pub fn drain(&self) -> bool {
            true
        }

        /// A duplicate of the readable end for the runtime to watch.
        pub fn reader(&self) -> std::io::Result<Option<WakeFd>> {
            duplicate(&self.event).map(Some)
        }
    }

    /// A channel any thread can wake the loop through.
    pub fn wake_channel() -> Result<(LoopWaker, WakeReceiver), WakeUnavailable> {
        let event =
            channel_event().map_err(|error| WakeUnavailable::Create(std::sync::Arc::new(error)))?;
        Ok((
            LoopWaker {
                event: Arc::clone(&event),
            },
            WakeReceiver { event },
        ))
    }
}

/// Duplicates an event handle for a watcher that takes ownership. The duplicate refers to
/// the same kernel object, so it is signaled exactly when the original is.
#[cfg(windows)]
fn duplicate(
    handle: &std::os::windows::io::OwnedHandle,
) -> std::io::Result<std::os::windows::io::OwnedHandle> {
    use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
    use windows::Win32::Foundation::{DUPLICATE_SAME_ACCESS, DuplicateHandle, HANDLE};
    use windows::Win32::System::Threading::GetCurrentProcess;
    let mut target = HANDLE::default();
    // SAFETY: duplicating within the current process; the source is a live owned event and
    // `target` is written by the call. A failure is `Err`, never a null handle.
    unsafe {
        DuplicateHandle(
            GetCurrentProcess(),
            HANDLE(handle.as_raw_handle()),
            GetCurrentProcess(),
            &raw mut target,
            0,
            false,
            DUPLICATE_SAME_ACCESS,
        )
    }
    .map_err(std::io::Error::from)?;
    // SAFETY: the duplicate above is live and owned.
    Ok(unsafe { OwnedHandle::from_raw_handle(target.0) })
}

#[cfg(not(any(unix, windows)))]
mod imp {
    use super::*;

    /// Never exists: [`wake_channel`] is unsupported here.
    #[derive(Clone, Debug)]
    pub struct LoopWaker(());

    impl LoopWaker {
        /// No-op: the fixed poll runs a tick within `POLL_INTERVAL` anyway.
        pub fn wake(&self) {}
    }

    /// Never exists: [`wake_channel`] is unsupported here.
    #[derive(Debug)]
    pub struct WakeReceiver(());

    impl WakeReceiver {
        pub fn drain(&self) -> bool {
            true
        }

        pub fn reader(&self) -> std::io::Result<Option<WakeFd>> {
            Ok(None)
        }
    }

    /// No wake channel on this platform.
    pub fn wake_channel() -> Result<(LoopWaker, WakeReceiver), WakeUnavailable> {
        Err(WakeUnavailable::Unsupported)
    }
}

pub use imp::{LoopWaker, WakeReceiver, wake_channel};
