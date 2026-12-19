// SPDX-License-Identifier: GPL-3.0-or-later
//! `UiProviderFactory` fakes shared by the provider tests: one configurable fake and the
//! desktop rule of the libadwaita stand-in.
//!
//! Every test crate that declares `mod support { pub mod fake_provider; }` uses a subset.
#![allow(dead_code)]

use std::cell::RefCell;

use tessera_ui::{
    ApplicationHandle, DesktopToolkit as Family, Platform, UiProbe, UiProviderFactory,
    UiProviderId, UiSessionFacts, UiUnavailableReason,
};
use tessera_ui_test_support::conformance::NoopRuntime;

thread_local! {
    /// What the fakes were asked to do, in order: `probe <id>`, `open <id>`.
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Takes the log, leaving it empty for the next step of the test.
pub fn take_log() -> Vec<String> {
    LOG.with(|log| std::mem::take(&mut *log.borrow_mut()))
}

/// A provider whose answers are fixed at compile time, so it can be a
/// `static` like the real ones. Reasons are built on demand because some
/// carry heap data.
pub struct FakeProvider {
    pub id: &'static str,
    pub priority: u8,
    pub platforms: &'static [Platform],
    /// `Err(reason)` makes the probe report the provider unavailable.
    pub probe: Result<(), fn() -> UiUnavailableReason>,
    /// `Err(reason)` makes `open` fail after a successful probe.
    pub open: Result<(), fn() -> UiUnavailableReason>,
}

impl UiProviderFactory for FakeProvider {
    fn id(&self) -> UiProviderId {
        UiProviderId::new(self.id)
    }
    fn platforms(&self) -> &'static [Platform] {
        self.platforms
    }
    fn priority(&self) -> u8 {
        self.priority
    }
    fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
        LOG.with(|log| log.borrow_mut().push(format!("probe {}", self.id)));
        match self.probe {
            Ok(()) => UiProbe::Available,
            Err(reason) => UiProbe::Unavailable { reason: reason() },
        }
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        LOG.with(|log| log.borrow_mut().push(format!("open {}", self.id)));
        self.open
            .map_err(|reason| reason())
            .map(|()| ApplicationHandle::from_runtime(NoopRuntime))
    }
}

const LINUX: &[Platform] = &[Platform::Linux];

/// The libadwaita provider's rule, without libadwaita: it names the desktop family it
/// serves and probes available; the registry, not the provider, turns other desktops away.
pub struct DesktopToolkit {
    pub id: &'static str,
    pub priority: u8,
}

impl UiProviderFactory for DesktopToolkit {
    fn id(&self) -> UiProviderId {
        UiProviderId::new(self.id)
    }
    fn platforms(&self) -> &'static [Platform] {
        LINUX
    }
    fn priority(&self) -> u8 {
        self.priority
    }
    fn preferred_desktop_toolkit(&self) -> Option<Family> {
        Some(Family::Adwaita)
    }
    fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
        UiProbe::Available
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        // No toolkit here: a test that reaches this call records the refusal and so shows
        // that the selection opened a provider it should have passed over.
        Err(UiUnavailableReason::NoDisplay)
    }
}

/// A [`FakeProvider`] that names the desktop family it serves, as plain GTK does.
pub struct FamilyProvider {
    pub inner: FakeProvider,
    pub family: Family,
}

impl UiProviderFactory for FamilyProvider {
    fn id(&self) -> UiProviderId {
        self.inner.id()
    }
    fn platforms(&self) -> &'static [Platform] {
        self.inner.platforms()
    }
    fn priority(&self) -> u8 {
        self.inner.priority()
    }
    fn preferred_desktop_toolkit(&self) -> Option<Family> {
        Some(self.family)
    }
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        self.inner.probe(facts)
    }
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        self.inner.open(facts)
    }
}
