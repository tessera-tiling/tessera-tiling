# crates/tessera-ui-gtk-toolkit/tests/a11y

**Parent context:** `../AGENTS.md`
**Generated:** 2026-12-11 · **Updated:** 2026-12-23

## Purpose
Accessibility behaviour of the Preferences window: accessible names, roles, the AT-SPI tree, focus of real flows and announcements.

## Key Files
| File | Description |
|---|---|
| ``main.rs`` | Test target root; declares the modules. |
| ``a11y_click_picker_focus.rs`` | Focus after the click picker. |
| ``a11y_explicit_accessible_names.rs`` | Explicit accessible names. |
| ``a11y_feedback_retry.rs`` | Feedback and retry announcements. |
| ``a11y_focus_handed_off_a_removed_region.rs`` | Focus moves off a region that leaves the window. |
| ``a11y_focus_kept_when_a_control_disables.rs`` | Focus survives a control disabling. |
| ``a11y_roles_and_names_audit.rs`` | Roles and names audit of the pages. |
| ``a11y_sidebar_scroll.rs`` | Sidebar scrolling. |
| ``atspi_tree_probe.rs`` | Reads the AT-SPI tree. |
| ``preferences_a11y_keyboard.rs`` | Keyboard operation. |

## For AI Agents

### Working In This Directory
- Add a new file as a `mod` line in `main.rs`; one test target, one `mod` per area.
- Tests open real windows, so run them only under a private X server and session bus. Assert on behaviour, not source text or CSS class names alone.

### Testing Requirements
Test target: `tests/a11y/main.rs` (it `mod`s every file here).
- `xvfb-run -a dbus-run-session -- cargo nextest run --locked -p tessera-ui-gtk-toolkit --test a11y --test-threads 1`

## Dependencies

### Internal
- `tessera-ui-gtk-toolkit` public API, `tests/support/` (included through `#[path = "../support/mod.rs"]`), `tessera-ui` and `tessera-ui-test-support`.

### External
- `gtk4`.

## Manual Notes

Notes under this heading are written by humans and preserved on regeneration.
