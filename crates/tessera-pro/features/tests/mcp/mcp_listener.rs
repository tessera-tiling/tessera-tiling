// SPDX-License-Identifier: Elastic-2.0
//! The MCP listener's lifecycle and its wire behavior over the real local
//! socket, display-free: no GTK, no backend.
// unix-only: the listener is a Unix socket and exists only on Unix.
#![cfg(unix)]
use crate::mcp_wire;
use tessera_app_test_support::harness as common;

mod connections;
mod lifecycle;
mod pro;
mod queue;
mod rate_limit;

use std::time::Duration;

/// The clock the burst test reads: frozen, so no bucket refills mid-burst.
static NOW: std::sync::LazyLock<tokio::time::Instant> =
    std::sync::LazyLock::new(tokio::time::Instant::now);

fn frozen_clock() -> tokio::time::Instant {
    *NOW
}

/// A clock that advances one millisecond per read: activity stamps are ordered
/// without waiting real time.
fn ticking_clock() -> tokio::time::Instant {
    static TICKS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    *NOW + Duration::from_millis(TICKS.fetch_add(1, std::sync::atomic::Ordering::SeqCst))
}

fn en() -> tessera_i18n::Localizer {
    tessera_i18n::Localizer::with_locale("en")
}

fn config(text: &str) -> tessera_config::AppConfig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yml");
    std::fs::write(&path, text).unwrap();
    tessera_config::load_config(&path).unwrap().0
}
