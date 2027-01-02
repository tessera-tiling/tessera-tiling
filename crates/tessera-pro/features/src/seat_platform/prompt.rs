// SPDX-License-Identifier: Elastic-2.0
//! Which use of the credential store may open an unlock prompt: the first one of a session, and
//! one that follows an action of the user. Every other use is quiet.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use keyring_core::{Entry, Error};

use crate::seat::SeatStoreError;

/// What the next read or save may do.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Turn {
    /// The first use: ask to open what the seat is in.
    Start,
    /// The user acted: ask to open what the seat is in, or where a new one goes.
    User,
    /// Ask nothing.
    Quiet,
}

/// Opens what keeps an account locked, as far as the turn lets it ask the user.
pub(super) type Ask = dyn Fn(&str, Turn) -> Result<(), SeatStoreError> + Send + Sync;

pub(super) struct Prompts {
    /// `None` where the store itself asks, at any read.
    ask: Option<Box<Ask>>,
    turn: Mutex<Turn>,
    open: AtomicBool,
}

impl Prompts {
    pub(super) fn new(ask: Option<Box<Ask>>, turn: Turn) -> Self {
        Self {
            ask,
            turn: Mutex::new(turn),
            open: AtomicBool::new(false),
        }
    }

    /// The user acted, so the next read or save may ask.
    pub(super) fn allow(&self) {
        *self.turn.lock().unwrap_or_else(PoisonError::into_inner) = Turn::User;
    }

    /// Whether a read that may ask is running, or was granted and its answer not taken yet.
    pub(super) fn open(&self) -> bool {
        self.open.load(Ordering::SeqCst)
    }

    /// The answer of the read was taken.
    pub(super) fn taken(&self) {
        self.open.store(false, Ordering::SeqCst);
    }

    pub(super) fn read(&self, account: &str, entry: &Entry) -> keyring_core::Result<Vec<u8>> {
        let turn = self.turn();
        self.open
            .store(turn != Turn::Quiet || self.ask.is_none(), Ordering::SeqCst);
        let answer = self
            .prepare(account, turn)
            .and_then(|()| entry.get_secret());
        if answer.is_err() {
            self.taken();
        }
        answer
    }

    pub(super) fn save(
        &self,
        account: &str,
        entry: &Entry,
        bytes: &[u8],
    ) -> keyring_core::Result<()> {
        self.prepare(account, self.turn())?;
        entry.set_secret(bytes)
    }

    /// The turn that is due; the next one is quiet.
    fn turn(&self) -> Turn {
        std::mem::replace(
            &mut *self.turn.lock().unwrap_or_else(PoisonError::into_inner),
            Turn::Quiet,
        )
    }

    /// Asks as `turn` allows. Only a refusal ends the use here; the store reports any other failure.
    fn prepare(&self, account: &str, turn: Turn) -> keyring_core::Result<()> {
        match &self.ask {
            Some(ask)
                if turn != Turn::Quiet && ask(account, turn) == Err(SeatStoreError::Locked) =>
            {
                Err(failed(SeatStoreError::Locked))
            }
            _ => Ok(()),
        }
    }
}

pub(super) fn failed(error: SeatStoreError) -> Error {
    Error::NoStorageAccess(Box::new(error))
}

/// What an error of the store means for the seat.
pub(super) fn keyring_error(error: &Error) -> SeatStoreError {
    match error {
        Error::NoStorageAccess(cause) | Error::PlatformFailure(cause) => cause
            .downcast_ref()
            .copied()
            .unwrap_or(SeatStoreError::Denied),
        _ => SeatStoreError::Unavailable,
    }
}
