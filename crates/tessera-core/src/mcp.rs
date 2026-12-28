// SPDX-License-Identifier: GPL-3.0-or-later
//! Policy of the embedded MCP server as pure values: what an agent may do,
//! how fast, who gets a connection slot, and how a request ended. The
//! extension that serves MCP only speaks the protocol on top of these.

pub mod activity;

use std::collections::BTreeSet;
use std::time::Duration;

use serde::Serialize;

use crate::commands::CoreError;
use crate::layout::WindowId;

/// Whether a tool only reads or changes the desktop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolClass {
    Read,
    Mutate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    ReadOnly,
    Control,
}
/// Minimum idle time before a listener may evict an existing connection.
pub const IDLE_EVICTION_FLOOR: Duration = Duration::from_secs(30);

/// Whether `name` is on the allow-list. `None` allows every name; a list can
/// only narrow the mode, never widen it.
pub fn allows(allow: Option<&BTreeSet<String>>, name: &str) -> bool {
    allow.is_none_or(|names| names.contains(name))
}

/// Whether a tool of `class` and `name` may run under `mode` and `allow`.
pub fn permits(mode: Mode, allow: Option<&BTreeSet<String>>, class: ToolClass, name: &str) -> bool {
    allows(allow, name)
        && match mode {
            Mode::Control => true,
            Mode::ReadOnly => class == ToolClass::Read,
        }
}

/// Milliseconds on the caller's monotonic clock; the core never reads a clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Tick(pub u64);

/// Budgets of one connection. The listener-wide ceiling is `global_factor`
/// connections' worth, so one agent can never drain what the others need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RateLimits {
    /// Reads: burst, and refill per second (the same number).
    pub read_burst: usize,
    pub mutate_burst: usize,
    pub mutate_per_second: usize,
    pub global_factor: usize,
}

impl RateLimits {
    pub const STANDARD: Self = Self {
        read_burst: 30,
        mutate_burst: 10,
        mutate_per_second: 5,
        global_factor: 2,
    };

    /// The most a full listener queue can hold: the ceiling's whole burst.
    pub const fn queue_capacity(&self) -> usize {
        (self.read_burst + self.mutate_burst) * self.global_factor
    }
}

#[derive(Clone, Copy, Debug)]
struct Bucket {
    tokens: f64,
    burst: f64,
    per_second: f64,
    last: Tick,
}

impl Bucket {
    fn new(burst: f64, per_second: f64, now: Tick) -> Self {
        Self {
            tokens: burst,
            burst,
            per_second,
            last: now,
        }
    }

    fn take(&mut self, now: Tick) -> bool {
        let elapsed = now.0.saturating_sub(self.last.0) as f64 / 1000.0;
        self.last = now;
        self.tokens = (self.tokens + elapsed * self.per_second).min(self.burst);
        if self.tokens >= 1.0 {
            self.tokens -= 1.0;
            true
        } else {
            false
        }
    }
}

/// The read and mutation budgets of one connection, or of the whole listener.
#[derive(Clone, Copy, Debug)]
pub struct TokenBucket {
    read: Bucket,
    mutate: Bucket,
}

impl TokenBucket {
    /// A connection's own budget.
    pub fn new(limits: RateLimits, now: Tick) -> Self {
        Self::scaled(limits, 1, now)
    }

    /// The listener-wide ceiling.
    pub fn global(limits: RateLimits, now: Tick) -> Self {
        Self::scaled(limits, limits.global_factor, now)
    }

    fn scaled(limits: RateLimits, factor: usize, now: Tick) -> Self {
        let factor = factor as f64;
        let read = limits.read_burst as f64 * factor;
        Self {
            read: Bucket::new(read, read, now),
            mutate: Bucket::new(
                limits.mutate_burst as f64 * factor,
                limits.mutate_per_second as f64 * factor,
                now,
            ),
        }
    }

    /// One token of the class's bucket; false when it is empty.
    pub fn take(&mut self, now: Tick, class: ToolClass) -> bool {
        match class {
            ToolClass::Read => self.read.take(now),
            ToolClass::Mutate => self.mutate.take(now),
        }
    }
}

/// One admitted connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ConnId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Admit {
    /// A slot is free.
    Take,
    /// No slot: this connection yields to the newcomer.
    Evict(ConnId),
    /// No slot and nobody idle enough: the newcomer is refused.
    Refuse,
}

/// A full listener evicts its most idle connection only once it has been idle
/// at least `floor`, so a peer that just talked is never cut off.
pub fn admit(free_slots: usize, idlest: Option<(ConnId, Duration)>, floor: Duration) -> Admit {
    if free_slots > 0 {
        return Admit::Take;
    }
    match idlest {
        Some((id, idle)) if idle >= floor => Admit::Evict(id),
        _ => Admit::Refuse,
    }
}

/// How a request ended (delivered is not applied). `confirmed` only
/// when state was observed; `no_change` when already satisfied; `rejected`
/// before anything was attempted, or when the license ended while the request
/// waited; `unsupported` when the backend lacks the facet; `unconfirmed` when
/// the effect was delivered but never observed.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum Outcome {
    Confirmed {
        basis: Basis,
    },
    NoChange,
    Rejected {
        code: RejectCode,
        detail: Option<String>,
    },
    Unsupported {
        facet: String,
    },
    Unconfirmed {
        reason: UnconfirmedReason,
        /// The windows that kept another frame, for a divergence.
        #[serde(skip_serializing_if = "Vec::is_empty")]
        windows: Vec<WindowId>,
        /// What the change ran into, in the language of the session.
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<String>,
    },
}

/// Where a confirmation came from: only a backend snapshot confirms.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, strum::VariantArray)]
#[serde(rename_all = "snake_case")]
pub enum Basis {
    Backend,
}

impl Basis {
    /// Every basis, in declaration order.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, strum::VariantArray)]
#[serde(rename_all = "snake_case")]
pub enum UnconfirmedReason {
    Timeout,
    Divergence,
    ConnectionClosed,
}

impl UnconfirmedReason {
    /// Every reason, in declaration order.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, strum::VariantArray)]
#[serde(rename_all = "snake_case")]
pub enum RejectCode {
    PolicyDenied,
    RateLimited,
    ResyncRequired,
    InvalidArgument,
    UnknownWindow,
    UnknownOutput,
    NoActiveWindow,
    NoTiledWindows,
    NoWindowInDirection,
    InvalidMainPaneCount,
    EmptyConfiguredLayouts,
    InvalidResizeStep,
    InvalidScreenIndex,
    NoOutputs,
    WorkspaceTopologyUnavailable,
    InvalidWorkspace,
    Layout,
    /// The backend refused or failed the request; its text is not on the wire.
    BackendFailed,
    /// The daemon is shutting down, did not answer, or runs no extension for the
    /// command; nothing was attempted. Also the refusal of the license, where a
    /// change that already waited may have happened.
    Unavailable,
    /// The daemon's job queue is full; nothing was queued, so a later retry can
    /// still answer. The answer comes at once, never at the deadline.
    Busy,
}

impl RejectCode {
    /// Every reject code, in declaration order.
    pub const ALL: &'static [Self] = <Self as strum::VariantArray>::VARIANTS;
}

/// Exhaustive on purpose: a new [`CoreError`] variant breaks the build here.
pub fn reject_code(error: &CoreError) -> RejectCode {
    match error {
        CoreError::UnknownWindow(_) => RejectCode::UnknownWindow,
        CoreError::UnknownOutput(_) => RejectCode::UnknownOutput,
        CoreError::NoActiveWindow => RejectCode::NoActiveWindow,
        CoreError::NoTiledWindows => RejectCode::NoTiledWindows,
        CoreError::NoWindowInDirection(_) => RejectCode::NoWindowInDirection,
        CoreError::InvalidMainPaneCount => RejectCode::InvalidMainPaneCount,
        CoreError::EmptyConfiguredLayouts => RejectCode::EmptyConfiguredLayouts,
        CoreError::InvalidResizeStep => RejectCode::InvalidResizeStep,
        CoreError::InvalidScreenIndex(_) => RejectCode::InvalidScreenIndex,
        CoreError::NoOutputs => RejectCode::NoOutputs,
        CoreError::WorkspaceTopologyUnavailable | CoreError::OutputWithoutWorkspaces(_) => {
            RejectCode::WorkspaceTopologyUnavailable
        }
        CoreError::InvalidWorkspace(_) => RejectCode::InvalidWorkspace,
        CoreError::UnknownPreset | CoreError::InvalidPresetName => RejectCode::InvalidArgument,
        CoreError::Unhandled => RejectCode::Unavailable,
        CoreError::Layout(_) | CoreError::ExchangeRefused(_) => RejectCode::Layout,
    }
}
