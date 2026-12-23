# crates/tessera-ui-adwaita/tests/parity

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The libadwaita look beside the plain GTK look: shared widget inventory, paintable snapshots, HUD and debug parity per locale.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; includes `../support/parity.rs`. |
| `obey_core.rs, ui_inventory.rs, rows_conform.rs, widget_looks.rs, peer_factory.rs` | Inventory and conformance with the core tree. |
| `paintable_snapshots.rs, gtk_looks_paintable_snapshots.rs, app_glyph.rs` | Rendered snapshot comparison. |
| `probe/shortcuts.rs` | Submodule of `probe.rs`: shortcut titles fit the wide core column. |
| `hud_locale_and_debug.rs, hud_probe.rs, probe.rs, search_and_shortcuts.rs` | HUD, probe, search and shortcuts parity. |

## For AI Agents

### Working In This Directory
Test target `parity`: `main.rs` `mod`s each file and includes `../support/parity.rs`. Add a new test as a file plus a `mod` line in `main.rs`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --test parity` lists them; Live-session tests are `#[ignore]`d and need a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test parity --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui-linux-test-support` (`adwaita`), `tessera-ui`, `tessera-ui-gtk`.

### External
`gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
