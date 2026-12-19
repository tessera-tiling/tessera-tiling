# crates/tessera-backend-macos/src/client/system

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Submodules of `SystemAxClient`: the `AXObserver` event producer and the interactive click-pick overlay.

## Key Files
| File | Description |
|---|---|
| `observer.rs` | `AXObserver` producers on a dedicated run loop; keeps its own warm-up and resync loop (a recorded deviation) |
| `observer/app.rs`, `observer/monitors.rs` | Per-application observer context; workspace notifications and mouse monitors |
| `attributes.rs` | Typed attribute reads and writes, the enumeration lock |
| `snapshot.rs` | Screens, applications, focus and the window snapshot |
| `ax.rs` | `AxClient` for `SystemAxClient` |
| `pick.rs` | Click-pick overlay |
| `tracking.rs` | `LastKnown` and `Settled` (last read state of each window while reads fail), `RetryBudget` (bounded observer attach retries) |

## For AI Agents

### Working In This Directory
- `AXObserver` and `CFRunLoop` sources run on the dedicated observation run loop.
- Do not call this code from a bare `cargo test`; Accessibility runs only in the signed smoke bundle.

### Testing Requirements
Mock-level coverage: `cargo nextest run --locked -p tessera-backend-macos --test macos_behavior`. Live: the `app.tesseratiling.Smoke` bundle under `lockf -k /tmp/tessera-mac-ax.lock`.

## Dependencies

### Internal
`../notification.rs`, `tessera-backend`.

### External
`objc2` family.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
