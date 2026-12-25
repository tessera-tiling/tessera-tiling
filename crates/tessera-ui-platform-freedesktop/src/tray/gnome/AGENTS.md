# crates/tessera-ui-platform-freedesktop/src/tray/gnome

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The data of the GNOME panel indicator: what the extension draws and the wire items of its menu.

## Key Files
| File | Description |
|---|---|
| `model.rs` | `IndicatorKind`, `IndicatorItem`, `IndicatorPublish` and what `tessera-ui` checks of them against the channel's limits; neutral strings and numbers that serialize to the extension JSON payload. |
| `wire.rs` | The neutral menu tree flattened into the wire items the extension draws. |

## For AI Agents

### Working In This Directory
- The limits come from the channel (`ShellIndicatorChannel::limits`), which the composition root builds from `tessera-backend`; this crate holds none of its own.
- Entries arrive already localized; do not pick Fluent ids here.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui-platform-freedesktop --lib` and `--test gnome_indicator_provider`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
