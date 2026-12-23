# tessera-ui-linux-test-support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Responsibility
Linux GTK test support shared by the GTK-family providers and `tessera-app`. Dev-only (`publish = false`). The crate is empty off Linux.

## Owns
- `Cargo.toml`: the manifest. Every dependency is Linux only. The `adwaita` feature adds `tessera-ui-adwaita`.
- `src/`: widget walkers, fakes, audits, live HUD capture and reload scenarios.

## Subdirectories
| Directory | Purpose |
|---|---|
| `src/` | The helper modules (see `src/AGENTS.md`) |

## Must not
- Be a production dependency or be published.
- Hold a test target. The crates that import the helpers hold the tests.

## Testing
Run the tests of the crate that imports the helper: `cargo nextest run --locked -p <crate>`.

## Dependencies
- Workspace: `tessera-core`, `tessera-i18n`, `tessera-settings`, `tessera-ui`, `tessera-ui-gtk-toolkit`, `tessera-ui-platform-freedesktop`, `tessera-ui-tables`, `tessera-ui-test-support`, `tessera-ui-adwaita` (optional).
- External: `gtk4`, `gdk4-x11`, `glib`, `serde_json`, `tempfile`, `x11rb`, `zbus`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
