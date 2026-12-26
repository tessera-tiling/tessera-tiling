// SPDX-License-Identifier: Elastic-2.0
//! Wire contract shared by the Tessera application and the layout worker.
//!
//! The protocol is versioned independently of the application package so a
//! stale worker can be rejected instead of misinterpreting a request. The
//! DTO modules deny unknown fields (except the unit variants of the internally
//! tagged `LayoutOperation`/`LayoutChange`, see `request`): adding a field that
//! changes layout semantics requires a protocol version bump.
//!
//! This crate deliberately depends only on `serde`/`serde_json` and the `tessera-frame` codec; it knows
//! nothing about GTK, X11, QuickJS, or `tessera-core`.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]

pub mod frame;
pub mod request;
pub mod response;

/// Version of the request/response framing exchanged with the layout worker.
///
/// Bump when a field is removed, reinterpreted, or added as required; an
/// optional `#[serde(default)]` field is additive: a newer worker accepts an
/// older app's request, and a stale worker rejects the new key through
/// `deny_unknown_fields` with `InvalidRequest`, never silently. The worker
/// refuses requests with any other value and answers with the same version it
/// implements. Version 2 adds `describe` and the optional `extends` metadata,
/// and treats ratio-hook returns as state; version 3 drops the legacy
/// `main_pane_ratio` response field. Version 4 removes the ratio hook and unused change kinds;
/// deploy matching application and worker binaries. No version negotiation or
/// implicit downgrade is performed.
pub const PROTOCOL_VERSION: u16 = 4;
