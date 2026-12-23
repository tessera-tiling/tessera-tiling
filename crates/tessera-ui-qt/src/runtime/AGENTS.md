# crates/tessera-ui-qt/src/runtime

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of `QtRuntime` (`../runtime.rs`).

## Key Files
| File | Description |
|---|---|
| `preferences.rs` | Loads the QML of the Preferences window, keeps the window and follows the scheme, accent, language and session |
| `services.rs` | Timers, wake-ups, HUD, tray, notifications and clipboard for the application |

## For AI Agents

### Working In This Directory
Keep `unsafe` out; it lives only in `../platform/shim.rs`.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test runtime`.

## Dependencies

### Internal
`tessera-ui`, `tessera-i18n`, `../platform/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
