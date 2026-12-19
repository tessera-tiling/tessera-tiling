# crates/tessera-backend-x11/tests/support_live

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Window and helpers that the live decoration tests share.

## Key Files
| File | Description |
|---|---|
| `decorations_fixture.rs` | Fixture shared by `live_decorations.rs` and `live_decorations_refusals.rs` |

## For AI Agents

### Working In This Directory
Pulled in by the two live decoration tests; not a test target itself. Run those tests only inside the isolated X display harness.

### Testing Requirements
`cargo nextest run --locked -p tessera-backend-x11 --test smoke_x11 live_decorations --run-ignored only` inside the `x11` live session.

## Dependencies

### Internal
`../common/`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
