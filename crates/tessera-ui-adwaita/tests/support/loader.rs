// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the loader binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

#[path = "env_skip.rs"]
pub mod test_env;
