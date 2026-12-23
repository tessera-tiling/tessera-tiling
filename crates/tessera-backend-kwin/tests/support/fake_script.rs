// SPDX-License-Identifier: GPL-3.0-or-later
//! The KWin script bus harness of `tessera_backend_kwin::fake_script`, gated on the bus profile.
//! Included with `#[path]` by every binary that needs a bus; it expects `test_env` and `origin`
//! at the crate root.

#![allow(dead_code, reason = "each test binary uses its own part")]

use std::sync::Arc;

use tessera_backend_kwin::error::KWinIpcError;
pub use tessera_backend_kwin::fake_script::*;
use tessera_backend_kwin::{KWinIpcClient, Timeouts};

/// `true` under a profile whose private session bus these tests may claim a name on; elsewhere
/// the test prints `UNRUN` and returns.
pub fn on_bus() -> bool {
    let test = env!("CARGO_CRATE_NAME");
    if !crate::test_env::require_profile(test, &["all", "dbus"]) {
        return false;
    }
    crate::test_env::private_session_bus(test);
    true
}

/// Ends a test whose bus name belongs to somebody else as one that did not run.
fn unrun(Occupied(name): Occupied) -> ! {
    crate::test_env::exit_unrun("KWin", "private D-Bus", &format!("{name} already taken"))
}

/// The daemon side of the fake, on this test's private bus.
pub fn claim_bus(
    serve: impl FnOnce(zbus::connection::Builder<'static>) -> Result<zbus::Connection, KWinIpcError>,
) -> OnBus {
    tessera_backend_kwin::fake_script::claim_bus(serve).unwrap_or_else(|taken| unrun(taken))
}

/// The script side of the fake: a connection that owns `org.kde.KWin`.
pub fn connect_script() -> Script {
    Script::connect().unwrap_or_else(|taken| unrun(taken))
}

pub fn serve_on_bus(
    serve: impl Fn(zbus::connection::Builder<'static>) -> Result<zbus::Connection, KWinIpcError>,
) -> Option<OnBus> {
    on_bus().then(|| claim_bus(serve))
}

/// The daemon side: a client whose script endpoint is served on the bus.
pub struct Daemon {
    pub client: Arc<KWinIpcClient>,
    _bus: OnBus,
}

impl Daemon {
    /// A daemon whose peer gate is the protocol fixture: the protocol contracts below
    /// exercise the session, not the identity proof, which has its own tests.
    pub fn start(timeouts: Timeouts) -> Option<Self> {
        let client = Arc::new(KWinIpcClient::with_origin(
            timeouts,
            Arc::new(crate::origin::AdmitOwnerOrigin),
        ));
        let bus = serve_on_bus(|builder| client.serve(builder))?;
        Some(Self { client, _bus: bus })
    }

    pub fn start_with_clock(
        timeouts: Timeouts,
        clock: Arc<dyn tessera_backend::operation::Clock>,
    ) -> Option<Self> {
        let client = Arc::new(KWinIpcClient::with_origin_and_clock(
            timeouts,
            Arc::new(crate::origin::AdmitOwnerOrigin),
            clock,
        ));
        let bus = serve_on_bus(|builder| client.serve(builder))?;
        Some(Self { client, _bus: bus })
    }

    /// A daemon whose peer gate is the production one: nothing proves the compositor's
    /// executable identity, so every caller is refused.
    pub fn start_unverifiable(timeouts: Timeouts) -> Option<Self> {
        let client = Arc::new(KWinIpcClient::with_timeouts(timeouts));
        let bus = serve_on_bus(|builder| client.serve(builder))?;
        Some(Self { client, _bus: bus })
    }
}
