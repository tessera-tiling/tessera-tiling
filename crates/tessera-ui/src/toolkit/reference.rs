// SPDX-License-Identifier: GPL-3.0-or-later
//! The reference trees: one node of every [`NodeKind`], built with no provider, and the symbols
//! with approved artwork. Peer tests and the conformance checks compare a realized surface with
//! them.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;

use super::app_glyph::AppGlyph;
use super::component::{
    HeadingLevel, Level, NodeKind, NodeState, Symbol, TextArg, TextRef, Tree, TreeNode,
};
use super::drawn::DrawnValues;
use super::id::{NodeId, Surface};
use super::layout::{LayoutSpec, ShellFrame, SizeRule};
use crate::preferences::diagram::RowDiagram;
use crate::preferences::navigation::{SECTIONS, SectionId};
use crate::preferences::pages::areas::{self, MonitorTabs};
use crate::preferences::pages::nav::list_id;
use crate::preferences::pages::previews::{layout_preview, row_diagram};
use crate::preferences::rule_exception_text;
use crate::preferences::{AreasState, OpenWindowRow, PreferencesModel, WindowPlacement};

/// The areas page for two areas and one open window, cut to its board: the core's own page
/// builder, so the cards, their thumbnails and their layout selectors are what a session gets.
fn area_board(page: &NodeId) -> TreeNode {
    let model = PreferencesModel::new(&Localizer::with_locale("en"));
    let window = OpenWindowRow {
        identity: Default::default(),
        app_name: None,
        size: None,
        app: "org.example.Files".to_owned(),
        instance: String::new(),
        title: None,
        placement: Some(WindowPlacement {
            output: None,
            state: crate::preferences::PlacementState::Tiled,
            ..WindowPlacement::new(tessera_core::layout::WindowId::new(1), 0)
        }),
        workspace: Some(0),
    };
    let areas = vec![(0, "Work".to_owned()), (1, "Dev".to_owned())];
    let state = AreasState::new(areas, &[window], 0);
    let mut group = areas::page(page, &state, &model, &MonitorTabs::default(), None, None);
    group
        .children
        .retain(|node| node.kind == NodeKind::AreaBoard);
    group
}

fn node(id: &NodeId, kind: NodeKind, text: tessera_i18n::Message) -> TreeNode {
    TreeNode::new(id.clone(), kind).with_text(TextRef::new(text))
}

fn tree(root: TreeNode) -> Tree {
    Tree::of(root)
}

/// One tree per [`Surface`], each in display order.
pub fn reference_trees() -> Vec<Tree> {
    vec![
        preferences(),
        hud(),
        tray(),
        notification(),
        secondary(),
        colour(),
    ]
}

/// Every symbol with approved artwork; of the sections, those of the core.
pub fn reference_symbols() -> impl Iterator<Item = Symbol> {
    const SYMBOLS: &[Symbol] = &[
        Symbol::Copy,
        Symbol::StatusUnknown,
        Symbol::StatusGranted,
        Symbol::StatusDenied,
        Symbol::StatusRevoked,
        Symbol::Warning,
        Symbol::Permission,
        Symbol::Disclosure,
        Symbol::Remove,
        Symbol::Monitor,
        Symbol::Plus,
        Symbol::Edit,
        Symbol::Target,
        Symbol::Grip,
        Symbol::MoveEarlier,
        Symbol::MoveLater,
        Symbol::Search,
        Symbol::Clear,
        Symbol::BrandMark,
        Symbol::OwnApplication,
        Symbol::Level(Level::Info),
        Symbol::Level(Level::Success),
        Symbol::Level(Level::Warning),
        Symbol::Level(Level::Failure),
        Symbol::Application(AppGlyph::Browser),
        Symbol::Application(AppGlyph::Terminal),
        Symbol::Application(AppGlyph::Editor),
        Symbol::Application(AppGlyph::Calculator),
        Symbol::Application(AppGlyph::Folder),
        Symbol::Application(AppGlyph::Music),
        Symbol::Application(AppGlyph::Window),
    ];
    let sections = SECTIONS.iter().map(|section| Symbol::Section(section.id));
    SYMBOLS.iter().copied().chain(sections)
}

fn preferences() -> Tree {
    let window = NodeId::root(Surface::Preferences).child("window");

    let sidebar = window.child("sidebar");
    let search = sidebar.child("search");
    let list = list_id();
    let sidebar_node = node(
        &sidebar,
        NodeKind::Sidebar,
        tessera_i18n::ids::UI_NAV_SECTIONS_LABEL,
    )
    .with_child(
        node(
            &search,
            NodeKind::Search,
            tessera_i18n::ids::UI_NAV_SEARCH_LABEL,
        )
        .with_child(node(
            &search.child("popup"),
            NodeKind::SearchPopup,
            tessera_i18n::ids::UI_NAV_SEARCH_PLACEHOLDER,
        )),
    )
    .with_child(
        TreeNode::new(list.clone(), NodeKind::List)
            .with_layout(LayoutSpec {
                scrolls: true,
                lead_frame: Some(ShellFrame::TreeGap),
                size: SizeRule::Fill,
                ..LayoutSpec::of(NodeKind::List)
            })
            .with_child(node(
                &list.keyed("nav-item", "layout"),
                NodeKind::NavItem,
                tessera_i18n::ids::UI_SECTION_LAYOUT,
            ))
            .with_child(
                TreeNode::new(list.child("nav-item-separator"), NodeKind::Separator)
                    .with_decorative(true),
            ),
    );

    let page = window.keyed("page", "arrangement");
    let group = page.keyed("group", "scope");
    let rows = group.clone();
    let group_node = node(&group, NodeKind::Group, tessera_i18n::ids::UI_SECTION_SCOPE)
        .with_children([
            node(
                &rows.keyed("switch", "decorations"),
                NodeKind::Switch,
                tessera_i18n::ids::UI_WINDOW_DECORATIONS_KEEP,
            ),
            TreeNode::new(rows.keyed("choice", "effect"), NodeKind::Choice)
                .with_text(rule_exception_text(true)),
            node(
                &rows.keyed("radio", "notification-style"),
                NodeKind::Radio,
                tessera_i18n::ids::UI_NOTIFICATION_STYLE_HUD,
            ),
            node(
                &rows.keyed("entry", "filter"),
                NodeKind::Entry,
                tessera_i18n::ids::UI_SHORTCUTS_FILTER_PLACEHOLDER,
            ),
            node(
                &rows.keyed("number", "main-pane"),
                NodeKind::Number,
                tessera_i18n::ids::UI_SECTION_MAIN_PANE,
            ),
            node(
                &rows.keyed("button", "reset-layouts"),
                NodeKind::Button,
                tessera_i18n::ids::UI_BUTTON_RESET_LAYOUTS,
            ),
            {
                // A link: its words and the section it opens are the core's.
                node(
                    &rows.keyed("link", "mouse.open-shortcuts"),
                    NodeKind::Link,
                    tessera_i18n::ids::UI_BUTTON_OPEN_SHORTCUTS,
                )
                .with_opens(SectionId::Shortcuts)
            },
            node(
                &rows.keyed("note", "shortcuts"),
                NodeKind::Note,
                tessera_i18n::ids::UI_SHORTCUTS_HINT,
            ),
            node(
                &rows.keyed("field-button", "shortcut"),
                NodeKind::FieldButton,
                tessera_i18n::ids::UI_SHORTCUT_CHANGE,
            ),
            node(
                &rows.keyed("feedback", "rule-removed"),
                NodeKind::Feedback,
                tessera_i18n::ids::UI_RULES_REMOVED,
            ),
            node(
                &rows.keyed("info", "version"),
                NodeKind::Info,
                tessera_i18n::ids::UI_ABOUT_UNKNOWN,
            ),
            TreeNode::new(rows.keyed("banner", "save-failed"), NodeKind::Banner).with_text(
                TextRef::new(tessera_i18n::ids::UI_ABOUT_WARNING_SAVE_FAILED).arg(
                    "detail",
                    TextArg::Text(TextRef::new(tessera_i18n::ids::UI_ABOUT_UNKNOWN)),
                ),
            ),
            node(
                &rows.keyed("table", "actions"),
                NodeKind::Table,
                tessera_i18n::ids::UI_SECTION_ACTIONS,
            ),
        ]);
    let group_node = group_node.with_heading(HeadingLevel::Two);

    let shortcuts = page.keyed("list", "shortcuts");
    let row = shortcuts.keyed("row", "toggle-tiling");
    let list_node = node(
        &shortcuts,
        NodeKind::List,
        tessera_i18n::ids::UI_SHORTCUTS_GROUP_LAYOUTS,
    )
    .with_child(node(
        &shortcuts.keyed("chip", "all"),
        NodeKind::Chip,
        tessera_i18n::ids::UI_SHORTCUTS_FILTER_ALL,
    ))
    .with_child(
        node(
            &row,
            NodeKind::ListRow,
            tessera_i18n::ids::UI_SHORTCUTS_GROUP_WINDOWS,
        )
        .with_child(node(
            &row.child("recorder"),
            NodeKind::ShortcutRecorder,
            tessera_i18n::ids::UI_SHORTCUT_CHANGE,
        )),
    );

    let card = page.keyed("card", "rule-1");
    let card_node = TreeNode::new(card.clone(), NodeKind::Card).with_text(
        TextRef::new(tessera_i18n::ids::UI_RULES_CARD_DETAIL)
            .arg("app", TextArg::Data("org.example.Files".to_owned()))
            .arg(
                "condition",
                TextArg::Text(TextRef::new(tessera_i18n::ids::UI_RULES_CONDITION_APP)),
            ),
    );

    let page_node = node(
        &page,
        NodeKind::Page,
        tessera_i18n::ids::UI_SECTION_ARRANGEMENT,
    )
    .with_children([
        group_node,
        node(
            &page.child("custom"),
            NodeKind::Fold,
            tessera_i18n::ids::UI_SECTION_LAYOUTS_CUSTOM,
        )
        .with_summary(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_FOLD_CUSTOM))
        .with_state(NodeState::Checked(false))
        .with_child(node(
            &page.child("custom").keyed("note", "hint"),
            NodeKind::Note,
            tessera_i18n::ids::UI_SHORTCUTS_HINT,
        )),
        list_node,
        card_node,
        row_diagram(&page, "focus", RowDiagram::FocusFollowsPointer),
        layout_preview(
            &page,
            LayoutId::Grid.key(),
            LayoutId::Grid,
            &DrawnValues::DEFAULT,
        ),
        area_board(&page),
        node(
            &page.child("filter"),
            NodeKind::TextField,
            tessera_i18n::ids::UI_SHORTCUTS_FILTER_PLACEHOLDER,
        ),
    ]);

    use crate::preferences::pages::dialogs;
    let dialog = dialogs::dialog_id(&window, "reset-layouts");
    // A dialog footer is a line of controls; it shows no text of its own.
    let dialog_node = node(
        &dialog,
        NodeKind::Dialog,
        tessera_i18n::ids::UI_SHORTCUT_DIALOG_RESTORE,
    )
    .with_child(TreeNode::new(
        dialog.child(dialogs::FOOTER_KEY),
        NodeKind::Footer,
    ));
    // A question is its own surface under the window, as the app builds it.
    let question_node = dialogs::question(
        &window,
        "reset-layouts",
        dialogs::QuestionContent {
            title: TextRef::new(tessera_i18n::ids::UI_SHORTCUT_RESTORE_DEFAULT_FOR).arg(
                "action",
                TextArg::Text(TextRef::new(tessera_i18n::ids::UI_COMMAND_FOCUS_CW)),
            ),
            body: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM_BODY),
            confirm: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CONFIRM),
            cancel: TextRef::new(tessera_i18n::ids::UI_RESET_LAYOUTS_CANCEL),
            destructive: false,
        },
    );

    tree(
        node(
            &window,
            NodeKind::Window,
            tessera_i18n::ids::UI_PREFERENCES_TITLE,
        )
        .with_children([
            node(
                &window.child("header"),
                NodeKind::Header,
                tessera_i18n::ids::UI_NAV_BRAND,
            ),
            sidebar_node,
            page_node,
            dialog_node,
            question_node,
            dialogs::sheet(
                &window,
                "bases",
                TextRef::new(tessera_i18n::ids::UI_SHORTCUTS_BASES_TITLE),
                [],
            ),
            crate::preferences::pages::notices::toast(
                &window,
                "tiling-on",
                super::component::Level::Info,
                TextRef::new(tessera_i18n::ids::UI_TOAST_TILING_ON),
                None,
            ),
        ]),
    )
}

fn hud() -> Tree {
    let hud = NodeId::root(Surface::Hud).child("hud");
    tree(TreeNode::new(hud, NodeKind::Hud).with_text(
        TextRef::new(tessera_i18n::ids::HUD_LAYOUT_CHANGED).arg(
            "name",
            TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LAYOUT_GRID)),
        ),
    ))
}

fn tray() -> Tree {
    let menu = NodeId::root(Surface::Tray).child("menu");
    tree(
        TreeNode::new(menu.clone(), NodeKind::TrayMenu)
            .with_text(
                TextRef::new(tessera_i18n::ids::UI_TRAY_TOOLTIP)
                    .arg(
                        "state",
                        TextArg::Text(TextRef::new(tessera_i18n::ids::UI_TRAY_STATE_ON)),
                    )
                    .arg(
                        "layout",
                        TextArg::Text(TextRef::new(tessera_i18n::ids::UI_LAYOUT_GRID)),
                    ),
            )
            .with_child(node(
                &menu.keyed("item", "preferences"),
                NodeKind::MenuItem,
                tessera_i18n::ids::UI_TRAY_PREFERENCES,
            )),
    )
}

fn notification() -> Tree {
    let notice = NodeId::root(Surface::Notification).child("notice");
    tree(TreeNode::new(notice, NodeKind::Notification).with_text(
        TextRef::new(tessera_i18n::ids::UI_DEBUG_CONFLICTS_COUNT).arg("count", TextArg::Count(3)),
    ))
}

/// The colour control, alone: it joins the Application page's tree when the page holds it.
fn colour() -> Tree {
    let group = NodeId::root(Surface::Preferences).child("colour");
    tree(
        TreeNode::new(group.clone(), NodeKind::Group).with_child(
            node(
                &group.keyed("color", "accent"),
                NodeKind::Color,
                tessera_i18n::ids::UI_LABEL_ACCENT_COLOR,
            )
            .with_state(NodeState::Text("#336699".to_owned())),
        ),
    )
}

fn secondary() -> Tree {
    let surface = NodeId::root(Surface::Secondary).child("surface");
    tree(
        node(
            &surface,
            NodeKind::SecondarySurface,
            tessera_i18n::ids::UI_PREFERENCES_TITLE,
        )
        .with_child(node(
            &surface.child("more"),
            NodeKind::MenuButton,
            tessera_i18n::ids::UI_SHORTCUTS_MORE,
        )),
    )
}
