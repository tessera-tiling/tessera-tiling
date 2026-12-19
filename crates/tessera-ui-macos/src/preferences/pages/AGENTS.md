# crates/tessera-ui-macos/src/preferences/pages

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Realizations of each Preferences page from the tree `tessera_ui::preferences::pages` declares.

## Key Files
| File | Description |
|---|---|
| `about.rs` | About page (`SectionId::About`): identity card, session card, warnings. |
| `areas.rs` | Areas and windows page (`SectionId::Session`): board of area cards, window list. |
| `layouts.rs` | Layouts page: cycle, shown layout card, "Where to use", per-monitor matrix. |
| `rules.rs` | Rules page (`SectionId::Rules`) and the rule editor sheet. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `shortcuts/` | Shortcuts page and the AppKit key table (see `shortcuts/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. New page logic belongs in `tessera-ui`. The charter lists known deviations here: planning logic in `areas.rs`, `rules.rs` and the Shortcuts page, dark-name checks in `about.rs`/`rules.rs`, the cycle-order split in `layouts.rs`; do not add more.

### Testing Requirements
Native cases in `tests/pages/`, `tests/parity/`, `tests/rules/`, `tests/areas/`, `tests/layouts/` via `native_views`.

## Dependencies

### Internal
`tessera-ui`, `tessera-core`, `tessera-settings`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
