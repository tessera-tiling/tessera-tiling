// SPDX-License-Identifier: GPL-3.0-or-later
#[allow(unused_imports)]
use tessera_app_test_support::harness as common;

#[path = "cli/cli_and_help_localization_contract.rs"]
mod cli_and_help_localization_contract;
#[path = "cli/cli_args.rs"]
mod cli_args;
#[path = "cli/cli_args_native.rs"]
mod cli_args_native;
#[path = "cli/cli_completions.rs"]
mod cli_completions;
#[path = "cli/cli_flags.rs"]
mod cli_flags;
#[path = "cli/cli_parity.rs"]
pub mod cli_parity;
#[path = "cli/cli_version.rs"]
mod cli_version;
#[cfg(unix)]
#[path = "cli/click_picker.rs"]
mod click_picker;
#[cfg(unix)]
#[path = "cli/debug_cli_orders.rs"]
mod debug_cli_orders;
#[path = "cli/layout_gate.rs"]
mod layout_gate;
#[path = "cli/layout_suggest.rs"]
mod layout_suggest;
#[path = "cli/profile_args.rs"]
mod profile_args;
#[path = "cli/session_args.rs"]
mod session_args;
