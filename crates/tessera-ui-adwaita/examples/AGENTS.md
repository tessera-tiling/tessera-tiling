# crates/tessera-ui-adwaita/examples

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Holds the `preferences_preview` example, a coarse capture driver that opens the libadwaita Preferences window on one section and writes the rendered widget snapshot to a PNG. It uses the same rendering path as the parity tests (`tests/parity/paintable_snapshots.rs`).

## Key Files
| File | Description |
|---|---|
| `preferences_preview.rs` | Capture driver configured by `TESSERA_PREVIEW_OUT`, `TESSERA_PREVIEW_PAGE`, `TESSERA_PREVIEW_APPEARANCE`, `TESSERA_PREVIEW_SIZE`, `TESSERA_LANG` and `TESSERA_PREVIEW_STATE`. |

## For AI Agents

### Working In This Directory
This is a preview harness, so it may read its own `TESSERA_PREVIEW_*` variables (the root rules exempt test and preview harnesses from the environment ban). Keep it on the same snapshot path the parity tests use; do not add rendering logic that the provider does not have.

### Testing Requirements
Run it only under a private X server and session bus, with `TESSERA_PREVIEW_OUT` set: `xvfb-run -a dbus-run-session -- cargo run -p tessera-ui-adwaita --example preferences_preview`. It is not a `cargo test` target.

## Dependencies

### Internal
`tessera-ui-adwaita` (provider, `AdwLook`), `tessera-ui`, `tessera-ui-gtk`, `tessera-i18n`.

### External
`gtk4`, `glib`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
