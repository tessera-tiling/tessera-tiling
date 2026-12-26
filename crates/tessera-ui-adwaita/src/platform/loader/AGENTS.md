# crates/tessera-ui-adwaita/src/platform/loader

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The one module of this crate with `unsafe` code: it opens libadwaita with `dlopen` and calls its functions through resolved pointers. `loader.rs` (the parent file) declares `AdwLibrary`, `LibraryLoader`, `SystemLoader`, `LoadError` and `VersionError`, and re-exports the `AddFunction` signature list of `adw.rs`.

## Key Files
| File | Description |
|---|---|
| `adw.rs` | `Adw` wrapper and the typed calls through the loaded library. |
| `plan.rs` | Where libadwaita is searched (fixed system directories, multiarch name) and how a path is loaded. |
| `privilege.rs` | File-trust check of the library path using `tessera_ui::trust`; opens the file once and returns a verified descriptor. |
| `tests.rs` | Loader tests, including that `init` registers `GSignalGroup`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `adw/` | Typed calls per libadwaita area: dialogs, style, toasts (see `adw/AGENTS.md`) |

## For AI Agents

### Working In This Directory
`#![allow(unsafe_code)]` is permitted only in `loader.rs` and below. Every `unsafe` block needs a safety comment naming the signature it relies on. The privilege comes from `UiSessionFacts::trust`; do not read it here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --lib platform::loader`, and `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test loader --run-ignored only --test-threads 1` for the live loader tests.

## Dependencies

### Internal
`tessera-ui::trust`, `crate::error::NativeError`.

### External
`libloading`, `libc`, `gtk4`, `glib`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
