// SPDX-License-Identifier: Elastic-2.0
//! The seat in a Secret Service: which record is read or written, and when the user is asked.
//!
//! One session with the service does everything. KeePassXC gives access to an entry per D-Bus
//! connection, so a second connection would find a seat locked that the first one may read.
//!
//! A record is written over only after a read showed it: what a read could not find may hold the
//! seat of this installation.

use std::sync::{Arc, Mutex, PoisonError};

use keyring_core::api::{Credential, CredentialApi};
use keyring_core::{Entry, Error};

use super::Native;
use super::prompt::{Turn, failed};
use crate::seat::SeatStoreError;

type Answer<T> = Result<T, SeatStoreError>;

/// The records of one account, by path.
#[derive(Clone, Debug, Default)]
pub(super) struct Found {
    pub(super) unlocked: Vec<String>,
    pub(super) locked: Vec<String>,
}

/// One session with a Secret Service. Only the two `unlock` calls may ask the user, and `search`
/// while no collection is open: KeePassXC then asks to open a database.
pub(super) trait Service: Send + Sync + 'static {
    /// Forgets what the session knows and starts another one at the next call. Each use of the
    /// store starts here: KeePassXC does not tell when its list of collections changes, and a
    /// service that started again does not know the old session.
    fn renew(&self);
    fn any_open(&self) -> Answer<bool>;
    /// `None` when the service has no default collection.
    fn default_locked(&self) -> Answer<Option<bool>>;
    fn search(&self, account: &str) -> Answer<Found>;
    fn unlock_default(&self) -> Answer<()>;
    fn unlock(&self, records: &[String]) -> Answer<()>;
    fn read(&self, record: &str) -> Answer<Vec<u8>>;
    fn replace(&self, record: &str, secret: &[u8]) -> Answer<()>;
    /// Adds a record to the default collection, beside any other one, and gives its path.
    fn create(&self, account: &str, secret: &[u8]) -> Answer<String>;
    fn delete(&self, record: &str) -> Answer<()>;
}

/// Whether the records of an account can be used without a prompt, and "no record" is true.
/// `default_locked` is `None` when the service has no default collection.
pub(super) fn reach(unlocked: usize, locked: usize, default_locked: Option<bool>) -> Answer<()> {
    match (unlocked, locked, default_locked) {
        (_, 1.., _) | (0, 0, Some(true)) => Err(SeatStoreError::Locked),
        (1.., 0, _) | (0, 0, Some(false)) => Ok(()),
        (0, 0, None) => Err(SeatStoreError::Unavailable),
    }
}

/// The platform store over `service`.
pub(super) fn native(service: impl Service) -> Native {
    let service = Arc::new(service);
    let asked = Arc::clone(&service);
    Native {
        entries: Box::new(move |account| {
            Ok(Entry::new_with_credential(Arc::new(Record {
                service: Arc::clone(&service),
                account: account.to_owned(),
                seen: Mutex::default(),
            })))
        }),
        ask: Some(Box::new(move |account, turn| ask(&*asked, account, turn))),
    }
}

fn ask(service: &impl Service, account: &str, turn: Turn) -> Answer<()> {
    service.renew();
    let default_locked = || Ok(turn == Turn::User && service.default_locked()? == Some(true));
    // Before the search, which would ask as well while nothing is open.
    if !service.any_open()? && default_locked()? {
        service.unlock_default()?;
    }
    let mut found = service.search(account)?;
    if found.unlocked.is_empty() && default_locked()? {
        service.unlock_default()?;
        found = service.search(account)?;
    }
    if found.locked.is_empty() {
        return Ok(());
    }
    service.unlock(&found.locked)
}

/// The record of one account. Nothing here asks the user.
struct Record<S> {
    service: Arc<S>,
    account: String,
    /// The record that the last read showed, or that this entry created.
    seen: Mutex<Option<String>>,
}

impl<S: Service> Record<S> {
    fn path(&self) -> keyring_core::Result<String> {
        let found = self.found().map_err(failed)?;
        match <[String; 1]>::try_from(found.unlocked) {
            Ok([record]) => Ok(record),
            Err(none) if none.is_empty() => Err(Error::NoEntry),
            Err(_) => Err(failed(SeatStoreError::Unavailable)),
        }
    }

    fn see(&self, record: Option<String>) {
        *self.seen.lock().unwrap_or_else(PoisonError::into_inner) = record;
    }

    fn has_seen(&self, record: &str) -> bool {
        let seen = self.seen.lock().unwrap_or_else(PoisonError::into_inner);
        seen.as_deref() == Some(record)
    }

    fn found(&self) -> Answer<Found> {
        self.service.renew();
        let found = if self.service.any_open()? {
            self.service.search(&self.account)?
        } else {
            Found::default()
        };
        let default_locked = if found.unlocked.is_empty() && found.locked.is_empty() {
            self.service.default_locked()?
        } else {
            None
        };
        reach(found.unlocked.len(), found.locked.len(), default_locked)?;
        Ok(found)
    }
}

impl<S: Service> CredentialApi for Record<S> {
    fn get_secret(&self) -> keyring_core::Result<Vec<u8>> {
        let path = self.path().inspect_err(|error| {
            if matches!(error, Error::NoEntry) {
                self.see(None);
            }
        })?;
        let secret = self.service.read(&path).map_err(failed)?;
        self.see(Some(path));
        Ok(secret)
    }

    fn set_secret(&self, secret: &[u8]) -> keyring_core::Result<()> {
        match self.path() {
            Ok(record) if self.has_seen(&record) => self.service.replace(&record, secret),
            Ok(_) => Err(SeatStoreError::Unavailable),
            Err(Error::NoEntry) => self
                .service
                .create(&self.account, secret)
                .map(|record| self.see(Some(record))),
            Err(error) => return Err(error),
        }
        .map_err(failed)
    }

    fn delete_credential(&self) -> keyring_core::Result<()> {
        self.service.delete(&self.path()?).map_err(failed)
    }

    fn get_credential(&self) -> keyring_core::Result<Option<Arc<Credential>>> {
        self.path().map(|_| None)
    }

    fn get_specifiers(&self) -> Option<(String, String)> {
        Some((super::SERVICE.to_owned(), self.account.clone()))
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}
