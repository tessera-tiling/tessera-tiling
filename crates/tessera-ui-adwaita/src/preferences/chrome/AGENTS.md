# crates/tessera-ui-adwaita/src/preferences/chrome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The parity stylesheet and the tests of the libadwaita window chrome (`../chrome.rs`).

## Key Files
| File | Description |
|---|---|
| `parity.rs` | The parity stylesheet (`parity_css`, `sidebar_focus_rule`, `install_parity_style`) and its `band_tests`. |
| `tests.rs` | Opening size, breakpoint, header and XTEST-driven keypress tests of `AdwChrome`. |

## For AI Agents

### Working In This Directory
Keep the window-opening tests `#[ignore]`d for the live session. The chrome code itself is `../chrome.rs`; its stylesheet is `parity.rs`.

### Testing Requirements
`xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --lib preferences::chrome --run-ignored only`

## Dependencies

### Internal
`tessera-ui-gtk::preferences`, `crate::AdwLook`.

### External
`gtk4`, `x11rb` (dev, `xtest`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
