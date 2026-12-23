# crates/tessera-app/src/extensions

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-23 · **Updated:** 2026-12-23

## Purpose
The ports that `../extensions.rs` offers to an extension build. The core build fills each with a Null Object.

## Key Files
| File | Description |
|---|---|
| `context_profiles.rs` | The follower that answers which context profile is in force (`ContextProfilePort`, `NoContextProfiles`). |
| `custom_layouts.rs` | The user's scripts and their evaluations behind one engine that the session drives (`CustomLayoutPort`, `NoCustomLayouts`). |
| `mcp_listener.rs` | The MCP listener of one session (`McpListenerPort`, `NoMcpListener`, `McpUnavailable`). |
| `pages.rs` | The state and changes of the Preferences pages an extension contributes (`PagePort`, `PageHost`, `NoPages`). |

## For AI Agents

### Working In This Directory
- The session keeps the decisions; an engine behind a port owns its own state.
- The core never reads the state or change of a contributed page.
- The Pro implementations are in `crates/tessera-pro/` (Elastic License 2.0); do not move them into this GPL crate.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test commands --test licensing`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
