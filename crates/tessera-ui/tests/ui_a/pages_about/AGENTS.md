# crates/tessera-ui/tests/pages_about

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The About page declared once: identity card, Session card of the snapshot, session warnings and the action group, in every shipped locale. The directory is one integration-test target named `pages_about` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `golden_and_facts.rs` | Page golden, session facts, identity card and help group |
| `integration_group.rs` | Integration group: its place in the page and its consent flow |
| `warnings.rs` | Warnings card: unknown monitors, problems and shortcut conflicts |
| `compact_layout.rs` | Compact form of the page: order, copy control and conflicts line |
| `refresh_status.rs` | Status line after a copy or a refresh, and the search anchors |
| `debug_switch.rs` | The debug information switch sends its change and shows the answer |
| `support.rs` | Fixtures and helpers shared by the parts |

## Subdirectories
| Directory | Purpose |
|---|---|
| `snapshots/` | `insta` snapshots of this target (data, no AGENTS.md) |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^pages_about::/))'`.

## Dependencies

### Internal
`tessera-core::conciliation`, `tessera-ui::preferences::pages::about`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
