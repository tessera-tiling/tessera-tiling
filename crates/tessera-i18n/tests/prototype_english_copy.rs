// SPDX-License-Identifier: GPL-3.0-or-later
//! The English catalog holds the prototype's own English text for the
//! Preferences copy, so an audit compares like with like.

use rstest::rstest;
use tessera_i18n::{FluentArgs, Localizer};

#[rstest]
#[case::about_description(
    "ui-header-desc-about",
    "Version, what this system supports, and what to do if something does not work."
)]
#[case::rules_description(
    "ui-header-desc-rules",
    "What to do with windows as they open. Nothing moves right now unless you ask."
)]
#[case::shortcuts_description(
    "ui-header-desc-shortcuts",
    "Every Tessera command can have a shortcut. Search by action or key; recording happens inline."
)]
#[case::focus_follows_mouse(
    "ui-tooltip-focus-follows-mouse",
    "Moving the mouse over a window changes where you type."
)]
#[case::pointer_warp(
    "ui-tooltip-mouse-follows-focus",
    "When switching windows with the keyboard, the pointer moves to its center."
)]
#[case::shortcut_guide("ui-shortcuts-cheat-sheet", "Shortcut guide")]
#[case::layouts_folder(
    "ui-layouts-folder-hint",
    "Layout scripts live in this folder and appear under “Add layout”."
)]
#[case::max_count(
    "ui-tooltip-window-max-count",
    "Maximum number of arranged windows at once."
)]
#[case::min_height(
    "ui-tooltip-window-minimum-height",
    "Minimum threshold for an arranged window."
)]
#[case::min_width(
    "ui-tooltip-window-minimum-width",
    "Minimum threshold for an arranged window. To float small windows, see Rules → Float small windows."
)]
#[case::overflow("ui-overflow-policy-help", "What to do with extra windows.")]
#[case::new_windows(
    "ui-tooltip-new-windows-to-main",
    "New windows enter the main region of the layout."
)]
#[case::copy_about("ui-button-about-copy", "Copy version & environment")]
#[case::tall_layout(
    "ui-layout-tall-description",
    "The main window stays on the left; remaining windows stack on the right."
)]
#[case::four_columns_left(
    "ui-layout-four-column-left-description",
    "Four columns, with the main window in the second one."
)]
#[case::four_columns_right(
    "ui-layout-four-column-right-description",
    "Four columns, with the main window in the third one."
)]
#[case::main_area_heading("ui-layouts-main-area", "Main pane")]
#[case::layouts_move("ui-layouts-move", "Move…")]
#[case::main_pane_count("ui-label-main-pane-count", "Windows in main pane")]
#[case::exceptions_title("ui-rules-exceptions-title", "Exceptions to default")]
#[case::exceptions_hint(
    "ui-rules-exceptions-hint",
    "Windows that behave opposite to the default below."
)]
#[case::language("ui-tooltip-language", "Automatic follows the system language.")]
#[case::tray(
    "ui-tooltip-show-tray-icon",
    "Without the icon, open Tessera from the application menu."
)]
#[case::restore(
    "ui-tooltip-restore-layouts-on-launch",
    "Restores the arrangement from the last session."
)]
#[case::initial_layout(
    "ui-tooltip-initial-layout",
    "Used when there is no remembered layout."
)]
#[case::resizes(
    "ui-tooltip-mouse-resizes-windows",
    "The split between windows follows your drag."
)]
#[case::swaps(
    "ui-tooltip-mouse-swaps-windows",
    "Dropping onto another window swaps both."
)]
#[case::margins("ui-tooltip-window-margins", "Turning off preserves your chosen size.")]
#[case::padding(
    "ui-tooltip-padding-sides",
    "To leave room for a bar or panel on one side only."
)]
#[case::resize_interval(
    "ui-tooltip-window-resize-interval",
    "How much each shortcut expands or shrinks the main pane."
)]
#[case::float_hint(
    "ui-rules-mode-float-unlisted-hint",
    "Stay free, except for exceptions."
)]
#[case::tile_hint(
    "ui-rules-mode-tile-unlisted-hint",
    "Join the layout, except for exceptions."
)]
#[case::small_windows(
    "ui-tooltip-float-small-windows",
    "Applies to any application. Both width and height must be below the threshold. The minimum to arrange is in Layouts → Minimum width and height."
)]
#[case::open_in_workspace("ui-rules-area-title", "Open in workspace")]
#[case::ui_style("ui-tooltip-ui-style", "The widget toolkit used in this window.")]
#[case::ignore_menu_bar(
    "ui-tooltip-ignore-menu-bar",
    "Windows may appear under system panels and bars."
)]
#[case::per_workspace("ui-help-workspace-layouts", "Each workspace keeps its own selection.")]
#[case::swaps_label(
    "ui-label-mouse-swaps-windows",
    "Swap positions when dragging a window"
)]
#[case::pointer_warp_label("ui-label-mouse-follows-focus", "Move pointer to focused window")]
#[case::focus_label("ui-label-focus-follows-mouse", "Focus window under pointer")]
#[case::resize_label("ui-label-mouse-resizes-windows", "Resize split when dragging an edge")]
#[case::focus_group("ui-section-mouse-focus", "Focus & pointer")]
#[case::about_title("ui-tab-about-diagnostics", "About and diagnostics")]
#[case::language_group("ui-section-application-language-look", "Language & appearance")]
#[case::startup_group("ui-section-application-startup-tray", "Startup & tray")]
#[case::tray_icon("ui-label-show-tray-icon", "Show icon in system tray")]
#[case::menu_bar_icon("ui-label-show-menubar-icon", "Show icon in menu bar")]
#[case::hud_layout("ui-label-enables-layout-hud", "When switching layouts")]
#[case::hud_workspace(
    "ui-label-enables-layout-hud-on-space-change",
    "When switching workspaces"
)]
#[case::hud_duration("ui-label-hud-duration", "Display duration")]
#[case::resize_step("ui-label-window-resize-interval", "Resize step")]
#[case::per_workspace_label("ui-label-per-workspace-layouts", "Remember layout per workspace")]
#[case::restore_label("ui-label-restore-layouts-on-launch", "Restore layouts on startup")]
#[case::new_windows_label("ui-label-new-windows-to-main", "Open new windows in main pane")]
#[case::max_count_label("ui-label-window-max-count", "Maximum windows")]
#[case::overflow_label("ui-overflow-policy-label", "When limit is reached")]
#[case::overflow_warning("ui-overflow-hud-warning-label", "Notify when limit is reached")]
#[case::gap_size("ui-label-window-margin-size", "Gap size")]
#[case::panels("ui-label-ignore-menu-bar", "Use area reserved by panels")]
#[case::panels_gnome("ui-label-ignore-menu-bar-gnome", "Use area reserved by GNOME panels")]
#[case::panels_kde("ui-label-ignore-menu-bar-plasma", "Use area reserved by KDE panels")]
#[case::panels_xfce("ui-label-ignore-menu-bar-xfce", "Use area reserved by XFCE panels")]
#[case::panels_windows(
    "ui-label-ignore-menu-bar-windows",
    "Use area reserved by Windows panels"
)]
#[case::panels_help(
    "ui-tooltip-ignore-menu-bar",
    "Windows may appear under system panels and bars."
)]
#[case::spacing_description(
    "ui-header-desc-spacing",
    "Spacing between windows, screen edges and titlebars."
)]
#[case::titlebars_keep("ui-window-decorations-keep", "Keep on all windows")]
#[case::titlebars_hide("ui-window-decorations-hide-tiled", "Hide on arranged windows")]
#[case::titlebars_hide_help(
    "ui-window-decorations-hide-tiled-help",
    "Arranged windows get the full space. Floating windows keep theirs."
)]
#[case::titlebars_group("ui-section-spacing-title-bars", "Titlebars")]
#[case::titlebars_label("ui-label-window-decorations", "Titlebars and borders")]
#[case::dragging_group("ui-section-mouse-movement", "Dragging")]
#[case::others_title("ui-rules-others-title", "For all other windows")]
#[case::follow_help(
    "ui-tooltip-follow-space-thrown-windows",
    "When off, you stay where you are and the window moves on its own."
)]
#[case::unmatched("ui-label-floating-is-blacklist", "Unmatched windows")]
#[case::unsupported_title("ui-about-hidden-title", "What this system does not support")]
#[case::monitors("ui-section-general-monitors", "Monitors")]
#[case::arranged_windows("ui-debug-session-row-windows", "Arranged windows")]
#[case::open_shortcuts("ui-button-debug-open-shortcuts", "View in Shortcuts")]
#[case::hud_layout_hint(
    "ui-tooltip-enables-layout-hud",
    "Shows the name and diagram of the chosen layout."
)]
#[case::all_areas("ui-layouts-all-areas", "All workspaces")]
#[case::all_areas_inline("ui-layouts-all-areas-inline", "all workspaces")]
#[case::layouts_description(
    "ui-header-desc-layouts",
    "Your layout cycle and where each layout is used."
)]
#[case::shared_monitor_hint(
    "ui-tooltip-independent-per-output",
    "When off, all monitors share the same layout."
)]
#[case::mouse_description(
    "ui-header-desc-mouse",
    "Each option explains what happens. Gestures have keyboard equivalents."
)]
#[case::uniform_padding("ui-tooltip-padding", "Same value on all four sides.")]
#[case::verdict_edit("ui-rules-verdict-edit", "Edit")]
fn english_matches_the_prototype(#[case] id: &str, #[case] expected: &str) {
    assert_eq!(Localizer::with_locale("en").text(id), expected);
}

#[test]
fn the_order_hint_reads_as_the_prototype_does() {
    let en = Localizer::with_locale("en");
    let keys = [
        ("alt", "Alt".into()),
        ("up", "↑".into()),
        ("down", "↓".into()),
    ];
    assert_eq!(
        format!(
            "{} {}",
            en.text("ui-rules-area-hint"),
            en.text_with_pairs("ui-rules-order-hint", &keys)
        ),
        "The first matching rule chooses the workspace. To reorder, drag, use the buttons, or press Alt+↑ or ↓ while focused."
    );
}

#[test]
fn the_exception_line_reads_as_the_prototype_does() {
    let text = Localizer::with_locale("en").text_with_pairs(
        "ui-rules-exceptions-today",
        &[("effect", "Keep floating".into())],
    );
    assert_eq!(text, "Currently, the exception is “Keep floating”.");
}

#[rstest]
#[case::one(1, "With this choice, 1 exception now reads “Keep floating”.")]
#[case::other(2, "With this choice, 2 exceptions now read “Keep floating”.")]
fn the_exceptions_preview_reads_as_the_prototype_does(
    #[case] count: usize,
    #[case] expected: &str,
) {
    let mut args = FluentArgs::new();
    args.set("count", count);
    args.set("effect", "Keep floating");
    let text = Localizer::with_locale("en").text_with("ui-rules-default-flips", &args);
    assert_eq!(text, expected);
}
