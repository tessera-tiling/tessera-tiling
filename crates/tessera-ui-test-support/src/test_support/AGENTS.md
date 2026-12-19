# crates/tessera-ui-test-support/src/test_support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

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
