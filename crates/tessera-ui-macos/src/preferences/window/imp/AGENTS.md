# crates/tessera-ui-macos/src/preferences/window/imp

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
The parts of `../imp.rs`, the AppKit half of the Preferences window, built only on macOS.

## Key Files
| File | Description |
|---|---|
| `build.rs` | Builds the pages and the window controls. |
| `drive.rs` | Carries out the controller's commands: tasks, open targets and About, window form, timers and language. |
| `facts.rs` | `ShellFacts`: what the tests read back of the window shell. |
| `folder.rs` | The directory chooser: one existing local directory, a cancellation or a failure. |
| `harness.rs` | `MacHarness`: the native window as the window contract of the kit reads it. |
| `permission_poll.rs` | The Accessibility permission poll timer and the permissions page's answer. |
| `picks.rs` | The window picker, search hits, closing and the size the window fits to. |
| `question.rs` | The question sheet, focus, the search field, and the texts and lists shown again after a change. |
| `search.rs` | The search box, the list of its hits and what opening a hit does. |
| `build/header.rs` | The organization header of a page: its parts, the compact picker, where the head goes and the organization state. |
| `build/sidebar.rs` | The sidebar of the window: its width, the selected row and the column it sizes. |
| `hold.rs` | Holds the Undo toast while the pointer or the focus is on it |

## Subdirectories
| Directory | Purpose |
|---|---|
| `build/` | The parts of `build.rs`, which builds the pages and the window controls |

## For AI Agents

Obey the crate charter (`crates/tessera-ui-macos/AGENTS.md`): AppKit work runs on the main thread, no private macOS APIs, no visual literals outside `tessera-ui` tokens, no `std::env`. The window decides nothing: it carries out what the core `WindowController` commands.

`cargo nextest run --locked -p tessera-ui-macos`; native cases run through `tests/native_views.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
