# crates/tessera-ui-gtk-toolkit/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The support module of the toolkit test binaries, included through `#[path]`. The shared GTK helpers live in the `tessera-ui-linux-test-support` crate (`src/gtk.rs` and `src/gtk/`); `mod.rs` re-exports them.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Re-exports `tessera_ui_linux_test_support::gtk`. |
| `plain_application.rs` | `plain_application()`: the application handle of the plain GTK provider, built from the toolkit. |
| `test_env.rs` | Live-test guard; re-exports `tessera_ui_test_support::test_support::test_env`. |

## For AI Agents

### Working In This Directory
- Not a test target. A change affects every including binary; keep them building.
- Add a helper here only when more than one test file needs it.

### Testing Requirements
- Exercised by every target in `../`; for example `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_window --test-threads 1`.

## Dependencies

### Internal
- `tessera-ui-linux-test-support`, `tessera-ui-test-support`, `tessera-ui`, `tessera-ui-gtk-toolkit`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
