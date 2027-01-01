# crates/tessera-ui-qt/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Test targets of the Qt provider. Tests that start Qt are plain-`main` binaries (`harness = false`) because Qt needs the process's main thread and one application per process; there is one binary per kind of environment. The three libtest targets (`peer_factory`, `probe`, `src_units`) start no Qt application.

## Key Files
| File | Description |
|---|---|
| `src_units/` | Public-API tests of the crate modules split out of `src/` (the palette roles and the QML colour table) |
| `peer_factory.rs` | Factory half of the peer tests: role, name, state, option, enabled read from `QtFactory::inventory` |
| `probe.rs` | Probe: native tree follows the core when structure or `DrawnValues` change |
| `provider_core_values.rs` | The provider repeats no value the core decides (uses `qml/ProviderValues.qml`) |

## Subdirectories
| Directory | Purpose |
|---|---|
| `qml/` | QML fixtures that tests load into the real engine to probe one behaviour of a component: compact layouts, rule editing flows, area flows, toasts, surface tokens, provider values and i18n |
| `qt_ui/` | Offscreen binary `qt_ui` (see `qt_ui/AGENTS.md`) |
| `runtime/` | The `runtime` binary: Qt tests that start Qt through `QtRuntime`, the object the composition root holds, sharing its one Qt application |
| `support/` | Scaffolding the Qt test binaries share, layered: `base` (plain-`main` table of tests, `UNRUN` reporting), `host` (loaded windows, private X server check, starting the application), then per-binary files |
| `x11/` | The `x11` binary: Qt tests that need an X server (the HUD card as an X window, stacking, a chord held by another client, the real pointer on a control, a window of another application in front), on the xcb platform inside the private server of the `x11` live session |

## For AI Agents

### Working In This Directory
- New tests go in a module of `qt_ui`, `x11` or `runtime`, never a new file at `tests/`. Do not scan `.qml` or `.rs` as text, test the harness itself, or inspect host KDE packages. Missing prerequisite prints `UNRUN <prerequisite>` and exits 3; a skip is not a pass.
- `qml/`: Fixtures are test inputs only. They are loaded by the Rust tests (`include_str!` of the file, or the QML engine); a fixture no test loads is dead. Keep them to one behaviour each.
- `runtime/`: Tests here own the whole runtime; tests that build their own window state belong in `qt_ui`. Opt-in binary, exits 3 when a prerequisite is missing.
- `src_units/`: Tests that start Qt belong in `qt_ui/`, `runtime/` or `x11/`.
- `support/`: `tessera-ui-qt` denies `unsafe`; keep these files safe code. This directory is test support, not a test target: nothing here is run directly. Changes affect all binaries that `mod support;`.
- `x11/`: Never run against a user's display or session bus. A module whose prerequisite is missing prints `UNRUN <prerequisite>`.

### Testing Requirements
Default: `cargo nextest run --locked -p tessera-ui-qt` (runs `peer_factory`, `probe` and `src_units`). Offscreen: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` `--test runtime --test provider_core_values` with `QT_QPA_PLATFORM=offscreen`. X11: `env QT_QPA_PLATFORM=xcb cargo test -p tessera-ui-qt --test x11` inside the private `x11` live session (never on a user display). Window-opening tests run under `xvfb-run -a dbus-run-session -- cargo nextest run --locked ...`.

## Dependencies

### Internal
`tessera-ui` (`test-support`), `tessera-ui-test-support` conformance suites, `tessera-app-test-support` (the live Undo scenario), `tessera-core`.

### External
`tempfile`, `x11rb`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
