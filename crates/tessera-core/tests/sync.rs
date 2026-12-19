// SPDX-License-Identifier: GPL-3.0-or-later
//! Configuration folder sync: key classification, snapshot manifest and three-way merge.
//!
//! One test binary; each submodule under `sync/` owns one subject.

#[path = "sync/classification.rs"]
mod classification;
#[path = "sync/merge.rs"]
mod merge;
#[path = "sync/snapshot.rs"]
mod snapshot;
