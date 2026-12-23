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
| `macos_fullscreen_live.rs` | Real native fullscreen on a window of a child process |
| `macos_reconcile_probe.rs` | Measurement, not a test: the time of each step from a window event to a confirmed frame |
| `macos_input_source_live.rs` | Real input source switch: the key code of a text chord follows the layout; needs `TESSERA_INPUT_SOURCE_LIVE=1` |

## Reconcile probe

A change of the path from a window event to a confirmed frame records a run before and after it, with the load average of each `STAT` line.

- `TESSERA_RECONCILE_PROBE=read` opens no window: inventory reads (`A1` to `A3`), idle ticks (`I`) and a fresh tick (`F`). Run it with `.github/workflows/packages/macos/smoke-test-runner.sh <macos_live binary> macos_reconcile_probe --exact`. The line `macos_reconcile_probe: ok` is the verdict; the exit status is not.
- `.github/workflows/packages/macos/reconcile-probe.sh <macos_live binary>` runs everything. It opens windows and an application that never answers, which delays a running Tessera, so it needs the agreement of the person at the machine.

| Line | Budget |
|---|---|
| `C quiet open to snapshot ms`, `D quiet first window shown to snapshot ms` | median at most 150 |
| `C one app never answers open to snapshot ms` | p90 at most 150 |
| `C one app never answers open to event ms` | max at most 100 |
| `C quiet frame write to confirmation ms` | median at most 10 |
| `I ticks over 5 ms` | 0 without an inventory |

## For AI Agents

### Working In This Directory
Run only in the signed `app.tesseratiling.Smoke` bundle under `lockf -k /tmp/tessera-mac-ax.lock`, never from a bare terminal or with an ad-hoc signed bundle. These modules opt into `unsafe`.

### Testing Requirements
`cargo test -p tessera-backend-macos --test macos_live` inside the bundle, in a logged-in session.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
