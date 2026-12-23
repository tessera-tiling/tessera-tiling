// SPDX-License-Identifier: Elastic-2.0
//! `CustomLayoutService` against the real sidecar: contracts, concurrency,
//! limits and recovery.
//!
//! One binary for the area; the shared fixtures are included by path so that
//! each binary compiles only the helpers it uses.

#[path = "../support/builders.rs"]
mod builders;
#[path = "../support/request.rs"]
mod request;
#[path = "../support/service.rs"]
mod service;

mod concurrency;
mod contract_parity;
mod custom_layout;
mod custom_layout_extended;
mod exit_and_circuit;
mod gc;
mod limits;
mod protocol_channel;
mod runtime_contract;
mod stderr;
