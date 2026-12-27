# crates/tessera-ui-gtk-toolkit/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The capture preview: an example that opens the real Preferences window on one page (or one state of the shared capture table) and hands the window ids to an external capture script. It is a preview harness, not shipped code.

## Key Files
| File | Description |
|---|---|
| `preferences_preview.rs` | The `preferences_preview` example. Configured by `TESSERA_PREVIEW_*` variables (page, size, focus target, hold time, wid/done/measure files, state, windows, `TESSERA_LANG`); documented in its `//!` header. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `support/` | Modules the preview includes through `#[path]` (see `support/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- This is a preview harness; reading `std::env` here is allowed (see the exemption in the root `AGENTS.md`), but keep every read inside `support/preview_config.rs`.
- The preview drives the real widgets from `tessera_ui::preferences::capture` states. Do not add a state or a literal design value here; states and values belong to `tessera-ui`.

### Testing Requirements
- Build check: `cargo build -p tessera-ui-gtk-toolkit --examples` (Linux only; the crate compiles to nothing elsewhere).
- Unit tests (design per desktop, every page the capture scripts name is listed): `cargo nextest run --locked -p tessera-ui-gtk-toolkit --example preferences_preview`.
- Running it needs a display, so use a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo run -p tessera-ui-gtk-toolkit --example preferences_preview`.

### Common Patterns
- Env keys and defaults are read once and passed down as a value.
- The preview accepts no edit unless a capture state is selected, and exits when the `TESSERA_PREVIEW_DONE` file appears or the hold time passes.

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` (the provider), `tessera-ui` (`preferences::capture`), `tessera-i18n`, `tessera-settings`.

### External
- `gtk4`, `thiserror` (the preview's step error; a dev-dependency).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
