# crates/tessera-ui-gtk-toolkit/src/preferences/navigation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the section list and search (module root `../navigation.rs`).

## Key Files
| File | Description |
|---|---|
| `search.rs` | The search bar: its entry, arrow keys and character width. |
| `sections.rs` | Section rows, focus, selection, group headers and search results. |
| `tests.rs` | Unit tests of group headers, section order, selection and search. |

## For AI Agents
- The display tests are `#[ignore]`d. Run the unit tests under a private X server: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --lib --run-ignored all`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
