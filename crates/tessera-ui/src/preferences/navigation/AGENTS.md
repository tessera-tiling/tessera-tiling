# crates/tessera-ui/src/preferences/navigation

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Section table, local search, anchors and page memory of the Preferences window.

## Key Files
| File | Description |
|---|---|
| `../navigation.rs` | `SectionId`, `preferences_page_action`, `section_of_page_action` |
| `tables.rs` | Section and row tables |
| `anchors.rs` | `SearchAnchor`, `Presence`, `Caption` |
| `search.rs` | `SearchIndex`, `SearchEntry`, `SearchMatch` |
| `query.rs` | `NavigationSearch`: the query state the core holds; node ids of the search entry |
| `page_memory.rs` | `PageMemory`, `last_preference_page` |
| `panel.rs` | `SectionPanel`: the view that draws the page of a section, its role, title and inline flag |
| `section_registry.rs` | The core section order and the registry of extension sections |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Known deviation in the charter: this directory still mixes several responsibilities; new code goes into a focused file, not `../navigation.rs`.
- There is exactly one section table; do not add a second.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_c) and test(/^preferences_navigation::/)) or (binary(=ui_b) and test(/^navigation_query::/)) or (binary(=ui_b) and test(/^preferences_last_page::/)) or (binary(=ui_c) and test(/^search_index_parity::/))'`.

## Dependencies

### Internal
`crate::preferences`, `crate::view_model`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
