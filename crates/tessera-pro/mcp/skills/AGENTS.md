# crates/tessera-pro/mcp/skills

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
The agent skill documents Tessera serves as `skill://` resources. They are embedded at compile time by `../src/skills.rs` (`include_bytes!`), so a file added here must also be listed there to be served.

## Subdirectories
| Directory | Purpose |
|---|---|
| `tessera-layout-authoring/` | Writing and debugging custom JavaScript layouts (see `tessera-layout-authoring/AGENTS.md`) |
| `tessera-rules-and-troubleshooting/` | Window rules, misbehaving windows and tuning (see `tessera-rules-and-troubleshooting/AGENTS.md`) |
| `tessera-window-management/` | Inspecting the window tree and moving, focusing, floating, sticking and swapping windows (see `tessera-window-management/AGENTS.md`) |

## For AI Agents

### Working In This Directory
- Each skill is a directory holding `SKILL.md` with YAML frontmatter (`name`, `description`, `license`); the `name` matches the directory.
- Skill text may only name tools that exist in `../src/tools/registry.rs`.
- The skills describe the MCP read and mutation tools; they never instruct an agent to change the configuration through MCP.

### Testing Requirements
`cargo nextest run --locked -p tessera-mcp --test mcp_behavior skills_protocol::`.

### Common Patterns
Markdown with a `Tool:` line listing the tools a section uses.

## Dependencies

### Internal
Embedded by `tessera-mcp` `src/skills.rs`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
