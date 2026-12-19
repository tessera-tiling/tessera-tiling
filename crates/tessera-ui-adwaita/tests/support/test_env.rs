// SPDX-License-Identifier: GPL-3.0-or-later
//! The live-test guard of the binaries that need both halves: the display profile and the
//! missing tool.

#[path = "env_profile.rs"]
mod profile;
#[path = "env_tools.rs"]
mod tools;
#[allow(unused_imports)]
pub use profile::*;
#[allow(unused_imports)]
pub use tools::*;
