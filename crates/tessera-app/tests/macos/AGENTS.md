# crates/tessera-app/tests/macos

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
macOS session tests over the mock Accessibility client (`MockAxClient`, in `src/harness/unix/macos_ax.rs` of `tessera-app-test-support`). Included by `tests/macos.rs`.

## Key Files
| File | Description |
|---|---|
| `macos_*.rs` | About facts without AX reads, margins and mouse, monitor hotplug, permission grant, rule save, unreadable windows. |
| `windows_changed_notifies_ui.rs` | Window-change notification to the UI. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test macos`. Real Accessibility runs only through the `app.tesseratiling.Smoke` bundle (root `AGENTS.md`).

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
