# crates/tessera-ui/src/provider

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The UI provider contract and registry: which toolkit draws the interface of a run, how a provider answers a probe, how a selection is explained, and the platform and session facts the probes read.

## Key Files
| File | Description |
|---|---|
| `../provider.rs` | `UiLook`, `UI_LOOKS` |
| `probe.rs` | `UiProviderFactory`, `UiProbe`, `UiUnavailableReason`, `LocationFault` |
| `registry.rs` | `UiRegistry`: compiled-in providers and the selection among them |
| `selection.rs` | `UiSelection`, `UiChoice`, `UiFallback`, `UiForcedBy`, `UI_OVERRIDE_VARIABLE`, `UI_STYLE_KEY` |
| `session.rs` | `UiSessionFacts`: what the session environment says, as a value |
| `platform.rs` | `Platform`, `DesktopToolkit`, `session_terms`, `desktop_limits` |
| `design.rs` | `Design`: the system whose look the drawn values take |
| `id.rs` | `UiProviderId` |

## For AI Agents

### Working In This Directory
The crate charter (`crates/tessera-ui/AGENTS.md`) applies: pure data and rules, no toolkit widget or OS handle, no platform `cfg`, no environment reads, no hardcoded user-facing strings (text is a `tessera-i18n` message id).
- Session and environment facts arrive as values (`UiSessionFacts`) injected by `tessera-app`; this directory never reads the environment. `UI_OVERRIDE_VARIABLE` is only a name.
- `Platform` is data; add a variant here, then the table entries in `tessera-ui-tables`.

### Testing Requirements
`cargo nextest run --locked -p tessera-ui -E '(binary(=ui_d) and test(/^ui_provider_registry::/)) or (binary(=ui_a) and test(/^provider_selection::/)) or (binary(=ui_a) and test(/^platform_policy::/)) or (binary(=ui_b) and test(/^session_terms_platform::/)) or (binary(=ui_b) and test(/^neutral_ui_model_and_provider_registry_parity::/))'`.

## Dependencies

### Internal
`crate::application`, `crate::toolkit`, `tessera-i18n`.

### External
`thiserror`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
