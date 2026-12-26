// SPDX-License-Identifier: Elastic-2.0
//! `tessera` — the official build: the core with the Pro extension.

use std::process::ExitCode;

fn main() -> ExitCode {
    tessera_app::platform::use_session_folders();
    tessera_pro::mcp::install_runtime_dir();
    tessera_pro::use_platform_credential_store();
    tessera_app::run(tessera_pro::extensions())
}
