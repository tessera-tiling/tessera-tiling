# crates/tessera-ui-adwaita/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The crate sources. `lib.rs` declares the modules (the crate compiles to nothing off Linux and denies `unsafe` at the root). `provider.rs` holds `AdwProvider` and `AdwLook`, `runtime.rs` starts libadwaita, `platform.rs` probes the library; `peers.rs` and `profile.rs` realize the neutral node tree with libadwaita rows; `platform/` is the only place that reaches native code; `preferences/` holds the window chrome and the dialog, group and page wrappers; `error/` maps FFI failures to `UiUnavailableReason`.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Public modules and the `AdwProfile`, `AdwProvider`, `AdwLook`, `look` re-exports; crate-level `#![deny(unsafe_code)]` and `#![cfg(target_os = "linux")]`. |
| `provider.rs` | `AdwProvider`, `AdwLook`, `look`, `session_library_from`: provider entry and fallback reporting; tests in `provider/tests.rs`. |
| `runtime.rs` | `start`: `adw_init` and the colour scheme it follows; tests in `runtime/tests.rs`. |
| `peers.rs` | `AdwFactory`: one libadwaita peer per node (`AdwSwitchRow`, `AdwComboRow`, `AdwSpinRow`, `AdwEntryRow`, `AdwActionRow`, `AdwToast`). `peers/window.rs`, `peers/row.rs`, `peers/content.rs` realize the window-level, row and inline kinds; `peers/control.rs` (`AdwControl`), `peers/toast.rs` (`AdwToastPeer`), `peers/layout.rs` (row layout), `peers/style.rs` (CSS overrides); tests in `peers/tests.rs`. |
| `profile.rs` | `AdwProfile`: the GObject type name that realizes each kind of node. |
| `error.rs` | `NativeError`: libadwaita call failures that carry no library text. |
| `hud.rs` | Declares the HUD look check; the HUD itself is the GTK one. |
| `platform.rs` | `probe_with`, `toolkit_with`, `library_path`, `DEFAULT_LIBRARY`, `LIBRARY_PATH_VARIABLE`; declares `color_scheme`, `requirements`, `loader`; tests in `platform/tests.rs`. |
| `preferences.rs` | `page`, `group_frame`, `AdwDialogs`, `AdwPage`: the frames and dialogs of the look; declares `chrome`, `style`, `widgets`. |
| `test_support.rs` | `#[cfg(test)]` shim: binds the hooks of `tessera-ui-linux-test-support::adwaita` (`TESSERA_EXPECT_LIBADWAITA`) to this copy of the crate for the unit tests. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `peers/` | Window, row, content, control, layout, style and toast peers (see `peers/AGENTS.md`) |
| `provider/`, `runtime/` | One `tests.rs` each, for `provider.rs` and `runtime.rs` |
| `error/` | `reason.rs`: the `UiUnavailableReason::Provider` cause ids (see `error/AGENTS.md`) |
| `hud/` | HUD look test (see `hud/AGENTS.md`) |
| `platform/` | Run-time loader, ABI contract and colour scheme (see `platform/AGENTS.md`) |
| `preferences/` | Window chrome, palette and widget wrappers (see `preferences/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Charter rules apply (`../AGENTS.md`): no new literal size, colour, font or icon, no branch for one page or control id, no duplicated `tessera-ui` tables or texts. New libadwaita calls go through `platform/loader/adw/` and a matching `ADW_CONTRACT` entry in `platform/requirements.rs`; never link libadwaita or call it directly. `unsafe` is allowed only under `platform/loader/`. Errors are `thiserror` enums; never name `AppError`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --lib` runs the unit tests in these files; those that need a display are `#[ignore]`d and run under `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --lib --run-ignored only`.

### Common Patterns
Libadwaita types are built by GObject type name and reached by property and signal name, since the crate has no libadwaita Rust types. Unit tests sit in `#[cfg(test)]` modules or sibling `tests.rs` files.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-gtk-toolkit`, `tessera-ui-tables`, `tessera-i18n`.

### External
`libloading`, `thiserror`, `glib`, `gtk4`, `libc`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
