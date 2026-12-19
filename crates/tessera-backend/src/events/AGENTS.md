# crates/tessera-backend/src/events

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
What a session reports since the last drain: `BackendEvent`s, the bounded event queue with its overflow and resync rules, ordered intake for bridge events, and the pure state machines that follow drags, drops and picks.

## Key Files
| File | Description |
|---|---|
| `../events.rs` | `BackendEvent`, `DropTarget`, `SessionInvalidation`, `TrustWatch` |
| `queue.rs` | `EventQueue`, `Eviction`, `Slot`, `ResyncTracker`, `EVENT_QUEUE_LIMIT` (4096) |
| `gate.rs` | `EventGate`, `SequencedEvent`, `Intake`, `EventSequenceGap`: sequence-gap gating |
| `sink.rs` | `EventSink`, `SinkEvent`, `Lifecycle`: filtering queue between a producer thread and the session |
| `shell.rs` | `ShellEvent`: pure part of turning a window-manager notification into an event |
| `drag.rs` | `DragTracker`, `DragStep`, `HeldDrags` (drags the window system reports, for GNOME, KWin and Windows), frame-change helpers, hover-focus rules |
| `drop_hold.rs` | `DropHold`, `HeldDrop`: a drop held while the system tiler places the window |
| `pick.rs` | `PickDeadline`: when a click pick gives up |

## For AI Agents

### Working In This Directory
- The queue gives up exactly one event at the bound and reports the loss once as the `Slot::Lost` leading the next drain; do not change that without updating `tests/event_queue_contract.rs`.
- Keep state machines free of clocks, pointers and window systems: transitions are decided from what they are told.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend --test contract event_queue_contract event_loss_contract` and `cargo nextest run --locked -p tessera-backend --test port_behavior drag_state`

### Common Patterns
Generic over the event type (`EventQueue<E>`, `EventGate<E>`, `EventSink<E>`); eviction by named policy.

## Dependencies

### Internal
`tessera-core`; sibling modules of `tessera-backend`.

### External
`thiserror` (`gate.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
