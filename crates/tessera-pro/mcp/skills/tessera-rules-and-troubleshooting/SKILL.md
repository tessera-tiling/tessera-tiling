---
name: tessera-rules-and-troubleshooting
description: Configure Tessera window rules, detect misbehaving windows and tune tiling using the Tessera MCP read tools.
license: LicenseRef-Tessera-EULA
---

# Tessera rules and troubleshooting

Use this when a window is not tiled as expected, an application should always float or land on a workspace, or the layout feels wrong.

## Find out what Tessera sees

Tool: `list_windows`, `get_active_window`, `get_capabilities`, `get_reconciliation`

1. `list_windows`: look at the suspect window's `class`, `instance`, `floating`, `sticky`, `minimized`, `off_space` (on another macOS Space, not on screen; `frame` is stale), `fullscreen`, `workspace`, `output` and `frame`. Fullscreen, minimized and sticky windows are not tiled like ordinary ones. A window missing from the list is not managed (docks, desktops, splash screens, modal and fixed-size windows are left alone). Titles are not exposed here.
2. `get_capabilities`: a facet the backend cannot observe or apply explains `unsupported` outcomes. Read the sentence in `detail` and do not retry those.
3. `get_reconciliation`: shows where an observed window frame differs from what Tessera asked for. A window manager that does not honour the requested frame shows up here as a divergence, not as a failed tool call.
4. Read the resources `tessera://session/rules` and `tessera://config/current` for the rules and preferences in effect. Window title patterns in the rules are redacted (`<redacted>`); only their count is shown. If the user's allow-list does not name a resource by its exact URI it is not listed and reading it fails with `policy_denied`; a full daemon queue answers `busy` and a daemon that does not answer is refused with `unavailable`. Say so instead of retrying in a loop, and ask the user to allow the resource or to paste the configuration.

If the user can run commands, `tessera debug windows` lists managed and unmanaged windows with an `UNMANAGED_REASON` (`non_tileable_type`, `modal`, `fixed_size`); `tessera debug apps` lists the class names to use in rules; `xprop WM_CLASS` followed by a click on the window shows the class too.

## Rules you can suggest

You cannot edit the configuration through the MCP tools. Tell the user what to add to `tessera.yml` (or the Floating and Layouts panes of the preferences window).

- Float an application: add its `WM_CLASS` class or instance to `floating:`. Matching is case-insensitive and `*` stands for any run of characters. Either string can match.
- Float only some windows of an application: add `window-titles:` with regular expressions. They are not anchored and are case-sensitive; a glob like `Mail*` is reported as a legacy glob, never converted.
- Structured form: `identity:` (`wm_class`, `bundle_id`, `process_name`, `app_user_model_id`) with an optional `role:` (`normal`, `dialog`, `modal`, `desktop`, `dock`, `splash`).
- `floating-is-blacklist: false` inverts the list: only listed applications are tiled.
- Send an application to a workspace when its windows appear: `workspace-assignments:` entries with `id`, optional `window-titles` and a zero-based `workspace`. Rules are tried in list order and the first match decides. They apply to windows that appear after the rule exists; open windows and sticky windows are not moved.

To act on one window now, without a rule, use `set_window_floating`, `set_window_sticky` or `move_window_to_workspace`.

Tool: `set_window_floating`, `set_window_sticky`, `move_window_to_workspace`

## Tuning

Tool: `get_tiling_state`, `set_main_ratio`, `adjust_main_pane`, `cycle_layout`, `select_layout`

- `set_main_ratio` accepts 0.05 through 0.95; `adjust_main_pane` grows or shrinks by the configured step.
- By default each workspace remembers its own layout and ratio (`per-workspace-layouts: true`), so a change applies to the workspace you are on.
- Always confirm with the `state` in the outcome. Report only `confirmed` or `no_change` as success; `unconfirmed` means read again first.

## What to tell the user when you cannot fix it

Say which tool or resource you used, what it showed, and what they should change in the configuration. Do not claim a rule is active until a window that appeared after the change behaves differently.
