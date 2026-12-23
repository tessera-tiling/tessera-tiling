# crates/tessera-ui-qt/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Test targets of the Qt provider. Tests that start Qt are plain-`main` binaries (`harness = false`) because Qt needs the process's main thread and one application per process; there is one binary per kind of environment. The two libtest targets start no Qt application.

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
| `plasma/` | Binary `plasma`: the window over the real session of KDE Plasma (`undo.rs`: Undo of a setting moves the windows back), in the `kwin-wayland` live session |
| `qml/` | QML fixtures the tests load (see `qml/AGENTS.md`) |
| `qt_ui/` | Offscreen binary `qt_ui` (see `qt_ui/AGENTS.md`) |
| `runtime/` | Binary `runtime`: tests through `QtRuntime` (see `runtime/AGENTS.md`) |
| `src_units/` | Public-API tests of the colour palette, without Qt running (see `src_units/AGENTS.md`) |
| `support/` | Shared scaffolding of the Qt binaries (see `support/AGENTS.md`) |
| `x11/` | Binary `x11` on the xcb platform (see `x11/AGENTS.md`) |

## For AI Agents

### Working In This Directory
New tests go in a module of `qt_ui`, `x11`, `runtime` or `plasma`, never a new file at `tests/`. Do not scan `.qml` or `.rs` as text, test the harness itself, or inspect host KDE packages. Missing prerequisite prints `UNRUN <prerequisite>` and exits 3; a skip is not a pass.

### Testing Requirements
Default: `cargo nextest run --locked -p tessera-ui-qt` (runs `peer_factory` and `probe`). Offscreen: `env QT_QPA_PLATFORM=offscreen cargo test -p tessera-ui-qt --test qt_ui` `--test runtime --test provider_core_values` with `QT_QPA_PLATFORM=offscreen`. X11: `env QT_QPA_PLATFORM=xcb cargo test -p tessera-ui-qt --test x11` inside the private `x11` live session (never on a user display). Window-opening tests run under `xvfb-run -a dbus-run-session -- cargo nextest run --locked ...`.

## Dependencies

### Internal
`tessera-ui` (`test-support`), `tessera-ui-test-support` conformance suites, `tessera-app-test-support` (the live Undo scenario), `tessera-core`.

### External
`tempfile`, `x11rb`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
