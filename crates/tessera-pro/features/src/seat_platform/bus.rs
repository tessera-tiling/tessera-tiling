// SPDX-License-Identifier: Elastic-2.0
//! The Secret Service on the session bus.

use std::sync::{Mutex, PoisonError};

use futures_lite::StreamExt;
use futures_lite::future::{block_on, or};
use secret_service::blocking::SecretService;
use secret_service::{EncryptionType, Error};

use super::SERVICE;
use super::secret_service::{Found, Service};
use crate::seat::SeatStoreError;

/// The records written so far have this type, so it stays.
const CONTENT_TYPE: &str = "application/octet-stream";

pub(super) struct Bus {
    connection: zbus::Connection,
    /// The encrypted session of the use that runs. The next one opens another on the same
    /// connection, which keeps the access the user gave.
    ///
    /// shortcut: the service keeps the old sessions until the connection ends; close them when a
    /// use comes more often than every few minutes.
    session: Mutex<Option<SecretService<'static>>>,
}

impl Bus {
    /// `None` when the session has no Secret Service.
    pub(super) fn open() -> Option<Self> {
        let connection = block_on(zbus::Connection::session()).ok()?;
        let session = session(&connection).ok()?;
        Some(Self {
            connection,
            session: Mutex::new(Some(session)),
        })
    }

    fn call<T>(
        &self,
        work: impl FnOnce(&SecretService<'_>) -> Result<T, Error>,
    ) -> Result<T, SeatStoreError> {
        let mut held = self.session.lock().unwrap_or_else(PoisonError::into_inner);
        let session = match &mut *held {
            Some(session) => session,
            none => none.insert(session(&self.connection).map_err(|error| meaning(&error))?),
        };
        work(session).map_err(|error| meaning(&error))
    }

    /// Runs an unlock, which may wait for the user. A service that stops says nothing about the
    /// prompt that it had open, so the unlock ends when the service leaves the bus.
    fn ask(
        &self,
        unlock: impl AsyncFnOnce(&secret_service::SecretService<'_>) -> Result<(), Error>,
    ) -> Result<(), SeatStoreError> {
        let asked = async {
            let bus = zbus::fdo::DBusProxy::new(&self.connection).await?;
            let mut owners = bus
                .receive_name_owner_changed_with_args(&[(0, "org.freedesktop.secrets")])
                .await?;
            let service = secret_service::SecretService::connect_with_existing(
                EncryptionType::Dh,
                self.connection.clone(),
            )
            .await?;
            let stopped = async {
                while let Some(change) = owners.next().await {
                    // Without an old owner the service only starts.
                    if change.args()?.old_owner().is_some() {
                        break;
                    }
                }
                Err(Error::Unavailable)
            };
            or(unlock(&service), stopped).await
        };
        block_on(asked).map_err(|error| meaning(&error))
    }
}

fn session(connection: &zbus::Connection) -> Result<SecretService<'static>, Error> {
    SecretService::connect_with_existing(EncryptionType::Dh, connection.clone())
}

fn attributes(account: &str) -> std::collections::HashMap<&str, &str> {
    [("service", SERVICE), ("username", account)].into()
}

fn path(record: &str) -> Result<zbus::OwnedObjectPath, Error> {
    zbus::OwnedObjectPath::try_from(record).map_err(|_| Error::NoResult)
}

impl Service for Bus {
    fn renew(&self) {
        *self.session.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }

    fn any_open(&self) -> Result<bool, SeatStoreError> {
        self.call(|service| {
            Ok(service
                .get_all_collections()?
                .iter()
                .any(|collection| matches!(collection.is_locked(), Ok(false))))
        })
    }

    fn default_locked(&self) -> Result<Option<bool>, SeatStoreError> {
        self.call(|service| match service.get_default_collection() {
            Err(Error::NoResult) => Ok(None),
            collection => collection?.is_locked().map(Some),
        })
    }

    fn search(&self, account: &str) -> Result<Found, SeatStoreError> {
        self.call(|service| {
            let found = service.search_items(attributes(account))?;
            let paths = |items: &[secret_service::blocking::Item<'_>]| {
                items
                    .iter()
                    .map(|item| item.item_path.to_string())
                    .collect()
            };
            Ok(Found {
                unlocked: paths(&found.unlocked),
                locked: paths(&found.locked),
            })
        })
    }

    fn unlock_default(&self) -> Result<(), SeatStoreError> {
        self.ask(async |service| {
            let collection = service.get_default_collection().await?;
            collection.unlock().await?;
            collection.ensure_unlocked().await
        })
    }

    fn unlock(&self, records: &[String]) -> Result<(), SeatStoreError> {
        self.ask(async |service| {
            let mut items = Vec::new();
            for record in records {
                items.push(service.get_item_by_path(path(record)?).await?);
            }
            service.unlock_all(&items.iter().collect::<Vec<_>>()).await
        })
    }

    fn read(&self, record: &str) -> Result<Vec<u8>, SeatStoreError> {
        self.call(|service| service.get_item_by_path(path(record)?)?.get_secret())
    }

    fn replace(&self, record: &str, secret: &[u8]) -> Result<(), SeatStoreError> {
        self.call(|service| {
            service
                .get_item_by_path(path(record)?)?
                .set_secret(secret, CONTENT_TYPE)
        })
    }

    fn create(&self, account: &str, secret: &[u8]) -> Result<String, SeatStoreError> {
        self.call(|service| {
            let label = format!("keyring:{account}@{SERVICE}");
            service
                .get_default_collection()?
                .create_item(&label, attributes(account), secret, false, CONTENT_TYPE)
                .map(|item| item.item_path.to_string())
        })
    }

    fn delete(&self, record: &str) -> Result<(), SeatStoreError> {
        self.call(|service| service.get_item_by_path(path(record)?)?.delete())
    }
}

/// What an error of the service means for the seat.
fn meaning(error: &Error) -> SeatStoreError {
    match error {
        Error::Locked | Error::Prompt => SeatStoreError::Locked,
        Error::Zbus(zbus::Error::MethodError(name, ..))
            if name.as_str() == "org.freedesktop.Secret.Error.IsLocked" =>
        {
            SeatStoreError::Locked
        }
        Error::NoResult | Error::Unavailable => SeatStoreError::Unavailable,
        _ => SeatStoreError::Denied,
    }
}

/// GNOME, KDE and KeePassXC users read the same words for the same refusal.
#[cfg(test)]
#[test]
fn the_errors_of_the_service_keep_their_meaning() {
    use tessera_backend_test_support::assert_eq;
    for (error, expected) in [
        (Error::Prompt, SeatStoreError::Locked),
        (Error::Locked, SeatStoreError::Locked),
        (Error::NoResult, SeatStoreError::Unavailable),
        (Error::Unavailable, SeatStoreError::Unavailable),
        (Error::PromptDisconnected, SeatStoreError::Denied),
    ] {
        assert_eq!(meaning(&error), expected);
    }
}
