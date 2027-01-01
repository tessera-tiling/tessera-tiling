// SPDX-License-Identifier: GPL-3.0-or-later
//! Behavioral tests for Preferences visual polish: spacing highlights,
//! Monitor Box sides, rules precedence/shadowing, categorized layout picker
//! and shortcuts base summary / internal swap.

use std::rc::Rc;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::dialogs;
use tessera_ui::preferences::pages::layouts::{self, Refusals};
use tessera_ui::preferences::pages::rule_editor::{self, EditorView};
use tessera_ui::preferences::pages::rules;
use tessera_ui::preferences::pages::shortcuts::{self};
use tessera_ui::preferences::pages::spacing;
use tessera_ui::preferences::rule_form::RuleForm;
use tessera_ui::preferences::sections::{CommandShortcutRow, ShortcutSubject};
use tessera_ui::preferences::{
    CycleState, OpenWindowRow, OpenWindows, PreferencesModel, RulesState, WorkspaceAssignmentRow,
};
use tessera_ui::preview::{PreviewColor, PreviewPalette, WindowColors, spacing_plan};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{NodeKind, PreviewSpacing, SpacingHighlight, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Weight;
use tessera_ui::toolkit::profile::Profile;
use tessera_ui::view_model::PreferencesDraft;
use tessera_ui::view_model::ShortcutsState;
use tessera_ui::{
    ColorScheme, DefaultThemePalette, PointF, RectF, Rgba, SectionId, VectorPainter,
    paint_spacing_preview_with_highlight,
};

struct TestProfile;

impl Profile for TestProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = ();

    fn role(_kind: NodeKind) -> Self::Role {}
    fn sidebar_role() -> Self::Role {}
}

fn find_node<'a>(
    node: &'a TreeNode,
    predicate: &dyn Fn(&TreeNode) -> bool,
) -> Option<&'a TreeNode> {
    if predicate(node) {
        return Some(node);
    }
    for child in &node.children {
        if let Some(found) = find_node(child, predicate) {
            return Some(found);
        }
    }
    None
}

fn collect_nodes<'a>(
    node: &'a TreeNode,
    predicate: &dyn Fn(&TreeNode) -> bool,
    out: &mut Vec<&'a TreeNode>,
) {
    if predicate(node) {
        out.push(node);
    }
    for child in &node.children {
        collect_nodes(child, predicate, out);
    }
}

#[derive(Default)]
struct RecordingPainter {
    fills: Vec<RectF>,
}

impl VectorPainter for RecordingPainter {
    fn save(&mut self) {}
    fn restore(&mut self) {}
    fn translate(&mut self, _dx: f64, _dy: f64) {}
    fn scale(&mut self, _sx: f64, _sy: f64) {}
    fn fill_rounded_rect(&mut self, rect: RectF, _radius: f64, _color: Rgba) {
        self.fills.push(rect);
    }
    fn stroke_rounded_rect(
        &mut self,
        _rect: RectF,
        _radius: f64,
        _color: Rgba,
        _width: f64,
        _dash: Option<(f64, f64)>,
    ) {
    }
    fn stroke_polyline(&mut self, _points: &[PointF], _color: Rgba, _width: f64, _round: bool) {}
    fn fill_polygon(&mut self, _points: &[PointF], _color: Rgba) {}
    fn draw_centered_text(
        &mut self,
        _rect: RectF,
        _text: &str,
        _size: f64,
        _weight: Weight,
        _color: Rgba,
    ) {
    }
}

#[test]
fn spacing_highlight_and_monitor_box_cross_render_cleanly() {
    let spacing = PreviewSpacing::default().with_highlight(Some(SpacingHighlight::MarginAll));
    assert_eq!(spacing.highlight, Some(SpacingHighlight::MarginAll));

    let drawn = DrawnValues::DEFAULT;
    let plan = spacing_plan(&spacing, &drawn, 240.0, 140.0).expect("spacing plan");
    let palette = PreviewPalette {
        canvas: PreviewColor(24, 24, 28),
        canvas_stroke: PreviewColor(60, 60, 70),
        ink: PreviewColor(255, 255, 255),
        window: WindowColors {
            fill: PreviewColor(50, 50, 60),
            stroke: PreviewColor(120, 120, 140),
            dots: PreviewColor(180, 180, 200),
        },
        accent: WindowColors {
            fill: PreviewColor(20, 130, 120),
            stroke: PreviewColor(60, 200, 190),
            dots: PreviewColor(220, 250, 245),
        },
    };
    let mut base = RecordingPainter::default();
    paint_spacing_preview_with_highlight(
        &mut base,
        &plan,
        &palette,
        &DefaultThemePalette,
        ColorScheme::Dark,
        None,
    );
    let mut highlighted = RecordingPainter::default();
    paint_spacing_preview_with_highlight(
        &mut highlighted,
        &plan,
        &palette,
        &DefaultThemePalette,
        ColorScheme::Dark,
        spacing.highlight,
    );
    assert_eq!(highlighted.fills.len(), base.fills.len() + 4);

    let localizer = Localizer::with_locale("en");
    let draft = PreferencesDraft::for_locale("en");
    let pages = draft.pages(&localizer);
    let page_spec = pages
        .iter()
        .find(|p| p.section == SectionId::Spacing)
        .expect("appearance page");
    let root = NodeId::root(Surface::Preferences).child("content");
    let tree = spacing::page::<TestProfile>(&root, page_spec, true, spacing, &drawn)
        .expect("appearance tree");
    assert!(
        find_node(&tree, &|n| n.id.to_string().contains("top-right")).is_some(),
        "expected top-right pair of the 2x2 sides grid"
    );
}

#[test]
fn rules_shadowing_verdict_chain_and_editor_reach_cap() {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.workspace_assignment_rows = vec![
        WorkspaceAssignmentRow {
            id: "org.example.Term".to_string(),
            window_titles: vec![],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(0),
            ),
            enabled: true,
        },
        WorkspaceAssignmentRow {
            id: "org.example.Term".to_string(),
            window_titles: vec!["Logs".to_string()],
            destination: tessera_core::rules::RuleDestination::named(
                tessera_core::model::WorkspaceId::new(1),
            ),
            enabled: true,
        },
    ];
    let windows: Vec<OpenWindowRow> = (1..=4)
        .map(|i| OpenWindowRow {
            identity: tessera_core::model::ApplicationIdentity {
                wm_class: Some("org.example.Term".to_string()),
                ..Default::default()
            },
            app: "org.example.Term".to_string(),
            app_name: Some("Terminal".to_string()),
            instance: format!("term-{i}"),
            title: Some(format!("Window {i}")),
            size: None,
            placement: None,
            workspace: None,
        })
        .collect();
    let rules_state = RulesState::new(
        model.clone(),
        Rc::clone(&localizer),
        Rc::new(move || OpenWindows::Listed(windows.clone())),
        None,
    );
    assert!(!rules_state.is_area_rule_shadowed(0));
    assert!(rules_state.is_area_rule_shadowed(1));

    let content = NodeId::root(Surface::Preferences).child("content");
    let page = rules::page(&content, &rules_state, &model, Some(0), None);
    assert!(
        find_node(&page, &|n| n.id.to_string().ends_with("/shadowed")).is_some(),
        "expected shadowed rule warning node"
    );
    assert!(
        find_node(&page, &|n| n
            .id
            .to_string()
            .ends_with("/verdict/lines/chain"))
        .is_some(),
        "expected precedence chain in verdict"
    );
    // The chain hangs under the verdict's lines, so the whole page is a valid tree.
    tessera_ui::toolkit::component::Tree::new(page.clone())
        .expect("the nodes of the page are unique and nested under it");

    let form = RuleForm {
        app: "org.example.Term".to_string(),
        ..RuleForm::default()
    };
    let window = NodeId::root(Surface::Preferences).child("window");
    let dialog = rule_editor::dialog(&window, &form, &rules_state, &EditorView::default());
    let mut reach_items = Vec::new();
    collect_nodes(
        &dialog,
        &|n| n.id.to_string().contains("reach/window:"),
        &mut reach_items,
    );
    assert_eq!(
        reach_items.len(),
        3,
        "reach preview should cap at 3 windows"
    );
}

#[test]
fn the_sheet_of_layouts_groups_them_by_family() {
    let window = NodeId::root(Surface::Preferences).child("window");
    let outside = [
        LayoutId::Tall,
        LayoutId::Grid,
        LayoutId::Maximized,
        LayoutId::Bsp,
    ];
    let sheet = dialogs::add_to_cycle(&window, &outside, &DrawnValues::DEFAULT);
    let mut cards = Vec::new();
    collect_nodes(
        &sheet,
        &|node| matches!(node.look, tessera_ui::toolkit::component::Look::CatalogCard),
        &mut cards,
    );
    assert_eq!(cards.len(), outside.len());
    for card in cards {
        let name = card
            .children
            .iter()
            .find(|node| node.id == card.id.child("name"))
            .expect("the tile names its layout");
        assert_eq!(name.layout.weight, Weight::Semibold, "{}", name.id);
    }
    for key in ["main-stack", "grid-columns", "focus-full", "spiral-flow"] {
        assert!(
            find_node(&sheet, &|n| n
                .id
                .to_string()
                .contains(&format!("family:{key}")))
            .is_some(),
            "missing family group {key}"
        );
    }
}

#[test]
fn shortcuts_closed_fold_summary_and_internal_swap_action() {
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.shortcuts.modifier_groups = [
        Some(vec!["Super".to_string(), "Alt".to_string()]),
        None,
        None,
        None,
    ];
    let summary = shortcuts::active_bases_summary(&model).expect("base summary");
    assert!(summary.contains("1: Super+Alt"));
    let mut german = PreferencesModel::new(&Localizer::with_locale("de"));
    german.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    german.shortcuts.modifier_groups = [
        Some(vec!["control".to_owned(), "shift".to_owned()]),
        None,
        None,
        None,
    ];
    assert_eq!(
        shortcuts::active_bases_summary(&german).as_deref(),
        Some("1: Strg+Umschalt"),
    );

    let rows = vec![
        CommandShortcutRow {
            command: "focus-cw".to_string(),
            label: "Focus Next".to_string(),
            accelerator: "<Super>j".to_string(),
            primary: true,
            subject: ShortcutSubject::Windows,
            conflict: Some("other".to_string()),
        },
        CommandShortcutRow {
            command: "focus-ccw".to_string(),
            label: "Focus Prev".to_string(),
            accelerator: "<Super>j".to_string(),
            primary: true,
            subject: ShortcutSubject::Windows,
            conflict: Some("other".to_string()),
        },
        CommandShortcutRow {
            command: "cycle-layout".to_string(),
            label: "Cycle Layout".to_string(),
            accelerator: "<Super>r".to_string(),
            primary: true,
            subject: ShortcutSubject::Layouts,
            conflict: None,
        },
    ];
    let content = NodeId::root(Surface::Preferences).child("content");
    let tree = shortcuts::page(&content, &model, &rows, &ShortcutsState::default());

    let focus_more = find_node(&tree, &|n| {
        n.id.to_string().contains("row:focus-cw/controls/more")
    })
    .expect("focus-cw more menu");
    assert!(focus_more.options.iter().any(|opt| opt.key == "swap"));

    let cycle_more = find_node(&tree, &|n| {
        n.id.to_string().contains("row:cycle-layout/controls/more")
    })
    .expect("cycle-layout more menu");
    assert!(!cycle_more.options.iter().any(|opt| opt.key == "swap"));
}

#[test]
fn application_notice_channel_keeps_test_button_and_help_without_preview() {
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::preferences::pages::application;
    use tessera_ui::view_model::UiModel;

    let localizer = Localizer::with_locale("en");
    let draft = PreferencesDraft::from_model(UiModel::for_locale("en"));
    let page = draft
        .pages(&localizer)
        .into_iter()
        .find(|p| p.section == SectionId::Application)
        .expect("application page");
    let content = NodeId::root(Surface::Preferences).child("content");
    let tree = application::page::<TestProfile>(&content, &page).expect("application page builds");

    let channel = find_node(&tree, &|n| {
        n.kind == NodeKind::ListRow && n.id.key("row") == Some(ControlId::NotificationStyle.id())
    })
    .expect("notification style row");

    assert!(
        find_node(channel, &|n| n.kind == NodeKind::Preview).is_none(),
        "notification channel row must not declare an unrendered preview node"
    );

    let test_button = find_node(channel, &|n| {
        n.kind == NodeKind::Button && n.id.key("row") == Some(ControlId::TestNotification.id())
    })
    .expect("test notification button remains in channel row");
    assert_eq!(
        test_button.text.as_ref().map(|t| t.id.as_str()),
        Some("ui-button-test-notification")
    );
    assert_eq!(
        test_button.symbol,
        Some(tessera_ui::toolkit::component::Symbol::Notice),
        "a bell leads the words of the button"
    );

    let test_help = find_node(channel, &|n| {
        n.kind == NodeKind::Note
            && n.text
                .as_ref()
                .is_some_and(|t| t.id == "ui-help-test-notification")
    });
    assert!(
        test_help.is_some(),
        "test notification help text remains alongside the button"
    );
}

#[test]
fn the_notification_access_banner_has_a_title_and_the_system_settings_button() {
    use tessera_ui::notification::NotificationAccess;
    use tessera_ui::preferences::pages::application;
    use tessera_ui::view_model::UiModel;

    let localizer = Localizer::with_locale("en");
    let build_tree = |access: NotificationAccess| {
        let mut model = UiModel::for_locale("en");
        model.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
            .into_iter()
            .collect();
        model.preferences.general.notification_access = access;
        let page = PreferencesDraft::from_model(model)
            .pages(&localizer)
            .into_iter()
            .find(|p| p.section == SectionId::Application)
            .expect("application page");
        let content = NodeId::root(Surface::Preferences).child("content");
        application::page::<TestProfile>(&content, &page).expect("application page builds")
    };

    for access in [
        NotificationAccess::Granted,
        NotificationAccess::NotApplicable,
    ] {
        let tree = build_tree(access);
        assert!(
            find_node(&tree, &|n| n.id.key("banner") == Some("access")).is_none(),
            "{access:?} must hide the notification access banner"
        );
        assert!(
            find_node(&tree, &|n| {
                n.kind == NodeKind::Button
                    && n.text
                        .as_ref()
                        .is_some_and(|t| t.id == "ui-button-open-notification-settings")
            })
            .is_none(),
            "{access:?} must hide the Open System Settings button"
        );
    }

    for (access, status_id) in [
        (
            NotificationAccess::NotDetermined,
            "ui-notification-access-not-determined",
        ),
        (NotificationAccess::Denied, "ui-notification-access-denied"),
        (
            NotificationAccess::AlertsOff,
            "ui-notification-access-alerts-off",
        ),
    ] {
        let tree = build_tree(access);
        let banner = find_node(&tree, &|n| n.id.key("banner") == Some("access"))
            .unwrap_or_else(|| panic!("{access:?} must show the access banner"));
        assert_eq!(banner.layout.bar, None);
        let lines = &banner.children[0].children;
        assert_eq!(
            lines[0].text.as_ref().map(|t| t.id.as_str()),
            Some("ui-notification-access-title")
        );
        assert!(lines[0].heading.is_some(), "the first line is the title");
        assert_eq!(
            lines[1].text.as_ref().map(|t| t.id.as_str()),
            Some(status_id)
        );
        let button = find_node(banner, &|n| n.kind == NodeKind::Button).expect("button");
        assert_eq!(
            button.text.as_ref().map(|t| t.id.as_str()),
            Some("ui-button-open-notification-settings")
        );
    }
}

#[test]
fn shell_badges_paused_banner_and_enriched_search() {
    use std::collections::BTreeMap;
    use tessera_ui::preferences::navigation::{NavigationSearch, SearchEntry, SearchIndex};
    use tessera_ui::preferences::pages::shell::{NavBadge, ShellOptions, ShellSearch, shell_with};
    use tessera_ui::toolkit::component::{Level, Look, Symbol, TextRef};
    use tessera_ui::tray::TrayShortcut;

    let mut badges = BTreeMap::new();
    badges.insert(
        SectionId::Shortcuts,
        NavBadge {
            text: TextRef::verbatim("2"),
            spoken: TextRef::verbatim("2"),
            level: Level::Failure,
        },
    );
    let entries: Vec<SearchEntry> = (0..12)
        .map(|i| {
            SearchEntry::new(
                &format!("k{i}"),
                SectionId::Spacing,
                format!("Option {i}"),
                &format!("a{i}"),
                &["gap"],
            )
        })
        .collect();
    let index = SearchIndex::new(entries);
    let mut query = NavigationSearch::default();
    query.set_query("gap");

    let (hits, total) = index.search_with_total("gap");
    assert_eq!(hits.len(), 8);
    assert_eq!(total, 12);

    let tree = shell_with(
        |_| true,
        SectionId::Application,
        Some(false),
        &ShellOptions {
            badges,
            search: Some(ShellSearch {
                query: &query,
                index: &index,
                shortcut: TrayShortcut::parse("<Control>k").expect("shortcut"),
            }),
            ..ShellOptions::default()
        },
    );
    let root = tree.root();
    let paused = find_node(root, &|n| n.id.key("banner") == Some("paused")).expect("paused banner");
    assert_eq!(paused.level, Level::Warning);
    assert_eq!(paused.look, Look::StatusBanner);
    assert_eq!(
        paused.children[0].children[0].layout.weight,
        tessera_ui::toolkit::layout::Weight::Semibold
    );

    let badge = find_node(root, &|n| {
        n.id == tessera_ui::preferences::pages::shell::nav_item_id(SectionId::Shortcuts)
            .child("badge")
    })
    .expect("shortcuts nav badge");
    assert_eq!(badge.look, Look::NavBadge(Level::Failure));

    let more = find_node(root, &|n| n.id.to_string().ends_with("popup/more"))
        .expect("showing 8 of N footer");
    assert_eq!(
        more.text.as_ref().map(|t| t.id.as_str()),
        Some("ui-nav-search-showing-of")
    );
    let hit = find_node(root, &|n| n.id.key("hit") == Some("k0")).expect("hit k0");
    assert_eq!(hit.symbol, Some(Symbol::Section(SectionId::Spacing)));
}

#[test]
fn layouts_custom_studio_error_banner_scripts_and_cli_helper() {
    use tessera_ui::preferences::CustomLayoutRow;
    use tessera_ui::preferences::pages::layouts::CustomCliCommand;
    use tessera_ui::toolkit::component::{Level, Look, TagTone, TextRef};

    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.layouts.custom_layouts = vec![
        CustomLayoutRow {
            id: "grid-plus".to_owned(),
            name: "Grid Plus".to_owned(),
            status: tessera_ui::preferences::CustomLayoutStatus::Loads,
        },
        CustomLayoutRow {
            id: "broken".to_owned(),
            name: "Broken".to_owned(),
            status: tessera_ui::preferences::CustomLayoutStatus::Fails("SyntaxError".to_owned()),
        },
    ];
    let cycle = CycleState::new(&model, &localizer);
    let content = NodeId::root(Surface::Preferences).child("content");
    let refusals = Refusals {
        cli_command: CustomCliCommand::Watch,
        ..Refusals::default()
    };
    let page = layouts::page(&content, &cycle, &model, &refusals, Vec::new());

    let err_banner = find_node(&page, &|n| {
        n.id.key("banner") == Some("custom-layout-error")
    })
    .expect("custom-layout-error banner");
    assert_eq!(err_banner.level, Level::Failure);
    assert_eq!(err_banner.look, Look::StatusBanner);
    assert_eq!(
        err_banner.accessible_name,
        Some(TextRef::lines([
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_CUSTOM_ERROR_TITLE),
            TextRef::verbatim("Broken: SyntaxError"),
        ])),
        "it names the script that fails and why, and no other"
    );
    {
        let mut model = model.clone();
        model.features = Default::default();
        let page = layouts::page(&content, &cycle, &model, &refusals, Vec::new());
        assert!(
            find_node(&page, &|n| n.id.key("banner").is_some()).is_none(),
            "Without a grant no script runs, so none failed"
        );
    }

    let custom_group =
        find_node(&page, &|n| n.id.to_string().ends_with("card/custom")).expect("custom group");
    assert_eq!(custom_group.kind, NodeKind::Group);
    assert!(custom_group.summary.is_none());

    // The scripts, then the folder they live in, then the studio.
    let card = find_node(custom_group, &|n| n.kind == NodeKind::Card).expect("the card of rows");
    let rows: Vec<_> = card
        .children
        .iter()
        .map(|row| {
            row.id
                .key("script")
                .or_else(|| row.id.key("row"))
                .unwrap_or("cli")
        })
        .collect();
    assert_eq!(
        rows,
        [
            "grid-plus",
            "broken",
            "layouts.custom-layouts-folder",
            "cli"
        ]
    );

    let valid_tag = find_node(&page, &|n| {
        n.id.to_string().ends_with("script:grid-plus/status")
    })
    .expect("valid tag");
    assert_eq!(valid_tag.look, Look::Tag(TagTone::Brand));

    let cmd =
        find_node(&page, &|n| n.id.to_string().ends_with("cli/row/command")).expect("cli command");
    assert_eq!(
        cmd.text.as_ref(),
        Some(&TextRef::verbatim("tessera layout watch my-layout.js"))
    );
}

#[test]
fn shortcuts_native_bases_inline_swap() {
    use tessera_ui::preferences::ModifierNames;
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    model.shortcuts.modifier_groups[0] = Some(vec!["option".to_owned(), "shift".to_owned()]);
    model.shortcuts.modifier_groups[1] = Some(vec!["command".to_owned()]);

    model.general.terms.modifier_names = ModifierNames::Glyphs;
    assert_eq!(
        shortcuts::active_bases_summary(&model).as_deref(),
        Some("1: \u{2325}+\u{21e7} \u{b7} 2: \u{2318}")
    );
    model.general.terms.modifier_names = ModifierNames::Win;
    assert_eq!(
        shortcuts::active_bases_summary(&model).as_deref(),
        Some("1: Alt+Shift \u{b7} 2: Win")
    );
    model.general.terms.modifier_names = ModifierNames::Super;
    assert_eq!(
        shortcuts::active_bases_summary(&model).as_deref(),
        Some("1: Alt+Shift \u{b7} 2: Super")
    );
}

/// The sidebar count is the conflicts the Shortcuts page shows, from the one core source: a
/// collision of a command the page lists is a badge, no collision is none.
#[test]
fn the_shortcuts_row_badge_counts_the_conflicts_the_page_shows() {
    use tessera_ui::preferences::pages::shell::section_badges;
    use tessera_ui::toolkit::component::TextRef;
    use tessera_ui::{ShortcutAction, ShortcutCollisionRow};

    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    assert!(section_badges(&model).is_empty());

    let command = ShortcutAction::CycleLayoutForward.action_id();
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: command.into(),
        accelerator: "<Super>space".to_owned(),
        owner: "org.example.Owner".to_owned(),
    });
    let badges = section_badges(&model);
    assert_eq!(badges.len(), 1);
    let badge = &badges[&SectionId::Shortcuts];
    assert_eq!(badge.text, TextRef::verbatim("! 1"));
    // `.nav-badge.error`: a conflict is an error.
    assert_eq!(badge.level, tessera_ui::toolkit::component::Level::Failure);
    let spoken = badge.spoken.resolve(&Localizer::with_locale("en"));
    assert!(spoken.ends_with("shortcut conflict"), "{spoken}");
    assert!(!spoken.contains('!'), "{spoken}");
}

/// `.nav-badge`: `padding: 1px 6px`, `border-radius: 99px`, `font-size: .74em`,
/// `font-weight: 600`, no border; `.warn` fills with the warning colour at 18% and writes in
/// it, the brand fills at 16%.
#[test]
fn the_nav_badge_is_the_filled_pill_of_the_prototype() {
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::drawn::NavBadgeValues;
    use tessera_ui::toolkit::names::{Color, ColorSpec};

    for &design in tessera_ui::provider::Design::ALL {
        let badge = DrawnValues::for_design(design).nav_badge;
        assert_eq!(badge.pill.radius, 99, "{design:?}: a full pill");
        assert_eq!(
            (badge.pill.padding_block, badge.pill.padding_inline),
            (1, 6),
            "{design:?}"
        );
        assert_eq!(badge.pill.border_width, 0, "{design:?}: no outline");
        assert_eq!(badge.pill.text_percent, 74, "{design:?}");
        assert_eq!(badge.pill.text_weight, Weight::Semibold, "{design:?}");
        assert_eq!(
            badge.fill(Level::Warning),
            ColorSpec::role(Color::Card).mixed(Color::Warning, 18),
            "{design:?}"
        );
        assert_eq!(badge.fill(Level::Failure).mix.unwrap().with, Color::Danger);
        assert_eq!(badge.fill(Level::Info).alpha, 100);
        assert_eq!(NavBadgeValues::ink(Level::Warning), Color::Warning);
    }
}

/// The error pill reads on itself and stands out from a normal, hovered and selected row,
/// also when the accent is the pill's own red (`.nav-badge.error`).
#[test]
fn the_error_pill_stands_out_from_every_row() {
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::names::Color;
    use tessera_ui::wcag::contrast_ratio;
    let designs = Design::ALL.iter().map(|&d| Some(d)).chain([None]);
    for design in designs {
        let drawn = design.map_or(DrawnValues::DEFAULT, DrawnValues::for_design);
        let badge = drawn.nav_badge;
        let selection = drawn.sidebar_selection;
        assert_eq!(badge.outline(Level::Failure), Some(1), "{design:?}");
        assert_eq!(badge.outline(Level::Success), None, "{design:?}");
        for dark in [false, true] {
            let (fill, ink) = badge.colors(Level::Failure, dark);
            let ratio = |a: [u8; 3], b: [u8; 3]| contrast_ratio(a.map(f64::from), b.map(f64::from));
            assert!(ratio(fill, ink) >= 4.5, "{design:?} {dark}");
            let side = Color::Sidebar.srgb(dark);
            for row in [side, Color::Hover.srgb(dark)] {
                assert!(ratio(fill, row) >= 3.0, "{design:?} {dark}: {row:?}");
            }
            let alpha = u16::from(if dark {
                selection.fill_alpha_dark
            } else {
                selection.fill_alpha_light
            });
            for over in [selection.fill.srgb(dark), fill] {
                let row: [u8; 3] = std::array::from_fn(|i| {
                    ((u16::from(over[i]) * alpha + u16::from(side[i]) * (255 - alpha)) / 255) as u8
                });
                // The text of a row reads on its row, so the outline in that colour does too.
                let text = match selection.text {
                    Color::OnSelection | Color::OnAccent => [[255; 3], [0; 3]]
                        .into_iter()
                        .max_by(|a, b| ratio(*a, row).total_cmp(&ratio(*b, row))),
                    role => Some(role.srgb(dark)),
                }
                .unwrap();
                assert!(
                    ratio(fill, row) >= 3.0 || ratio(text, row) >= 3.0,
                    "{design:?} {dark}: selected {row:?}"
                );
            }
        }
    }
}

/// The fills of the design's table, one per system; [`DrawnValues::DEFAULT`] is iced's.
#[test]
fn the_error_pill_takes_the_red_of_its_system() {
    use tessera_ui::toolkit::component::Level;
    let hex = |[r, g, b]: [u8; 3]| format!("#{r:02x}{g:02x}{b:02x}");
    for (design, light, dark) in [
        (Some(Design::MacOs), "#d70015", "#ff6961"),
        (Some(Design::Gnome), "#c01c28", "#ff7b63"),
        (Some(Design::Kde), "#c0392b", "#ed6a76"),
        (Some(Design::Windows), "#c42b1c", "#ff99a4"),
        (Some(Design::Xfce), "#cc0000", "#ff6b6b"),
        (None, "#c3423f", "#e5807d"),
    ] {
        let badge = design
            .map_or(DrawnValues::DEFAULT, DrawnValues::for_design)
            .nav_badge;
        assert_eq!(hex(badge.colors(Level::Failure, false).0), light);
        assert_eq!(hex(badge.colors(Level::Failure, true).0), dark);
        assert_eq!(hex(badge.colors(Level::Failure, false).1), "#ffffff");
        assert_eq!(hex(badge.colors(Level::Failure, true).1), "#1c1c1f");
    }
}

/// The state of the row and of the system picks the role; an adapter only resolves it.
#[test]
fn the_core_names_the_badge_roles_for_each_native_state() {
    use tessera_ui::toolkit::drawn::NavBadgeValues;
    use tessera_ui::toolkit::names::Color;
    for &design in Design::ALL {
        let drawn = DrawnValues::for_design(design);
        assert_eq!(drawn.badge_outline_ink(false), drawn.sidebar_selection.text);
        assert_eq!(drawn.badge_outline_ink(true), Color::OnSelection);
    }
    assert_eq!(NavBadgeValues::theme_roles(false), None);
    assert_eq!(
        NavBadgeValues::theme_roles(true),
        Some((Color::Card, Color::Text))
    );
}

/// One severity: the card in About and the note on the Shortcuts row are errors, as the count is.
#[test]
fn a_conflict_is_an_error_in_about_and_on_the_shortcuts_row() {
    use tessera_ui::preferences::pages::about;
    use tessera_ui::preferences::{AboutState, ShortcutRegistration};
    use tessera_ui::toolkit::component::{Level, Symbol};
    use tessera_ui::{ShortcutAction, ShortcutCollisionRow};
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.shortcuts.registration = ShortcutRegistration::Registered;
    model.shortcuts.collisions.push(ShortcutCollisionRow {
        command: ShortcutAction::CycleLayoutForward.action_id().into(),
        accelerator: "<Super>space".to_owned(),
        owner: "org.example.Owner".to_owned(),
    });
    let content = NodeId::root(Surface::Preferences).child("content");
    let state = AboutState::new(model.clone(), Rc::clone(&localizer));
    let page = about::page(&content, &state, &model);
    let card = find_node(&page, &|n| n.id.to_string().ends_with("card:shortcuts"))
        .expect("the card of the global shortcuts");
    assert_eq!(card.level, Level::Failure);
    assert_eq!(card.symbol, Some(Symbol::StatusDenied));

    let rows = vec![CommandShortcutRow {
        command: "cycle-layout".to_string(),
        label: "Cycle Layout".to_string(),
        accelerator: "<Super>space".to_string(),
        primary: true,
        subject: ShortcutSubject::Layouts,
        conflict: Some("org.example.Owner".to_string()),
    }];
    let tree = shortcuts::page(&content, &model, &rows, &ShortcutsState::default());
    let note = find_node(&tree, &|n| n.id.to_string().ends_with("/conflict"))
        .expect("the note of the conflict");
    assert_eq!(note.level, Level::Failure);
    assert_eq!(note.symbol, Some(Symbol::Level(Level::Failure)));
}
