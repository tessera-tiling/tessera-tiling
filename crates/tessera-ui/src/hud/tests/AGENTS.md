# crates/tessera-ui/src/hud/tests

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Unit tests of the HUD module, declared from `../tests.rs` under `#[cfg(test)]`.

## Key Files
| File | Description |
|---|---|
| `card.rs` | Tests of `HudColor` and its unit-channel conversion |
| `message.rs` | Tests of `HudMessage` and `hud_text` |
| `notice.rs` | Tests of `HudNotice` and `HudPlacement` |

## For AI Agents

### Working In This Directory
Tests only. Add a file here and a `mod` line in `../tests.rs`. Test Tessera's behaviour, never source text.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui --lib hud::tests`.

## Dependencies

### Internal
`super` (the `hud` module).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
