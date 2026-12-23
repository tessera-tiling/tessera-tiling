# crates/tessera-ui-macos/src/preferences/window

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The Preferences window controller, split by concern.

## Key Files
| File | Description |
|---|---|
| `plan.rs` | What the window reads from the shell tree: sidebar rows, pages, glyphs, header. |
| `imp.rs` | The AppKit half, built only on macOS: the native window, its thread-local `App` and the calls that carry out each `WindowCommand`. |
| `imp/drive.rs` | How the window carries out the controller's commands, tasks, timers and language. |
| `imp/question.rs` | The question sheet, focus, the search field, and the texts and lists shown again. |
| `imp/picks.rs` | The window picker, search hits, closing and the size the window fits to. |
| `imp/facts.rs` | `ShellFacts` for the tests. They are Tier 4. |
| `imp/build.rs` | Builds pages and controls. |
| `imp/build/sidebar.rs`, `imp/build/header.rs` | The sidebar column and the organization header of a page. |
| `imp/folder.rs` | The folder chooser of the window: one existing local directory, cancellation or failure. |
| `imp/search.rs` | The search box, the list of its hits and what opening a hit does. |
| `imp/permission_poll.rs` | Accessibility permission poll timer. |
| `imp/harness.rs` | Native test harness. They are Tier 4. |
| `tests.rs` | Tests of the native window. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `imp/` | Parts of `imp.rs` (see `imp/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. Only the window that shows the plan touches AppKit; `plan.rs` reads the core's tree. A reload waits for every open sheet.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-macos` (cross-platform and golden tests). Native cases: `cargo test -p tessera-ui-macos --test native_views -- <case> --exact`; runs that need Accessibility trust use the `app.tesseratiling.Smoke` bundle under `/tmp/tessera-mac-ax.lock` (see the crate charter). Native cases in `tests/window/` via `native_views`.

## Dependencies

### Internal
`tessera-ui`, `tessera-ui-platform-macos`

### External
`objc2`, `objc2-app-kit`, `objc2-foundation`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
