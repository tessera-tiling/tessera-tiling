# crates/tessera-backend-macos/src/client/system

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Submodules of `SystemAxClient`: the `AXObserver` event producer and the interactive click-pick overlay.

## Key Files
| File | Description |
|---|---|
| `observer.rs` | `AXObserver` producers on a dedicated run loop; keeps its own warm-up and resync loop (a recorded deviation) |
| `observer/app.rs`, `observer/attach.rs`, `observer/monitors.rs` | Per-application observer context; which applications are observed, asked off the observer thread before an attach; workspace notifications and mouse monitors |
| `reads.rs` | The reads of one application among many: concurrent, with a time limit and a backoff each (known deviation: this retry rule belongs in `tessera-backend`) |
| `attributes.rs` | Typed attribute reads and writes, the enumeration lock |
| `snapshot.rs` | Screens, applications, focus and the window snapshot |
| `ax.rs` | `AxClient` for `SystemAxClient` |
| `pick.rs` | Click-pick overlay |
| `tracking.rs` | `LastKnown` and `Settled` (last read state of each window while reads fail), `RetryBudget` (observer attach retries, spaced by the core backoff); known deviation: these rules belong in `tessera-backend` |
| `apps.rs` | Which running apps the client reads; behind `test-doubles`, `OwnedApps`: the app instances a test launched, the only ones such a client reads and resizes |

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
