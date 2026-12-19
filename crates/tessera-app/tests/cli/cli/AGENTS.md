# crates/tessera-app/tests/cli

**Parent context:** `../../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Command-line tests: grammar, help and version output, completions, localization contracts and the real binary's behavior without a window manager. Included by `tests/cli.rs`.

## Key Files
| File | Description |
|---|---|
| `cli_args.rs, cli_args_native.rs, cli_flags.rs` | Argument grammar and flags. |
| `cli_and_help_localization_contract.rs` | Help text in the active language. |
| `cli_completions.rs, cli_version.rs, cli_parity.rs` | Completions, version and parity checks. |
| `cli_debug_info_kwin_verified.rs, cli_debug_info_no_wm.rs, debug_cli_orders.rs` | `--debug-info` and debug subcommand output. |
| `click_picker.rs` | Click picker CLI behavior. |
| `license.rs`, `layout_gate.rs` | `tessera license` against a temporary key file and a fake daemon socket; the Pro gate of `tessera layout`. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli cli::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `common` (`../common/`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
