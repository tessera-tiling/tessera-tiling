# crates/tessera-ui-adwaita/tests/support

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Fixtures of the integration tests, one file per concern. Targets include the file they need with `#[path = "../support/<file>.rs"]`; each entry module includes the files it uses the same way (all but `preferences_contributed.rs` include `base.rs`).

## Key Files
| File | Description |
|---|---|
| `a11y.rs, chrome.rs, loader.rs, narrow_width.rs, parity.rs, preferences.rs, preferences_contributed.rs, theme.rs` | Per-target entry modules. |
| `base.rs, child.rs, application.rs, windows.rs, widgets.rs, services.rs, models.rs` | Main-loop and widget helpers, a child-process runner, and window, application and model builders. |
| `en.rs, en_localizer.rs, en_with.rs` | English localizer helpers. |
| `looks.rs, each_look.rs, offered_looks.rs, peer_factory.rs` | Look construction and per-look iteration. |
| `env_profile.rs, env_skip.rs, env_tools.rs, test_env.rs, profiles.rs` | Display profiles and the UNRUN/skip lines for a missing display or tool. |
| `portal.rs, session_theme.rs, session_parity.rs, warnings.rs, pixels.rs, lines.rs` | Portal, theme, parity, GTK warning capture, pixel helpers and the lines a list draws across its rows. |
| `adaptive_width.rs, reset_confirmation.rs, tab_pages_release.rs, prefs_only.rs` | Fixtures for specific targets. |

## For AI Agents

### Working In This Directory
Fixtures only; assertions of behaviour belong in the target that owns them. A missing libadwaita is reported as UNRUN through `libadwaita_or_unrun` of `tessera-ui-linux-test-support`, never as a pass.

### Testing Requirements
No target of its own; covered by every `--test` target of the crate.

## Dependencies

### Internal
`tessera-ui-adwaita`, `tessera-ui-linux-test-support`, `tessera-ui-test-support`, `tessera-ui`, `tessera-i18n`.

### External
`gtk4`, `gdk4-x11`, `x11rb`, `zbus`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
