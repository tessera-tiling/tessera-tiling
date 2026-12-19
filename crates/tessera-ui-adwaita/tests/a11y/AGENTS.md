# crates/tessera-ui-adwaita/tests/a11y

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Accessibility behaviour of the libadwaita Preferences window: accessible name of each control, roles, focus order of real flows and AT-SPI announcements.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Target root; includes `../support/a11y.rs`. |
| `accessible_names.rs, roles_and_names_audit.rs` | Accessible names and roles. |
| `announced_outcomes.rs, shortcut_announcements.rs, validation_preserves_edit.rs` | What each action announces. |
| `atspi_relations.rs, atspi_tree_probe.rs` | AT-SPI relations and tree probe. |
| `focus_real_flows.rs, keyboard_navigation.rs, partial_move_keyboard.rs, search_focus_anchors.rs, search_results_tab_order.rs, selected_row_focus_ring.rs, debug_focusables_named.rs` | Focus and keyboard behaviour. |

## For AI Agents

### Working In This Directory
Test target `a11y`: `main.rs` `mod`s each file and includes `../support/a11y.rs`. Add a new test as a file plus a `mod` line in `main.rs`. GTK work runs through `support::synced` (directly or via `each_look`), never on the test thread.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-adwaita --test a11y` lists them; Live-session tests are `#[ignore]`d and need a private X server and session bus: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-adwaita --test a11y --run-ignored only --test-threads 1`.

## Dependencies

### Internal
`tessera-ui-linux-test-support` (`adwaita`), `tessera-ui`, `tessera-ui-gtk`.

### External
`gtk4`, `zbus` (AT-SPI bus).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
