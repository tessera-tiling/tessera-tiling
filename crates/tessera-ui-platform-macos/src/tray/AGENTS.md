# crates/tessera-ui-platform-macos/src/tray

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The macOS status item tray: which menu-bar image each tiling state shows and the `NSStatusItem` realization. `../tray.rs` selects `native` on macOS and `stub` elsewhere.

## Key Files
| File | Description |
|---|---|
| `icon.rs` | `StatusIcon`: menu-bar image per tiling state; pure data, no AppKit. |
| `native.rs` | The `NSStatusItem` realization bound to the main thread: `Owner`, `available`, `set_sink`, `set`, `remove`, `set_key_equivalent`. |
| `stub.rs` | Off macOS: the backend reports itself unavailable. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `native/` | Read-back probes for the live status item (see `native/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- `native.rs` is macOS-only; keep `stub.rs` signature-compatible with it.
- Menu order, groups, labels and accelerators come from the `tessera-ui` tray tree; do not decide them here.
- `native/inspect.rs` gives a harness the live status item (`status_item()`) and `is_tracking()`; the reads on the item live in `tessera_ui_test_support::macos::status_item`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-macos`. Main-thread AppKit tests of the status item live in `tessera-ui-macos` (Tier 4) and follow the macOS Accessibility rule of the root `AGENTS.md`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
