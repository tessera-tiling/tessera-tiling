// SPDX-License-Identifier: GPL-3.0-or-later
//! Faults, limits and paging shared by the compositor-extension bridges.
//!
//! The compositor script and the shell extension fail in the same ways and bound their reads
//! the same way, so one definition serves both adapters (the serde wire types are in
//! the same crate).

use tessera_backend::EventSequenceGap;
pub use tessera_backend::limits::{MAX_FRAME_BYTES, MAX_SNAPSHOT_PAGES, MAX_WINDOWS_PER_PAGE};
use tessera_backend::{BackendError, BackendOperation, Facet, OperationSet};

/// The faults both bridges raise with the same fields and the same message. Each adapter's own
/// error embeds it as `Fault`, next to what only that adapter can fail with.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum IpcFault {
    #[error("protocol version mismatch: found {found}, expected {expected}")]
    IncompatibleVersion { found: u32, expected: u32 },
    #[error("frame size {bytes} exceeds limit of {limit} bytes")]
    FrameTooLarge { bytes: usize, limit: usize },
    #[error("window inventory page count {count} exceeds limit of {limit} windows")]
    PageTooLarge { count: usize, limit: usize },
    #[error("window inventory announces {count} pages, more than the limit of {limit}")]
    TooManyPages { count: usize, limit: usize },
    #[error("stale epoch: command epoch {command_epoch} does not match active {active_epoch}")]
    StaleEpoch {
        command_epoch: u64,
        active_epoch: u64,
    },
    #[error("event sequence gap detected: expected {expected_seq}, observed {observed_seq}")]
    SequenceGap {
        expected_seq: u64,
        observed_seq: u64,
    },
    #[error("extension IPC disconnected or absent")]
    Disconnected,
    #[error("resnapshot required before mutation: sequence gap or invalidation occurred")]
    ResnapshotRequired,
    #[error("serialization error: {0}")]
    Serialization(String),
}

impl From<EventSequenceGap> for IpcFault {
    fn from(gap: EventSequenceGap) -> Self {
        Self::SequenceGap {
            expected_seq: gap.expected_seq,
            observed_seq: gap.observed_seq,
        }
    }
}

/// A transport without adapter-specific diagnostics uses the bridge identity.
impl From<IpcFault> for BackendError {
    fn from(fault: IpcFault) -> Self {
        crate::fault_error("bridge", fault, || Self::UnavailableBackend {
            id: tessera_backend::BackendSlug::new("bridge"),
            reason: tessera_backend::UnavailableReason::DisplayConnectionFailed,
        })
    }
}

/// The facets both bridges serve through `BridgeSessionDriver`:
/// the facets of every shared command except the decoration one, which only some bridges serve.
const BRIDGE_FACETS: [Facet; 11] = [
    Facet::GeometryRequest,
    Facet::WindowMinimize,
    Facet::WindowFullscreen,
    Facet::WindowMaximize,
    Facet::WindowFocusRead,
    Facet::WindowFocusRequest,
    Facet::WorkspaceActivation,
    Facet::WindowWorkspaceMove,
    Facet::WindowSticky,
    Facet::OutputEnumeration,
    Facet::OutputGeometry,
];

/// What the compositor-extension bridges implement, derived from the facets both bridges serve and the output
/// watch their event stream carries. A peer announces a subset of it.
pub const BRIDGE_OPERATIONS: OperationSet =
    OperationSet::serving(&BRIDGE_FACETS).with(BackendOperation::OutputObserve);

/// The payload-free identity of a command variant supported by compositor-extension bridges:
/// what the bridge announces, by wire name.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, strum::EnumCount)]
pub enum CommandKind {
    RequestSnapshotPage,
    MoveResizeWindow,
    SetWindowState,
    FocusWindow,
    ActivateWorkspace,
    MoveWindowToWorkspace,
    SetWindowDecoration,
}

impl CommandKind {
    pub const ALL: [Self; <Self as strum::EnumCount>::COUNT] = [
        Self::RequestSnapshotPage,
        Self::MoveResizeWindow,
        Self::SetWindowState,
        Self::FocusWindow,
        Self::ActivateWorkspace,
        Self::MoveWindowToWorkspace,
        Self::SetWindowDecoration,
    ];

    /// The `op` tag of the command on the wire.
    pub const fn wire_name(self) -> &'static str {
        match self {
            Self::RequestSnapshotPage => "request_snapshot_page",
            Self::MoveResizeWindow => "move_resize_window",
            Self::SetWindowState => "set_window_state",
            Self::FocusWindow => "focus_window",
            Self::ActivateWorkspace => "activate_workspace",
            Self::MoveWindowToWorkspace => "move_window_to_workspace",
            Self::SetWindowDecoration => "set_window_decoration",
        }
    }

    /// The canonical operations an announced command provides: a snapshot page carries every
    /// read this adapter serves, a move/resize the two placement operations, and each state
    /// command the operations it reads back (`set_window_state` carries sticky, maximize,
    /// unmaximize, minimize and fullscreen; `set_window_decoration` the decoration read and set).
    pub const fn operations(self) -> &'static [BackendOperation] {
        use BackendOperation as Op;
        match self {
            Self::RequestSnapshotPage => &[
                Op::WindowEnumerate,
                Op::WindowObserve,
                Op::WindowGeometryRead,
                Op::WindowFocusRead,
                Op::OutputEnumerate,
                Op::OutputGeometryRead,
                Op::OutputObserve,
            ],
            Self::MoveResizeWindow => &[Op::WindowMove, Op::WindowResize],
            Self::SetWindowState => &[
                Op::WindowSticky,
                Op::WindowMaximize,
                Op::WindowUnmaximize,
                Op::WindowMinimize,
                Op::WindowFullscreen,
            ],
            Self::FocusWindow => &[Op::WindowFocusRequest],
            Self::ActivateWorkspace => &[Op::WorkspaceActivate],
            Self::MoveWindowToWorkspace => &[Op::WindowWorkspaceMove],
            Self::SetWindowDecoration => &[Op::DecorationRead, Op::DecorationSet],
        }
    }

    /// Resolves a command kind by its wire name.
    pub fn from_wire_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.wire_name() == name)
    }
}

/// One page of a paged read, with the header every bridge validates.
#[derive(Clone, Debug)]
pub struct Page<P> {
    pub epoch: u64,
    pub page_index: usize,
    pub total_pages: usize,
    pub window_count: usize,
    pub payload: P,
}

/// Walks every page of a read: page `i` must answer for `epoch` and index, hold at most
/// [`MAX_WINDOWS_PER_PAGE`] windows, and announce at most [`MAX_SNAPSHOT_PAGES`] pages. The peer
/// picks `total_pages`, so the walk bounds itself; `fetch` bounds it in time.
pub fn read_pages<P, E: From<IpcFault>>(
    epoch: u64,
    mut fetch: impl FnMut(usize) -> Result<Page<P>, E>,
) -> Result<Vec<P>, E> {
    let mut pages = Vec::new();
    let mut total_pages = 1;
    while pages.len() < total_pages {
        let index = pages.len();
        let page = fetch(index)?;
        if page.epoch != epoch {
            return Err(IpcFault::StaleEpoch {
                command_epoch: page.epoch,
                active_epoch: epoch,
            }
            .into());
        }
        if page.page_index != index {
            return Err(IpcFault::Serialization(format!(
                "expected page {index}, got page {}",
                page.page_index
            ))
            .into());
        }
        if page.window_count > MAX_WINDOWS_PER_PAGE {
            return Err(IpcFault::PageTooLarge {
                count: page.window_count,
                limit: MAX_WINDOWS_PER_PAGE,
            }
            .into());
        }
        total_pages = page.total_pages.max(1);
        if total_pages > MAX_SNAPSHOT_PAGES {
            return Err(IpcFault::TooManyPages {
                count: total_pages,
                limit: MAX_SNAPSHOT_PAGES,
            }
            .into());
        }
        pages.push(page.payload);
    }
    Ok(pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shared_fault_keeps_its_message() {
        let faults = [
            (
                IpcFault::IncompatibleVersion {
                    found: 2,
                    expected: 1,
                },
                "protocol version mismatch: found 2, expected 1",
            ),
            (
                IpcFault::FrameTooLarge { bytes: 9, limit: 8 },
                "frame size 9 exceeds limit of 8 bytes",
            ),
            (
                IpcFault::PageTooLarge {
                    count: 257,
                    limit: 256,
                },
                "window inventory page count 257 exceeds limit of 256 windows",
            ),
            (
                IpcFault::TooManyPages {
                    count: 2000,
                    limit: 1024,
                },
                "window inventory announces 2000 pages, more than the limit of 1024",
            ),
            (
                IpcFault::StaleEpoch {
                    command_epoch: 1,
                    active_epoch: 2,
                },
                "stale epoch: command epoch 1 does not match active 2",
            ),
            (
                IpcFault::SequenceGap {
                    expected_seq: 4,
                    observed_seq: 6,
                },
                "event sequence gap detected: expected 4, observed 6",
            ),
            (
                IpcFault::Disconnected,
                "extension IPC disconnected or absent",
            ),
            (
                IpcFault::ResnapshotRequired,
                "resnapshot required before mutation: sequence gap or invalidation occurred",
            ),
            (
                IpcFault::Serialization("bad".to_owned()),
                "serialization error: bad",
            ),
        ];
        for (fault, message) in faults {
            assert_eq!(fault.to_string(), message);
        }
    }

    #[test]
    fn bridge_fault_classes() {
        use IpcFault::*;
        use tessera_backend::{Classify, ErrorClass};
        let mut mismatches = Vec::new();
        for (fault, expected) in [
            (Disconnected, ErrorClass::Fatal),
            (
                StaleEpoch {
                    command_epoch: 1,
                    active_epoch: 2,
                },
                ErrorClass::Transient,
            ),
            (
                SequenceGap {
                    expected_seq: 1,
                    observed_seq: 3,
                },
                ErrorClass::Transient,
            ),
            (ResnapshotRequired, ErrorClass::Transient),
            (
                IncompatibleVersion {
                    found: 1,
                    expected: 2,
                },
                ErrorClass::Permanent,
            ),
            (FrameTooLarge { bytes: 2, limit: 1 }, ErrorClass::Permanent),
            (PageTooLarge { count: 2, limit: 1 }, ErrorClass::Permanent),
            (TooManyPages { count: 2, limit: 1 }, ErrorClass::Permanent),
            (Serialization("invalid".into()), ErrorClass::Permanent),
        ] {
            let error = BackendError::from(fault.clone());
            if error.class() != expected {
                mismatches.push((fault, error));
            } else if expected == ErrorClass::Fatal {
                assert!(matches!(error, BackendError::UnavailableBackend { .. }));
            } else if expected == ErrorClass::Permanent {
                assert!(matches!(error, BackendError::Malformed { .. }));
            }
        }
        assert!(mismatches.is_empty(), "{mismatches:?}");
    }

    #[test]
    fn command_kind_wire_names_and_operations() {
        for kind in CommandKind::ALL {
            assert_eq!(CommandKind::from_wire_name(kind.wire_name()), Some(kind));
            assert!(!kind.operations().is_empty());
        }
        assert_eq!(CommandKind::from_wire_name("unknown"), None);
    }

    #[test]
    fn read_pages_bounds_the_walk() {
        let page = |epoch, page_index, total_pages, window_count| {
            Ok::<_, IpcFault>(Page {
                epoch,
                page_index,
                total_pages,
                window_count,
                payload: page_index,
            })
        };
        assert_eq!(read_pages(1, |i| page(1, i, 3, 0)).unwrap(), vec![0, 1, 2]);
        assert!(matches!(
            read_pages(1, |i| page(2, i, 1, 0)),
            Err(IpcFault::StaleEpoch { .. })
        ));
        assert!(matches!(
            read_pages(1, |i| page(1, i + 1, 2, 0)),
            Err(IpcFault::Serialization(_))
        ));
        assert!(matches!(
            read_pages(1, |i| page(1, i, 1, MAX_WINDOWS_PER_PAGE + 1)),
            Err(IpcFault::PageTooLarge { .. })
        ));
        assert!(matches!(
            read_pages(1, |i| page(1, i, MAX_SNAPSHOT_PAGES + 1, 0)),
            Err(IpcFault::TooManyPages { .. })
        ));
    }
}
