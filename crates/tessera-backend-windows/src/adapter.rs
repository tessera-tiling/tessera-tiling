// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows User32 factory implementing `BackendFactory`.

use std::sync::{Arc, Mutex};

use tessera_backend::operation::Clock;
use tessera_backend::{
    BackendError, BackendFactory, BackendSlug, NativeSessionFacts, Probe, SessionDriver,
    UnavailableReason,
};

use crate::client::Win32Client;
use crate::error::Win32CallError;
use crate::session::{WindowsUser32Session, declared_operations};

type Opener<C> = Box<dyn Fn() -> Result<Arc<C>, Win32CallError> + Send + Sync>;
/// Factory creating Windows User32 sessions.
///
/// The client is opened by the probe (or the first open) and kept; a failed open is not cached,
/// so the next probe retries.
pub struct WindowsUser32Factory<C: Win32Client + 'static> {
    opener: Opener<C>,
    client: Mutex<Option<Arc<C>>>,
    clock: Arc<dyn Clock>,
}

impl<C: Win32Client + 'static> WindowsUser32Factory<C> {
    /// Builds a factory over an already opened `client`; `clock` times every session it opens.
    #[must_use]
    pub fn new(client: Arc<C>, clock: Arc<dyn Clock>) -> Self {
        Self {
            opener: Box::new(move || Ok(Arc::clone(&client))),
            client: Mutex::new(None),
            clock,
        }
    }

    /// A factory whose client is created on first use by `opener`.
    #[must_use]
    pub fn with_opener(
        opener: impl Fn() -> Result<Arc<C>, Win32CallError> + Send + Sync + 'static,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            opener: Box::new(opener),
            client: Mutex::new(None),
            clock,
        }
    }

    fn client(&self) -> Result<Arc<C>, Win32CallError> {
        let mut slot = self
            .client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(client) = slot.as_ref() {
            return Ok(Arc::clone(client));
        }
        let client = (self.opener)()?;
        *slot = Some(Arc::clone(&client));
        Ok(client)
    }

    fn open_session(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        let client = self.client().map_err(unavailable)?;
        Ok(Box::new(WindowsUser32Session::new(
            client,
            Arc::clone(&self.clock),
        )))
    }
}

fn reason(error: &Win32CallError) -> UnavailableReason {
    UnavailableReason::ClientStartFailed {
        detail: error.to_string(),
    }
}

fn unavailable(error: Win32CallError) -> BackendError {
    BackendError::UnavailableBackend {
        id: WINDOWS_SLUG,
        reason: reason(&error),
    }
}

/// The production factory: the client is the live `SystemWin32Client`.
#[cfg(windows)]
impl WindowsUser32Factory<crate::system::SystemWin32Client> {
    #[must_use]
    pub fn system(clock: Arc<dyn Clock>) -> Self {
        let client_clock = Arc::clone(&clock);
        Self::with_opener(
            move || crate::system::SystemWin32Client::new(Arc::clone(&client_clock)).map(Arc::new),
            clock,
        )
    }
}

/// The slug of the Windows User32/DWM adapter.
pub const WINDOWS_SLUG: BackendSlug = BackendSlug::new("windows");

impl<C: Win32Client + 'static> BackendFactory for WindowsUser32Factory<C> {
    fn id(&self) -> BackendSlug {
        WINDOWS_SLUG
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["windows", "win32", "dwm"]
    }

    fn support_tier(&self) -> tessera_backend::SupportTier {
        tessera_backend::SupportTier::Verified
    }

    fn probe(&self) -> Probe {
        // Opening the client is the probe: a client that cannot start means no backend.
        let client = match self.client() {
            Ok(client) => client,
            Err(error) => return Probe::unavailable(reason(&error)),
        };
        Probe::available(declared_operations(client.supports_pick()))
    }

    fn serves(&self, _session: &tessera_backend::SessionFacts<'_>) -> bool {
        cfg!(windows)
    }

    fn open(&self, probe: &Probe) -> Result<Box<dyn SessionDriver>, BackendError> {
        if let Some(reason) = probe.reason() {
            return Err(BackendError::UnavailableBackend {
                id: WINDOWS_SLUG,
                reason: reason.clone(),
            });
        }

        self.open_session()
    }

    fn open_inspection(&self) -> Result<Box<dyn SessionDriver>, BackendError> {
        self.open_session()
    }
    fn native_session_facts(&self) -> Option<NativeSessionFacts> {
        #[cfg(windows)]
        {
            crate::system::native_session_facts()
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}
