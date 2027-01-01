# crates/tessera-app/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-24

## Purpose
Integration tests of `tessera-app`, in three tiers. Display-free wiring tests live in seven domain targets, one directory with a `main.rs` each: `cli`, `commands`, `layouts`, `licensing`, `lifecycle`, `mcp` and `preferences`. Each `main.rs` declares one module per subject (`commands/commands_and_focus.rs` with its `commands/commands_and_focus/` directory, `licensing/wiring_profiles.rs`, ...); a former grouping root still `mod`s its own directory with `#[path]`. Platform session targets (`gnome.rs`, `kde_and_x11.rs`, `macos.rs`, `windows_and_platform.rs`) group one desktop family each, and the `smoke_*` and `*_live` targets drive real sessions. The shared fake backend, fixtures, session builders and live-session harness live in `tessera-app-test-support`; a module imports them with `use tessera_app_test_support::harness as common;` or `tessera_app_test_support::harness::session`. Tests check Tessera's own behavior; they do not read source files as text, except `licensing/license_gate.rs`.

## Key Files
| File | Description |
|---|---|
| `cli/, commands/, layouts/, licensing/, lifecycle/, mcp/, preferences/` | Domain targets: `main.rs` declares the modules of the domain. |
| `gnome.rs, kde_and_x11.rs, macos.rs, windows_and_platform.rs` | Platform session targets: each includes the files of the directory of the same name. |
| `preferences_session_live.rs` | A real controller serves the preferences session on its control socket (Linux, KWin Wayland). |
| `preferences_window_process_live.rs` | The iced layer-shell daemon opens the preferences window as its own process (Linux, KWin Wayland). |
| `smoke_gnome.rs, smoke_kwin.rs, smoke_windows.rs, smoke_macos.rs` | Tier 4 targets of the GNOME, KWin, Windows and macOS sessions; each includes the directory of the same name. |
| `smoke_xfwm4.rs, smoke_xfwm4_conciliation.rs, smoke_xfwm4_fullscreen.rs, smoke_xfwm4_gui.rs` | Tier 4 targets on xfwm4; all include files of `smoke_xfwm4/`. |
| `smoke_scrolling_feasibility.rs` | Measurement probe, not an acceptance test: what the window system does with the frames a scrolling layout would ask for. |
| `smoke_macos_live_move.rs` | Live macOS test with `harness = false` and `test = false` in `Cargo.toml`; `cargo test` skips it. Run it with `cargo test --test smoke_macos_live_move -- <case>` in a logged-in session through the Accessibility smoke bundle (root `AGENTS.md`). It opens its own windows and tiles only those. It starts only the case that its argument names; `--list` prints the names to stderr, so Nextest finds no test in it. The argument `system_notice_answers_live` opens no window: it posts and presses system notices of that bundle, and needs its notification permission too. The arguments `swap_offer_live` and `swap_card_live` run a swap that the application offers, in a system notice and on its card. |
| `smoke_macos_live_main_pane.rs` | Live macOS test with `harness = false` and `test = false`: a Preferences main-pane change retiles its three windows once and survives a restart. Run it with `--test smoke_macos_live_main_pane -- smoke_macos_live_main_pane` through `.github/workflows/packages/macos/smoke-test-runner.sh`. It opens its own windows and tiles only those. |
| `preferences_session_live/undo_live.rs` | Module of `preferences_session_live.rs`: on GNOME and Xfce, Undo of the gap puts the control, the file and two windows back. The scenario is `tessera_app_test_support::undo_live`; KDE Plasma runs it in `tessera-ui-qt/tests/runtime/undo.rs`, macOS in `tessera-ui-macos/tests/undo/undo_live.rs` (`native_loop`), Windows in `tessera-ui-windows/tests/smoke_winui/undo_live.rs`. |

## Subdirectories
| Directory | Purpose |
|---|---|
| `cli/` | Target `cli`: argument grammar and rendering (`cli.rs` with `cli/`), debug subcommands (`cli_debug.rs`) and Tier 3 black-box checks of the built `tessera` binary with `assert_cmd` + `predicates` (`behavior_cli.rs`). |
| `commands/` | Target `commands`: `commands_and_focus`, `commands_dispatch`, `minimize_effect`, `window_pick`, `window_decorations`, plus the saved-session, custom-layout, native-drop, reload-projection and HUD-controller modules. |
| `gnome/` | GNOME integration tests: extension handling, indicator channel, wiring, degraded preferences and debug info |
| `kde_and_x11/` | KWin script test without a live session |
| `layouts/` | Layout geometry, frame conciliation and per-workspace layouts. Target `layouts`; `main.rs` declares the modules |
| `licensing/` | Target `licensing`: profiles and their Pro gate, the local sync state and the check of the chosen sync folder (the sync follower against folders on disk is in the Pro extension; `license_gate.rs` reads production `src/` as text to pin the call sites that bypass the Pro gate, a recorded exception). |
| `lifecycle/` | Target `lifecycle`: `config`, `platform_dirs`, `observe_hardening`, errors, platform trust, the launcher contract and the full-screen live listing. |
| `macos/` | macOS session tests over the mock Accessibility client (`MockAxClient`, in `src/harness/unix/macos_ax.rs` of `tessera-app-test-support`) |
| `mcp/` | Target `mcp`: the daemon notifier (`mcp`). The `tessera mcp` bridge, listener and connection-audit suites and the MCP X-display smoke are in the Pro extension. |
| `preferences/` | Target `preferences`: `preferences_flow`, `ui_and_parity`, the preferences model, UI selection, tray and language wiring (`fake_application.rs` is the shared fake UI application). |
| `service_manager_fake/` | A fake service manager: the autostart paths the service integration tests share. It is a module, not a target; `tests/windows_and_platform.rs` declares it |
| `smoke_gnome/` | Live tests with the shipped GNOME Shell extension and the real `tessera` binary |
| `smoke_kwin/` | Live tests with the shipped KWin script and the real `tessera` binary |
| `smoke_macos/` | Monitor hotplug while Preferences is open |
| `smoke_windows/` | Live tests of the real `tessera` binary on an interactive Windows desktop |
| `smoke_xfwm4/` | Tier 4 tests on a private X display with xfwm4: the real adapter, the real `tessera` binary and the real GTK windows |
| `windows_and_platform/` | Platform-seam tests: backend selection, relaunch, service and autostart, the GUI executable, Windows look row and WinUI runtime staging. Included by `tests/windows_and_platform.rs` together with `service_manager_fake` |

## Tier 4 smoke targets
A test that needs a real session is `#[ignore]`d. Most live in a `smoke_*` target, one per physical resource; others are in the `lifecycle`, `preferences` and `preferences_session_live` targets. The `#[ignore]`d self-exec helpers stay where their parent test spawns them.

| Target | Resource | Modules |
|---|---|---|
| `smoke_xfwm4` | private X display with xfwm4 | `smoke_xfwm4/` (drag retile, mouse resize, preferences widgets, HUD remap, debug CLI against X, UI plugin loader) |
| `smoke_xfwm4_fullscreen`, `smoke_xfwm4_conciliation`, `smoke_xfwm4_gui` | same display, own process each (a failed run leaves windows behind) | `smoke_xfwm4/os_fullscreen_live.rs`, `conc_live_repro.rs`, the preferences widget suites, the UI parity/HUD/plugin suites |
| `smoke_gnome` | headless GNOME Shell with the extension | `smoke_gnome/` |
| `smoke_kwin` | `kwin_wayland --virtual` and the private bus | `smoke_kwin/` |
| `smoke_windows` / `smoke_macos` | interactive Windows / macOS desktop | `smoke_windows/`, `smoke_macos/` |

Run them with `cargo nextest run --locked -p tessera-app --profile tier4 --run-ignored only --test <target>` inside the matching live session. `smoke_macos_live_move` and `smoke_macos_live_main_pane` are not among them: Nextest finds no test there, and `cargo test --test <program> -- <case>` runs one case.

## For AI Agents

### Working In This Directory
- A new wiring test goes into the domain target of its subject: a `mod` line in `<domain>/main.rs`, or in the module file that groups its directory. A new target needs a new desktop family or a new real-session resource.
- Domain targets build and run on Linux, macOS and Windows. A test that needs a Unix-only item (a Unix socket, a signal, file modes) carries `#[cfg(unix)]` on the narrowest item with a one-line reason; that `cfg` names a platform limit, not an app branch.
- A test that opens a window runs only under a private X server and session bus. Live tests print `UNRUN` and return outside their session profile; a skipped test is not a pass. Never run them on the user's display or session bus.
- A new test must fail first for the behavior. Never weaken an assertion or mock the implementation to get green.
- macOS tests that need Accessibility use only the `app.tesseratiling.Smoke` bundle and the lock described in the root `AGENTS.md`.
- `cli/`: Run the binary with an isolated home and configuration directory, never the user's.
- `gnome/`: Live GNOME Shell tests and the libadwaita test are in `smoke_gnome/`. The extension is never installed in the user's session.
- `smoke_gnome/`: A test that prints `UNRUN` did not pass.
- `smoke_kwin/`: A test that prints `UNRUN` did not pass.
- `smoke_windows/`: A test that prints `UNRUN` did not pass.
- `smoke_xfwm4/`: These files are modules of the `smoke_xfwm4*` targets in `./`; see the target table in `AGENTS.md`. Never run them on the user's display.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test <target>` (target = domain, platform or smoke target above; narrow it with a filter such as `-E 'test(/^commands_dispatch::/)'`). All display-free targets: `cargo nextest run --locked -p tessera-app -E 'not binary(/smoke_/)'`. Window-opening targets: `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-app --test <target>`. `cargo test` runs only the `harness = false` targets.

## Dependencies

### Internal
`tessera_app`, `tessera_app_test_support` (harness, fixtures and fakes), `tessera_backend_test_support`, `tessera_ui_test_support`, `tessera_ui_linux_test_support` (GTK support), `tessera_backend`, `tessera_core`, `tessera_ui_gtk`, `tessera_ui_adwaita` (dev). No file is shared with `#[path]` across crates.

### External
`tempfile`, `futures-lite`, `gtk4`, `gdk4-x11`, `x11rb`, `serde_json`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
