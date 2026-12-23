# crates/tessera-ui-gtk-toolkit/tests/src_units

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Test target `src_units`: style rules, palette and picture, tested through hidden module paths of the toolkit. Tests that need a display are `#[ignore]`d.

## Key Files
| File | Description |
|---|---|
| `main.rs` | Test target root; declares the modules. |
| `palette.rs` | Accent, verdict fill, focus ring and border colours of the style rules. |
| `palette_b.rs` | HUD overlay roles, live theme roles and WCAG contrast. |
| `palette_c.rs` | The danger colour follows the theme error colour. |
| `picture.rs` | Preview clock, animation, reduced motion and thumbnail width. |
| `rules.rs` | Style rules of labels, navigation, sidebar, seal, toast and cards. |
| `scheme.rs` | Window colour scheme of the preview and the sidebar rows. |
| `segmented_search.rs` | Xfce radio, toggle and segment rules. |
| `xfce_links.rs` | Xfce chips, stepper, primary button, search key and selected row. |
| `support.rs` | Declares the modules in `support/`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `support/` | Helpers of these tests (see `support/AGENTS.md`) |

## For AI Agents
- Add a new file as a `mod` line in `main.rs`.
- Run with `cargo nextest run --locked -p tessera-ui-gtk-toolkit --test src_units`; add `--run-ignored only` under a private X server for the display tests.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
