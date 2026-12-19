# crates/tessera-ui-macos/src/preferences/permission

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The Accessibility (macOS TCC) permission model and the page that explains it.

## Key Files
| File | Description |
|---|---|
| `../permission.rs` | Module root: the one OS call for trust, and the core's page state beside it. |
| `view.rs` | The permissions page realized from `PermissionPageState::tree`. |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. The Accessibility prompt is the user's choice: never trigger it from tests outside the `app.tesseratiling.Smoke` bundle. A test of the permission flow keeps the real probe; others use `common::grant`.

### Testing Requirements
Native cases `tests/permission/permission_page.rs` and `tests/a11y/permission_*.rs` via `native_views`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-platform-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`, `objc2-application-services`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
