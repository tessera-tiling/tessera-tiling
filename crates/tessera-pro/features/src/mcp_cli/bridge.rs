// SPDX-License-Identifier: Elastic-2.0
//! The stdio bridge of `tessera mcp` over the daemon's Unix socket.
//!
//! Headless like the other subcommands: it never starts GTK. It refuses before
//! touching the socket without Pro or when MCP is off, and says so in the
//! user's language.

use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use crate::access::{FeatureAccess, ProFeature};
use tessera_config::{ConfigOverrides, load_native_config};
use tessera_control::Request;
use tessera_i18n::Localizer;
use tessera_mcp::bridge::{self, BridgeError, Trust};
use tessera_mcp::ipc;

use tessera_app::{AppError, LicensePort, message_ids};

/// How often, and for how long, the bridge tries a socket the daemon has not
/// bound yet: it binds the listener a few ticks after a licence reload.
const CONNECT_RETRY: Duration = Duration::from_millis(100);
const CONNECT_PATIENCE: Duration = Duration::from_secs(2);

/// Runs the bridge over the process's stdin and stdout.
pub fn run(
    platform: Option<tessera_ui::Platform>,
    license: &dyn LicensePort,
) -> Result<(), AppError> {
    let endpoint = ipc::endpoint().map_err(|error| {
        AppError::with_detail(message_ids::MCP_DAEMON_NOT_RUNNING, error.to_string())
    })?;
    let dirs = tessera_app::platform::dirs()?;
    run_with(
        || dirs.config_file(),
        &endpoint,
        license,
        || license.access(platform),
        || {
            tessera_app::platform::send_control_request(Request::Local(
                tessera_control::LocalRequest::ReloadAccess,
            ))
            .is_ok()
        },
        &tessera_app::resolve_locale_from_env().localizer(),
        std::io::stdin(),
        std::io::stdout(),
    )
}

/// The same with explicit inputs: the order is "Pro?", "enabled?", then `reload`
/// asks the daemon to read the licence again, says whether one answered, and the bridge waits for
/// its socket.
/// An agent starts this program, so it never asks to unlock the credential store. Where it may
/// not look at the seat, the daemon decides alone: it listens only while Pro is active, so one that
/// answers without a socket means "no Pro".
/// Whether the session is supported is not asked: an agent application may start
/// the bridge without the variables that tell, and a daemon that listens answered it.
/// A connection the daemon closed is opened again in the same order, and a refusal
/// then reaches the agent worded by `localizer`.
#[allow(clippy::too_many_arguments)] // the test seam: each input is a distinct port
pub fn run_with(
    native_config: impl Fn() -> std::path::PathBuf,
    socket: &Path,
    license: &dyn LicensePort,
    access: impl Fn() -> Result<tessera_app::LicenseState, AppError>,
    mut reload: impl FnMut() -> bool,
    localizer: &Localizer,
    input: impl Read + Send + 'static,
    output: impl Write,
) -> Result<(), AppError> {
    let mut open = || {
        let state = access()?;
        let allowed = license.require(&state, ProFeature::Mcp.feature());
        if !FeatureAccess::read(&state).seat_unread() {
            allowed.clone()?;
        }
        let selection = load_native_config(&native_config(), &ConfigOverrides::default())
            .map_err(|error| AppError::config_error(&error))?;
        if !selection.config.mcp_enabled() {
            return Err(AppError::new(message_ids::MCP_DISABLED));
        }
        let running = reload();
        let deadline = Instant::now() + CONNECT_PATIENCE;
        loop {
            match bridge::connect(socket, Trust::own()) {
                Err(BridgeError::DaemonNotRunning(_)) if Instant::now() < deadline => {
                    std::thread::sleep(CONNECT_RETRY);
                }
                Err(BridgeError::DaemonNotRunning(_)) if running && allowed.is_err() => {
                    break Err(allowed.unwrap_err());
                }
                Err(error) => break Err(failure(error)),
                Ok(daemon) => break Ok(daemon),
            }
        }
    };
    let runtime = bridge::runtime().map_err(|error| failure(error.into()))?;
    let _entered = runtime.enter();
    let daemon = open()?;
    let reopen = || open().map_err(|error| error.render(localizer));
    runtime
        .block_on(bridge::relay(daemon, reopen, input, output))
        .map_err(failure)
}

fn failure(error: BridgeError) -> AppError {
    match error {
        BridgeError::DaemonNotRunning(path) => AppError::with_detail(
            message_ids::MCP_DAEMON_NOT_RUNNING,
            path.display().to_string(),
        ),
        BridgeError::ClosedWithoutReply => AppError::new(message_ids::MCP_DAEMON_CLOSED),
        BridgeError::Untrusted(error) => {
            AppError::with_detail(message_ids::MCP_DAEMON_UNTRUSTED, error.to_string())
        }
        BridgeError::Io(error) => {
            AppError::with_detail(message_ids::MCP_DAEMON_NOT_RUNNING, error.to_string())
        }
    }
}
