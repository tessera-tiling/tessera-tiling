// SPDX-License-Identifier: GPL-3.0-or-later
//! The support of the peer_factory binary: the modules it uses, each included once.

#[path = "base.rs"]
mod base;
#[allow(unused_imports)]
pub use base::*;

#[path = "test_env.rs"]
pub mod test_env;
