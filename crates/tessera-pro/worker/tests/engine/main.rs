// SPDX-License-Identifier: Elastic-2.0
//! The QuickJS engine: evaluation, limits, timeouts and error recovery.
//!
//! One binary for the area; the shared fixtures are included by path so that
//! each binary compiles only the helpers it uses.

#[path = "../support/builders.rs"]
mod builders;
#[path = "../support/request.rs"]
mod request;

mod boundaries;
mod error_recovery;
mod evaluation;
mod memory;
mod sandbox_contract;
mod timeout;
