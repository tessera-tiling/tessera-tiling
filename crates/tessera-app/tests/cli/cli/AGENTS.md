# crates/tessera-app/tests/cli/cli

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Command-line tests: grammar, help and version output, completions, localization contracts and the real binary's behavior without a window manager. Included by `tests/cli/cli.rs` (target `cli`).

## Key Files
| File | Description |
|---|---|
| `cli_args.rs, cli_args_native.rs, cli_flags.rs` | Argument grammar and flags. |
| `cli_and_help_localization_contract.rs` | Help text in the active language. |
| `cli_completions.rs, cli_version.rs, cli_parity.rs` | Completions, version and parity checks. |
| `debug_cli_orders.rs` | `tessera debug` shows the conciliator's orders as the daemon reports them. |
| `click_picker.rs` | Click picker CLI behavior. |
| `layout_gate.rs` | `tessera layout new`, `check` and `watch` need the custom-layout engine; `layout suggest` is free. |
| `layout_suggest.rs` | `tessera layout suggest`: argument parsing, the per-output report and `--apply`. |
| `profile_args.rs` | `tessera profile list\|status\|use <name>\|auto`: each verb is a mode and `--json` is accepted. |
| `session_args.rs` | `tessera session save\|restore\|list\|show\|delete\|rename`: each verb is a mode and `--json` is accepted. |

## For AI Agents

### Working In This Directory
Test-only directory. Add a file here and register it in the target file named under Testing Requirements.

### Testing Requirements
`cargo nextest run --locked -p tessera-app --test cli cli::`.

## Dependencies

### Internal
`tessera_app`, `tessera_backend`, `tessera_core`, `tessera_app_test_support::harness` (imported as `common`).

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
