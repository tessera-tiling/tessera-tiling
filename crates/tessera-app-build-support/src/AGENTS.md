# crates/tessera-app-build-support/src

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Code that the build scripts of the executables run and that tests call.

## Key Files
| File | Description |
|---|---|
| `lib.rs` | Crate root of the two build helper modules |
| `windows_resources.rs` | `embed` puts the icon, manifest and VERSIONINFO of `tessera-app` into Windows executables and stages the WinUI runtime |
| `winui_runtime.rs` | Stages the pinned self-contained Windows App Runtime named by `runtime.lock` beside the executables |

## For AI Agents
- Test through `cargo nextest run --locked -p tessera-app --test windows_and_platform`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
