# crates/tessera-backend-macos/tests/smoke_macos_live

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Live smokes that need `NSScreen`, `NSWindow` or the Accessibility client on the process main thread. `main.rs` is the single runner (`[[test]] name = "macos_live"`, `harness = false`, `test = false`, so `cargo test` skips it).

## Key Files
| File | Description |
|---|---|
| `main.rs` | Runner executing the cases on the main thread |
| `macos_displays_live.rs` | Real `NSScreen`/CoreGraphics check of `AxClient::displays` |
| `macos_screen_windows_live.rs` | Real `CGWindowListCopyWindowInfo` check of `AxClient::screen_windows` |
| `macos_fullscreen_live.rs` | Real native fullscreen on a window of a child process; with `TESSERA_LIVE_SCENARIO=fixed_width`, a window of fixed width in a wider and taller tile |
| `macos_reconcile_probe.rs` | Measurement, not a test: the time of each step from a window event to a confirmed frame |
| `probe_limits.rs` | The limits of a quiet probe run and its verdict; `../probe_limits.rs` tests it |
| `macos_client_limits.rs` | Measurement, not a test: the smallest and largest window size of a real client, on an instance the run starts itself |
| `client_limits.rs` | What that run asks for and what the answers prove, without any reads (tested in `../src_units/client_limits.rs`) |
| `macos_input_source_live.rs` | Real input source switch: the key code of a text chord follows the layout; needs `TESSERA_INPUT_SOURCE_LIVE=1` |

## Reconcile probe

A change of the path from a window event to a confirmed frame records a run before and after it, with the load average of each `STAT` line.

- `TESSERA_RECONCILE_PROBE=read` opens no window: inventory reads (`A1` to `A3`), idle ticks (`I`) and a fresh tick (`F`). Run it with `.github/workflows/packages/macos/smoke-test-runner.sh <macos_live binary> macos_reconcile_probe --exact`. The line `macos_reconcile_probe: ok` is the verdict; the exit status is not.
- `TESSERA_RECONCILE_PROBE=quiet` with `TESSERA_SMOKE_BACKGROUND=1`, by the same runner, measures beside a person: a new window (`C`), an application start (`D`), a window while one application never answers (`C`) and a pointer at rest (`H`). It reads only its own test applications. They are accessory applications, so an installed Tessera does not list them. Their windows are transparent, open behind all others and take no clicks. Every application ends when the probe ends, and after 150 seconds at the latest. It writes no frame and does not move the pointer.
- `.github/workflows/packages/macos/reconcile-probe.sh <macos_live binary>` runs everything. It opens windows and an application that never answers, which delays a running Tessera, so it needs the agreement of the person at the machine.

A quiet run fails when it breaks a limit of `probe_limits.rs`, and is `UNRUN` while a compiler or a linker runs. The other modes only print times. Two more budgets for them:

| Line | Budget |
|---|---|
| `C quiet frame write to confirmation ms` | median at most 10 |
| `I ticks over 5 ms` | 0 without an inventory |

`H` asks the window server for one window, and the product asks for all windows on the screen. So a green `H` does not prove the 5 ms budget of the product.

## Client size limits

`TESSERA_CLIENT_LIMITS=spotify` (or `whatsapp`) with `TESSERA_SMOKE_BACKGROUND=1`, by `.github/workflows/packages/macos/smoke-test-runner.sh <macos_live binary> macos_client_limits --exact`, opens a visible window of the client, so it needs the agreement of the person at the machine.

- It changes the size of that window only. `TESSERA_CLIENT_LIMITS_MOVE=1` also lets it move the window to the corner of the work area, for larger sizes.
- It does not run, and says why, without the Accessibility permission, outside the signed Smoke bundle, while a Tessera or another tiler runs, while the client already runs, or when the client does not use the private directories. A client in the App Sandbox never does, so it is not started.
- `STEP` is one request and the size the window came to rest at. `BOUND` is `At` only when different requests beyond that size all came to rest at it, twice each.
- The runner script ends with 0 only when the case passed, and with 3 when it did not run.

## For AI Agents

### Working In This Directory
Run only in the signed `app.tesseratiling.Smoke` bundle under `lockf -k /tmp/tessera-mac-ax.lock`, never from a bare terminal or with an ad-hoc signed bundle. These modules opt into `unsafe`.

### Testing Requirements
`cargo test -p tessera-backend-macos --test macos_live -- <case>` inside the bundle, in a logged-in session. Without the full name of one case nothing starts. `macos_active_window_live`, `macos_client_limits`, `macos_fullscreen_live`, `macos_input_source_live` and the full run of the reconcile probe also need `TESSERA_DISPOSABLE_DESKTOP=1`: nobody works on this desktop.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
