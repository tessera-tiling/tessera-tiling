# crates/tessera-ui-test-support/src/test_support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Support code for live-session and preview tests.

## Key Files
| File | Description |
|---|---|
| `mac_preferences.rs` | `macos_preferences_model`: the preferences model of a Mac session as `tessera-app` wires it, for previews and tests |
| `../test_support.rs` (inline `test_env`) | Re-exports `tessera_backend_test_support::live_session` and `DISPLAY_PROFILES` (`x11-bare`, `x11`, `gnome-wayland`, `all`) |
| `drawn_probe.rs`, `drawn_probe/seeds.rs` | `DRAWN_PROBE` and the seeded values it is built from |
| `leaves.rs`, `leaves/controls.rs` | `drawn_leaves` (every leaf of a `DrawnValues`, each struct destructured without `..`) and `all_names` |
| `tables.rs` | `ProbeTable`, `TestTable`, `FlatTable`, `resolve_names`, `assert_probe_changes_output`, `restructured`, `poisoned`, `probe_scope` |
| `catalog.rs` | `assert_every_text_is_in_every_shipped_catalog` |
| `extension.rs` | A fake extension with one Preferences section, one tray entry and one icon |
| `platform_session.rs` | `desktop_facts`, `apply_platform_session`: the session previews and the sweep build pages for |
| `rules_session.rs` | `RulesRig`: the Rules page state with a session that answers inside the call |
| `session.rs` | `Rig`: a page under test with the session that answers its changes |
| `keeping_session.rs` | `KeepingSession`: a session that saves what its window asks for |
| `gtk_live_routes.tsv` | The session and the profile of each GTK live test that has a machine of its own |
| `extension/navigation_fixture.rs` | Navigation fixtures with the same feature declarations as a contributed group |
| `extension/page_checks.rs` | Checks of the pages that an extension contributes |

## For AI Agents

### Working In This Directory
Keep in step with how `tessera-app` wires the macOS preferences model. The live-session guards are shared with the backend test support; add guards there, not here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-test-support`.

## Dependencies

### Internal
`tessera-backend-test-support`, `tessera-ui`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
