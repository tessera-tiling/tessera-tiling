# crates/tessera-ui-gtk-toolkit/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The GTK 4 toolkit library shared by the `tessera-ui-gtk` and `tessera-ui-adwaita` providers. It realizes the neutral node trees of `tessera-ui` as GTK widgets (`peers/`), runs the GTK application lifecycle (`runtime.rs`), draws the HUD (`hud.rs`, `hud/`) and builds the Preferences window (`preferences/`). The crate compiles only on Linux (`#![cfg(target_os = "linux")]`) and forbids `unsafe`.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Public modules, re-exports, `configure_application_with_look`. |
| `runtime.rs` | `GtkRuntimeAdapter`: the GTK runtime shared by both providers. |
| `hud.rs` | `GtkHud`: the HUD the core drives and its hide timer; the window, stylesheet and painter are in `hud/`. |
| `platform.rs` | The GTK mechanism under the toolkit: the `GtkApplication` builder, icon resources, `on_display`, `runtime_initialized`, the X11 work area (`platform/x11.rs`) and screen-reader announcements that survive a session without an AT bus (`platform/announce.rs`). |
| `peers.rs` | `GtkFactory` module root: one native peer per node; no design number lives here. |
| `profile.rs` | `GtkProfile`: the GTK 4 component that realizes each kind of node. |
| `preferences.rs` | Module root of the Preferences window. |
| `panel.rs` | The guide window that GTK and Adwaita share |
| `panel/appearance.rs` | Reads the GTK children of the guide, also the rows below the viewport |
| `panel/modifiers.rs` | Sends the modifier mask from just before each change to the controller of the guide |

## Subdirectories
| Directory | Purpose |
|---|---|
| `hud/` | The HUD window, stylesheet and Cairo painter (see `hud/AGENTS.md`) |
| `platform/` | Parts of `platform.rs`: X11 work area and announcements (see `platform/AGENTS.md`) |
| `peers/` | The factory and the peers of the node tree (see `peers/AGENTS.md`) |
| `preferences/` | The Preferences window, its look seam, pages, widgets and style (see `preferences/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Charter rules apply: no `unsafe`, no libadwaita link, no `std::env::var`, no business policy in signal callbacks (callbacks turn widget events into `PreferencesChange` values and report them through `on_change`).
- Sizes, colours, fonts and icons come from `tessera-ui` and `tessera-ui-tables`; add no literal for them and no branch on one page or control id.
- A custom-drawn widget needs a `Native-Check` and `Repo-Check` record; existing examples are in `peers/inline_flow.rs` and `peers/least_width.rs`.

### Testing Requirements
- `cargo nextest run --locked -p tessera-ui-gtk-toolkit` under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit`.
- Unit tests live next to the code (for example `preferences/test_support.rs`, `preferences/pictures/layout_preview/tests.rs`); integration targets are in `../tests/`.

### Common Patterns
- `mod.rs`-less layout: `foo.rs` beside a `foo/` directory.
- Module heads open with `//!` docs that state what the file decides and what it leaves to `tessera-ui`.

## Dependencies

### Internal
- `tessera-ui`, `tessera-ui-tables`, `tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui-platform-freedesktop` (tray and notifier).

### External
- `gtk4`, `gdk4-wayland`, `gdk4-x11`, `tracing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
