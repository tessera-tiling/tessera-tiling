// SPDX-License-Identifier: GPL-3.0-or-later
//! Nonblocking signal delivery on this operating system: `signal-hook` on unix
//! (SIGHUP reloads, SIGINT/SIGTERM shut down); on Windows the console control
//! events Ctrl-C and Ctrl-Break (through `ctrlc`) shut down, and there is no
//! reload signal.

use std::sync::mpsc::{self, Receiver};

use crate::AppError;
use crate::runtime::daemon::SignalIntent;

#[cfg(unix)]
use std::sync::Arc;
#[cfg(unix)]
use std::sync::atomic::AtomicBool;
#[cfg(unix)]
use std::thread::{self, JoinHandle};

#[cfg(unix)]
use signal_hook::consts::{SIGHUP, SIGINT, SIGTERM};
#[cfg(unix)]
use signal_hook::flag;
#[cfg(unix)]
use signal_hook::iterator::{Handle, Signals};

/// Maps only the signals owned by the controller.
#[cfg(unix)]
pub fn signal_intent(signal: i32) -> Option<SignalIntent> {
    match signal {
        SIGHUP => Some(SignalIntent::Reload),
        SIGINT | SIGTERM => Some(SignalIntent::Shutdown),
        _ => None,
    }
}

/// Owns the signal source and closes it when the application exits.
pub struct SignalSource {
    receiver: Receiver<SignalIntent>,
    #[cfg(unix)]
    handle: Handle,
    #[cfg(unix)]
    thread: Option<JoinHandle<()>>,
}

impl SignalSource {
    pub fn install() -> Result<Self, AppError> {
        Self::install_waking(|| {})
    }

    /// Installs the signal thread, which calls `wake` after it queued an
    /// intent, so the main loop handles it at once instead of on its next
    /// scheduled tick.
    #[cfg(unix)]
    pub fn install_waking(wake: impl Fn() + Send + 'static) -> Result<Self, AppError> {
        // Second SIGINT/SIGTERM terminates immediately (exit code 128 + signal, matching POSIX shells).
        for sig in [SIGINT, SIGTERM] {
            let armed = Arc::new(AtomicBool::new(false));
            flag::register_conditional_shutdown(sig, 128 + sig, Arc::clone(&armed))
                .map_err(crate::runtime::daemon::lifecycle_error)?;
            flag::register(sig, armed).map_err(crate::runtime::daemon::lifecycle_error)?;
        }
        let mut signals = Signals::new([SIGHUP, SIGINT, SIGTERM])
            .map_err(crate::runtime::daemon::lifecycle_error)?;
        let handle = signals.handle();
        let (sender, receiver) = mpsc::channel();
        let thread = thread::spawn(move || {
            for signal in signals.forever() {
                if let Some(intent) = signal_intent(signal) {
                    if sender.send(intent).is_err() {
                        break;
                    }
                    wake();
                }
            }
        });
        Ok(Self {
            receiver,
            handle,
            thread: Some(thread),
        })
    }

    /// Installs the console control handler (Ctrl-C, Ctrl-Break), which calls
    /// `wake` after it queued a shutdown. The OS keeps one handler per
    /// process and `ctrlc` cannot remove it, so a second install fails with
    /// the lifecycle error and a dropped source simply stops being read.
    #[cfg(windows)]
    pub fn install_waking(wake: impl Fn() + Send + 'static) -> Result<Self, AppError> {
        let (sender, receiver) = mpsc::channel();
        ctrlc::set_handler(move || {
            if sender.send(SignalIntent::Shutdown).is_ok() {
                wake();
            }
        })
        .map_err(|error| AppError::with_detail(crate::message_ids::LIFECYCLE, error.to_string()))?;
        Ok(Self { receiver })
    }

    pub fn pending(&self) -> impl Iterator<Item = SignalIntent> + '_ {
        self.receiver.try_iter()
    }
}

#[cfg(unix)]
impl Drop for SignalSource {
    fn drop(&mut self) {
        self.handle.close();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn signal_intent_maps_signals_and_install_does_not_leak() {
        assert_eq!(signal_intent(SIGHUP), Some(SignalIntent::Reload));
        assert_eq!(signal_intent(SIGTERM), Some(SignalIntent::Shutdown));
        assert_eq!(signal_intent(SIGINT), Some(SignalIntent::Shutdown));
        assert_eq!(signal_intent(0), None);
        // Installation and drop must not leak a blocked signal thread.
        drop(SignalSource::install().unwrap());
    }
}
