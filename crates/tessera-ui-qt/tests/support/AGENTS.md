# crates/tessera-ui-qt/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Scaffolding the Qt test binaries share, layered: `base` (plain-`main` table of tests, `UNRUN` reporting), `host` (loaded windows, private X server check, starting the application), then per-binary files.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | What `qt_ui` adds to `host` |
| `base.rs` | Shared by every Qt binary: the plain-`main` test table and skip reporting |
| `host.rs` | For binaries that own their Qt application (`x11`, `qt_ui`) |
| `runtime.rs, wait.rs` | `runtime` binary support; `wait` runs the event loop until a value appears (ten seconds at most) |
| `x11.rs` | Checks before opening a window on the private X server, and X tools |
| `fixtures.rs` | Open preferences window, scripted window picker, QML file writer, Qt key codes, screenshot directory |
| `card.rs` | Layouts page cards and main-pane controls stay inside the panel |
| `colour.rs` | Contrast of the colours QML prints, including translucent ones |
| `input.rs` | A real key press on Wayland through `ydotool`, confirmed by the target window |
| `rerun.rs` | Re-run of a binary under another process environment (safe code only) |
| `unrun.rs, unrun_binary.rs` | `Unrun` reason and the count of self-skipped tests; the binary-wide skip a host without Qt shares |
| `test_env.rs` | `TESSERA_REQUIRE_TOOLS` parser: a required missing tool fails, never skips |

## For AI Agents

### Working In This Directory
`tessera-ui-qt` forbids `unsafe`; keep these files safe code. This directory is test support, not a test target: nothing here is run directly. Changes affect all binaries that `mod support;`.

### Testing Requirements
Exercised by every Qt binary: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` `--test runtime` and `--test x11`.

## Dependencies

### Internal
`tessera-ui-qt` (`platform::shim`), `tessera-core`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
