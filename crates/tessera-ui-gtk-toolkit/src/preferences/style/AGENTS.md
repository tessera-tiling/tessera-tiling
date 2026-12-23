# crates/tessera-ui-gtk-toolkit/src/preferences/style

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-11

## Purpose
The colours the Preferences window pins for its own chrome (sidebar, selected section, focus ring, shortcut hint, unsaved-edit banner) and the CSS that applies them. Neutral colours are the GTK theme's named colours and tints of its text; teal, seal tint, toast and failure border come from the core, per scheme.

## Key Files
| File | Description |
|---|---|
| `palette.rs` | `Palette` and `GtkThemePalette`: theme named colours, text tints and the core's drawn colours; `live_accent`. No hex of design is spelled here. |
| `rules.rs` | The CSS of one scheme: `rules`, `xfce_rules`, `text_safe_ring`. |
| `scheme.rs` | Dark scheme handling: `GtkEnvironmentAppearance`, `set_provider_dark`, `is_dark`, `install`, `fallback_theme_colors`. |
| `legible_accent.rs` | Moves the system accent to 3:1 on the core surfaces via `tessera_ui::accent::painted_accent` (`rules`, `install`). |
| `badge_ink.rs` | Moves the text of the conflict badge to 4.5:1 on the fills it is painted on, via `tessera_ui::accent::legible_text`. |
| `contrast.rs` | Stronger lines and secondary text while the GTK settings or the provider ask for more contrast (`set_provider_high_contrast`). |
| `user_accent.rs` | Installs the user accent while the core holds one; empty when none is in force. |
| `segmented_search.rs` | Greybird (XFCE) look of the segmented filter, entry, fold card and current-area card (`xfce_segmented_rules`); uses `@theme_*` names. |

## For AI Agents

### Working In This Directory
- Take every value from the core's drawn values or the theme's named colours; do not spell a design hex or size.
- XFCE rules paint with `@theme_*` names so a theme switch repaints; they decide no size or spacing.
- Style classes (`WINDOW_CLASS`, `XFCE_CLASS`, `XFCE_TOOLBAR_CLASS`) are defined in `../style.rs`.

### Testing Requirements
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test preferences_window --test preferences_settings --test-threads 1`.
- Do not write tests whose only oracle is a CSS class name.

## Dependencies

### Internal
- `tessera-ui` (`accent`, `DrawnValues`, `SchemeChoice`), `tessera-ui-tables`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
