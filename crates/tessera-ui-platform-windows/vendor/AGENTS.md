# Windows vendor dependencies

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Vendored pre-release Rust crates used by the Windows UI crates. They live under `tessera-ui-platform-windows` and are consumed by path. Edit them minimally and keep them traceable to their upstream.

## Subdirectories
| Directory | Purpose |
|---|---|
| `windows-reactor-pre/` | Vendored `windows-reactor-pre` 0.108.0 (WinUI 3 reactor) with a reviewed patch, wired in through `[patch.crates-io]` in the root `Cargo.toml` (see `windows-reactor-pre/AGENTS.md`) |
| `winappsdk-notifications/` | Generated `Microsoft.Windows.AppNotifications` bindings, a path dependency of `tessera-ui-platform-windows` (see `winappsdk-notifications/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Do not reformat, refactor or modernize vendored code. Keep each change small and record in the crate's header or description what differs from upstream, so it can be re-applied or dropped.
- Charter rules for `crates/` do not apply here, but the repository-wide rules do: never use private Win32 or COM APIs.
- A new vendored crate needs a license file or license field that matches its source, and the dependency rules of the root `AGENTS.md` (`cargo deny check`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
