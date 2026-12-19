# crates/tessera-ui-adwaita/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
Fixtures of the integration tests, one file per concern. Targets include the file they need with `#[path = "../support/<file>.rs"]`; `mod.rs` aggregates `base`, `env_tools`, `libadwaita_unrun`, `adwaita_look` and `probe`.

## Key Files
| File | Description |
|---|---|
| `mod.rs` | Aggregates `base`, `libadwaita_unrun`, `env_tools` (as `test_env`), `adwaita_look`, `probe`. |
| `a11y.rs, chrome.rs, loader.rs, narrow_width.rs, parity.rs, preferences.rs, preferences_contributed.rs, theme.rs` | Per-target entry modules. |
| `base.rs, child.rs, application.rs, windows.rs, widgets.rs, services.rs, models.rs` | Window, application, widget and model builders. |
| `en.rs, en_localizer.rs, en_with.rs` | English localizer helpers. |
| `adwaita_look.rs, looks.rs, each_look.rs, offered_looks.rs, peer_factory.rs, profiles.rs` | Look construction and per-look iteration. |
| `env_profile.rs, env_skip.rs, env_tools.rs, test_env.rs, libadwaita_unrun.rs` | Environment expectations and the UNRUN/skip rule for a missing libadwaita. |
| `portal.rs, session_theme.rs, session_parity.rs, warnings.rs, pixels.rs, lines.rs` | Portal, theme, parity, GTK warning capture, pixel helpers and the lines a list draws across its rows. |
| `adaptive_width.rs, reset_confirmation.rs, tab_pages_release.rs, prefs_only.rs, probe.rs` | Fixtures for specific targets. |

## For AI Agents

### Working In This Directory
Fixtures only; assertions of behaviour belong in the target that owns them. A missing libadwaita is reported as UNRUN through `libadwaita_unrun`, never as a pass.

### Testing Requirements
No target of its own; covered by every `--test` target of the crate.

## Dependencies

### Internal
`tessera-ui-adwaita`, `tessera-ui-test-support`, `tessera-ui`, `tessera-i18n`.

### External
`gtk4`, `gdk4-x11`, `x11rb`, `zbus`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
