# crates/tessera-ui/src/preferences/pages/about

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
Parts of the About page tree (`../about.rs`).

## Key Files
| File | Description |
|---|---|
| `identity.rs` | The identity card: version, build and the facts the session states |
| `diagnostics.rs` | The state of the session, divergences and warnings |
| `folds.rs` | The folds of the page: `FoldKey`, their ids and the fold node |
| `actions.rs` | The buttons of the page and the anchors of their actions |
| `health.rs` | The health strip: hidden controls, capabilities and the integration group |

## For AI Agents
- Pure data and rules; no toolkit widget, OS handle or platform `cfg`.
- Tests: `cargo nextest run --locked -p tessera-ui -E 'binary(=ui_a) and test(/^pages_about::/)'`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
