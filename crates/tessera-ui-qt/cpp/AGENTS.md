# crates/tessera-ui-qt/cpp

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
The C++ side of the Qt provider: the application object, the shared QML engine, timers, descriptor watches and the clipboard, exposed as plain C functions that `src/platform/shim.rs` wraps. A probe half exists for the test binaries.

## Key Files
| File | Description |
|---|---|
| `shim.cpp / shim.h` | Application object, QML engine, timers, descriptor watches, clipboard; the C ABI `shim.rs` calls |
| `input_area.cpp` | The part of a window that takes the mouse: the input shape on X11, the window mask on Wayland |
| `shim_probe.cpp / shim_probe.h` | Test driver: reading, driving and rendering the loaded QML; the Rust side is `src/platform/shim/probe.rs`, built only with the `probe` feature |
| `scheme_folder.h` | Temporary folder for scheme files, kept for the lifetime of the application |

## For AI Agents

### Working In This Directory
The C functions take plain C data; the Rust wrapper is `src/platform/shim.rs`. Every shim function runs on the thread that created the application (the main thread). Keep Qt API use within the Qt 6.8 floor; a newer API is bound by name with the older state as fallback (see `shim_probe.cpp` for the accessible expanded state).

### Testing Requirements
Exercised through the Rust tests that start Qt: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` (see `tests/qt_ui/shim_load.rs`) and `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test runtime`.

## Dependencies

### Internal
`src/platform/shim.rs`, `src/platform/shim/probe.rs` (the Rust bindings).

### External
Qt 6 (Core, Gui, Qml, Quick) through `cxx-qt-build` (see `build.rs`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
