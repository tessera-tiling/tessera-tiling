# crates/tessera-ui/src/preferences/debug/report

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Pieces of the debug report: untranslated codes and the Markdown sections.

## Key Files
| File | Description |
|---|---|
| `codes.rs` | Free-text values percent-encoded after path redaction and the one-line diagnostic snapshot |
| `sections.rs` | One function per Markdown heading of the full report |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id). Free text is redacted before it is encoded.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_a) and test(/^debug_report_redaction::/)) or (binary(=ui_b) and test(/^diagnostics::/))'`.

## Dependencies

### Internal
`crate::redact`.

### External
`percent-encoding`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
