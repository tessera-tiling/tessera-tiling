# crates/tessera-pro/preview

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose
`tessera-pro-preview`: the provider Preferences previews with the Pro pages, for the prototype parity gate. It needs no licence key and no backend. The source is under the Elastic License 2.0.

## Key Files
| File | Description |
|---|---|
| `Cargo.toml` | One `[[example]]` per provider; the Qt one needs the `probe` feature. |
| `build.rs` | Sets `cfg(tessera_qt_available)` when `tessera-ui-qt` built Qt. |
| `src/lib.rs` | `pro`, `for_capture`, `for_capture_page`, `reference`: the preview extension and its sample rows. Its unit tests sit in the same file. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `examples/` | One preview program per provider (see `examples/AGENTS.md`) |
| `src/` | `lib.rs` only |
| `tests/` | `qt_declared_nodes.rs` (needs `probe`), `macos_sync_folder_geometry.rs` (the Pro pages on AppKit), `winui_profiles_by_keyboard.rs` (Windows, real keys to its own window: Context profiles, and Rename in Window sessions while a shortcut is recorded), `winui_pro_pages.rs` with `winui_pro_pages/` (Windows, disposable desktop: the pages at three widths, the focus and the entries of the sidebar) |

## For AI Agents
- The licensed state is the default fixture. Only the Activate (`pro`) capture uses the Free state; the feature pages show the licensed sample data.
- Test with `cargo nextest run --locked -p tessera-pro-preview`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
