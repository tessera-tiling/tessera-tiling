# crates/tessera-ui-qt/src/platform

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The code that touches Qt itself: cxx-qt bridges to QML, the safe Rust wrapper over the C++ shim, the single-instance claim on the session bus and the self-pipe that wakes the Qt loop. Page controllers realize the `tessera-ui` page trees through the Qt peer factory and keep no page value.

## Key Files
| File | Description |
|---|---|
| `appearance.rs` | `QtSystemAppearance`: the platform palette's accent and its change notice, behind the core's `SystemAppearanceSource` |
| `bridge.rs` | `cxx-qt` models over the shared window state and `Bus` |
| `about.rs, areas.rs, settings.rs, shortcuts.rs, pro.rs` | Controller of each page: tree declared by `tessera-ui`, realized by the Qt peer factory |
| `dialog.rs` | Shared modal question host |
| `instance.rs` | `Instance`: `app.tesseratiling.Tessera` on the session bus, `org.freedesktop.Application`; `InstanceError` |
| `shim.rs` | Safe Rust over `cpp/shim.cpp`; the only module with `unsafe`; `ShimError` |
| `wake.rs` | Self-pipe that wakes the Qt loop from another thread |

## Subdirectories
| Directory | Purpose |
|---|---|
| `bridge/` | Bridge parts moved out of `bridge.rs` (see `bridge/AGENTS.md`) |
| `shim/` | Probe driver for the shim (see `shim/AGENTS.md`) |

## For AI Agents

### Working In This Directory
Page controllers sit beside `bridge.rs`, not under `bridge/`: `cxx-qt-build` accepts one directory of bridge files. A controller keeps no value of a page and decides no rule; QML reports what the user did and the controller sends a neutral event to `tessera-ui`. Only `shim.rs` may use `unsafe`. `bridge.rs` (`Bus` with many `qinvokable` entries) is a known large file (crate charter); add new invokables to a focused controller instead.

### Testing Requirements
`env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (`tests/qt_ui/pages/`, `tests/qt_ui/provider/`); `--test runtime` for the runtime wiring.

## Dependencies

### Internal
`tessera-ui` (page trees, `WindowController`), `tessera-i18n`, `../peers/factory.rs`, `../preferences/`.

### External
`cxx-qt`, `cxx-qt-lib`, `zbus`, `thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
