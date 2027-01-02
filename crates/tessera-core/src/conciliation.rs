// SPDX-License-Identifier: GPL-3.0-or-later
//! Correcting conciliation of Tessera's orders with the observed windows.
//!
//! Tessera orders a frame, an iconify, or a workspace move. The window manager
//! answers through the next observation and, for frames, through a settle
//! outcome. The conciliator decides every request: the first send and each
//! retry come out as a [`Correction`], bounded by a [`RetryPolicy`]. Every
//! order ends satisfied by the observation, explained by an outcome, or
//! reported as a [`Divergence`].
//!
//! The retry budget is per order, not per tick. It refills only when a
//! divergence arrives after the order stayed satisfied (or explained) for at
//! least [`RetryPolicy::settle_timeout`]; a divergence before that spends the
//! same budget. So a client that snaps a window back right after it was put in
//! place costs at most `max_attempts` requests, however long it keeps doing so,
//! and a window the user drags away every few seconds is corrected each time.
//! The refill is decided at the next divergence, not on satisfied ticks, so
//! sparse ticks (an idle loop) lose nothing. With `max_attempts == 0` the
//! conciliator never sends: it only reports. Every order issued, and every
//! refill of a spent budget, takes a new generation from one counter
//! ([`LayoutConciliator::generation`]), so a caller can tell that an order it
//! saw given up has been given another chance, even a reissue of the same
//! value.
//!
//! It corrects what Tessera ordered and adopts what the user did. A window
//! without an order is never touched, and a satisfied iconify or workspace
//! order is dropped, so a later change by the user stands. Only those two
//! orders give up: when the budget of one is spent it stays reported until the
//! observation fails it differently, say the user moved the window to yet
//! another workspace, and then it is dropped without a report. A frame order
//! is the layout, so it stays in the ledger: exhausted, it is reported without
//! requests for a cooldown ([`REARM_FLOOR`], doubling per give-up, capped at
//! 30 s), and then it gets a fresh budget; it also refills when it stays steady,
//! and the plan may change it.
//!
//! Time comes in as a value (`now`); this module never reads a clock.

mod conciliator;
mod frame_ledger;
mod gate;
mod ledger;
mod order;
mod report;
mod settle;
mod verdict;

pub use conciliator::LayoutConciliator;
pub use frame_ledger::MeasurementPurpose;
pub use order::{ObservedWindow, Order, StateOrder};
pub use report::{
    Correction, Divergence, DivergenceKind, GiveUp, GiveUpAction, OrderView, OrderWait,
    Reconciliation,
};
pub use settle::{REARM_FLOOR, RetryPolicy, SettleOutcome, SettleStatus};
pub use verdict::{
    CEILING_PROBE_MIN_SHORTFALL, CeilingWitness, FloorJudgement, FloorWitness, Verdict,
};
