# crates/tessera-ui-test-support/tests/src_units

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-24

## Purpose

Tests of the shared checks: a conforming double passes and a double that breaks a rule fails. Also tests of the fake extension.

## Key Files

| File | Description |
|---|---|
| `main.rs` | Target root: declares the five modules (the fifth, `style_overrides.rs`, checks that each toolkit table differs from the core value only with a listed reason) |
| `behavior.rs` | The shared behavior suites against provider doubles |
| `extension.rs` | A fake extension's section, page, tray entry and icon reach the core surfaces |
| `invariants.rs` | The layout invariants against fake inventories |
| `peers.rs` | The peer conformance harness against fake providers |
| `wrapped_parts.rs` | The rule for the link beside the drag modifier against good and broken rows |

## For AI Agents

`cargo nextest run --locked -p tessera-ui-test-support --test src_units`

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
