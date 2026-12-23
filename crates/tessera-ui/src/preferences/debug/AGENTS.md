# crates/tessera-ui/src/preferences/debug

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The redacted, paste-safe diagnostic report of the Debug tab and the restore-layouts confirmation prompt.

## Key Files
| File | Description |
|---|---|
| `../debug.rs` | `BackendFacts`, `CapabilityState`, `DebugRuntimeFacts`, `NATIVE_DRAG_TILING` |
| `recovery.rs` | `ResetLayoutsConfirmation`, `reset_layouts_prompt`, `RESET_LAYOUTS_DONE_ID` |
| `report.rs` | The copyable Markdown report; absolute paths redacted at the point of emission |

## Subdirectories
| Directory | Purpose |
|---|---|
| `report/` | Report codes and sections (see `report/AGENTS.md`) |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Report text is plain Markdown with untranslated codes; every path goes through `crate::redact`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^debug_report_backend::/)) or (binary(=ui_a) and test(/^debug_report_redaction::/)) or (binary(=ui_a) and test(/^debug_runtime_facts_injected::/)) or (binary(=ui_b) and test(/^diagnostics::/))'`.

## Dependencies

### Internal
`crate::redact`, `crate::preferences`, `tessera-i18n`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
