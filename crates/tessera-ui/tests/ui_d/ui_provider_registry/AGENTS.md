# crates/tessera-ui/tests/ui_provider_registry

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The UI provider registry with fake providers only (no toolkit, no display): the selection chain, forced choices, the reasons recorded for each provider passed over, and the last-resort rule. The directory is one integration-test target named `ui_provider_registry` (`main.rs` is the root).

## Key Files
| File | Description |
|---|---|
| `selection.rs` | Selection chain and forced choice |
| `last_resort.rs` | A provider of another desktop serves only when nothing that matches opens, never when not installed |

## For AI Agents

### Working In This Directory
Tests check Tessera's own behaviour through the public `tessera_ui` API; never read source files or documentation as text. Test text and expected values are independent of the implementation.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^ui_provider_registry::/))'`.

## Dependencies

### Internal
`tessera-ui::{hud, provider}`, shared `../common/fake_provider.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
