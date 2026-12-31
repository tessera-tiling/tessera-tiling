// SPDX-License-Identifier: GPL-3.0-or-later
//! A contributed page drawn by the generic tree host: a horizontal card whose copy and picture
//! share one row while two columns fit and stack in the compact form, a status line read as a
//! status, a brand-sized name, a muted note, a search answer that scrolls to its control, and the
//! controls the page holds outside any row.
//!
//! The section is registered for the whole process, so each test runs in a child of its own.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::Arc;

use crate::support::fixtures::{
    KEY_DOWN, KEY_RETURN, KEY_UP, OpenWindow, Probe, keep_both_schemes,
};
use crate::support::{self, rerun};
use tessera_i18n::ids;
use tessera_ui::SectionId;
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::diagram;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{
    ContributedSection, NavGroup, SearchAnchor, SectionAnchors, SectionDescriptor,
};
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::{RowsError, card_at, form_row, group_card};
use tessera_ui::preferences::pages::shell;
use tessera_ui::toolkit::component::{
    ChoiceOption, HeadingLevel, Live, Look, NodeKind, NodeState, NumberState, Symbol, TagTone,
    TextRef, Tree, TreeNode,
};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule, Weight};
use tessera_ui::toolkit::names::{Color, Measure, Spacing, Text};

/// The search key of the control at the foot of the page.
const ANCHOR: &str = "tree-panel.act";

static DESCRIPTOR: SectionDescriptor = SectionDescriptor {
    id: SectionId::Contributed(ContributedSection::of(&DESCRIPTOR)),
    slug: "tree-panel",
    title_id: ids::UI_TAB_APPLICATION,
    heading_id: Some(ids::UI_SECTION_RETURN_MONITORS),
    header_description_id: ids::UI_HEADER_DESC_APPLICATION,
    icon_name: "",
    glyph: None,
    group: NavGroup::Contributed(ids::UI_SECTION_INTEGRATION),
    anchors: SectionAnchors::Controls(&[SearchAnchor::control(
        ANCHOR,
        ids::UI_SECTION_ACTIONS,
        &[],
    )]),
    requires: None,
    offered: |_| true,
};

static SECTIONS: [&SectionDescriptor; 1] = [&DESCRIPTOR];

const SECTION: SectionId = SectionId::Contributed(ContributedSection::of(&DESCRIPTOR));

/// Set in the child run of a test of this module.
const CHILD: &str = "TESSERA_QT_TREE_PANEL_CHILD";

fn page() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
        .child("tree-panel")
}

fn object(path: &[&'static str]) -> String {
    path.iter()
        .fold(page(), |id, part| id.child(part))
        .to_string()
}

/// The panel: a copy beside a picture, as the Pro page declares its licence summary; then
/// enough notes to scroll, and the anchored control last.
fn tree(content: &NodeId, model: &PreferencesModel) -> Tree {
    let page = content.child("tree-panel");
    let id = page.child("panel");
    let copy_id = id.child("copy");
    let copy = TreeNode::new(copy_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Tight),
            size: SizeRule::Fill,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(copy_id.child("name"), NodeKind::Info)
                .with_text(TextRef::new(ids::UI_TAB_APPLICATION))
                .with_layout(LayoutSpec {
                    text: Some(Text::Brand),
                    weight: Weight::Heading,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_child(
            TreeNode::new(copy_id.child("terms"), NodeKind::Note)
                .with_text(TextRef::new(ids::UI_HEADER_DESC_APPLICATION))
                .with_layout(LayoutSpec {
                    max_width: Some(Measure::ParagraphMaxWidth),
                    ..LayoutSpec::of(NodeKind::Note)
                }),
        )
        .with_child(
            TreeNode::new(copy_id.child("status"), NodeKind::Info)
                .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
                .with_look(Look::Tag(TagTone::Muted))
                .with_layout(LayoutSpec {
                    ink: Some(tessera_ui::toolkit::names::Color::Text),
                    ..LayoutSpec::of(NodeKind::Info)
                })
                .with_live(Live::Polite),
        )
        .with_child(
            TreeNode::new(copy_id.child("long-status"), NodeKind::Info)
                .with_text(TextRef::verbatim(
                    "The session could not be restored because its original display is unavailable. Connect the display and try restoring the session again.",
                ))
                .with_look(Look::Tag(TagTone::Muted))
                .with_live(Live::Polite),
        )
        .with_child(
            TreeNode::new(copy_id.child("buy"), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
                .with_prominent(),
        )
        .with_child(
            TreeNode::new(copy_id.child("secondary"), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_SECTION_ACTIONS)),
        );
    let artwork = TreeNode::new(id.child("artwork"), NodeKind::Diagram)
        .with_decorative(true)
        .with_diagram(diagram::pro_tiles())
        .with_layout(LayoutSpec {
            size: SizeRule::Metric(Measure::GalleryCardMinWidth),
            min_height: Some(Measure::LicenseSummaryMinHeight),
            ..LayoutSpec::of(NodeKind::Diagram)
        });
    let panel = TreeNode::new(id, NodeKind::Card)
        .with_look(Look::Identity)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Row),
            compact: Compact::Stack,
            flush: true,
            min_height: Some(Measure::LicenseSummaryMinHeight),
            ..LayoutSpec::of(NodeKind::Card)
        })
        .with_child(copy)
        .with_child(artwork);
    let features = features(&page);
    let foot_id = page.child("foot");
    let foot = TreeNode::new(foot_id.clone(), NodeKind::Group)
        .with_children((0..24).map(|line| {
            TreeNode::new(foot_id.keyed("line", line.to_string()), NodeKind::Note)
                .with_text(TextRef::new(ids::UI_HEADER_DESC_APPLICATION))
        }))
        .with_child(
            TreeNode::new(foot_id.child("act"), NodeKind::Button)
                .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
                .with_anchor(ANCHOR),
        );
    // The page as a contributed page declares it: a group of blocks under the shell's head.
    let root = TreeNode::new(page, NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(panel)
        .with_child(features)
        .with_child(foot)
        .with_children(lists(&content.child("tree-panel")))
        .with_child(marked(&content.child("tree-panel")))
        .with_child({
            let group = content.child("tree-panel").child("listener");
            let card = group.child("card");
            let row = card.keyed("row", "listener");
            let switch = TreeNode::new(row.child("control"), NodeKind::Switch)
                .with_state(NodeState::Checked(true));
            TreeNode::new(group, NodeKind::Group).with_child(
                card_at(
                    card,
                    vec![
                        TreeNode::new(row, NodeKind::ListRow)
                            .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
                            .with_child(switch),
                    ],
                )
                .with_look(Look::Boxed),
            )
        })
        .with_children(loose(&content.child("tree-panel")))
        .with_child({
            let group = content.child("tree-panel").child("group");
            TreeNode::new(group.clone(), NodeKind::Group).with_children(loose(&group))
        });
    Tree::new(shell::headed(root, SECTION, model, None)).expect("the panel is a tree")
}

/// The names of the lines of [`lists`].
const LINES: [&str; 3] = ["docked", "meeting", "travel"];

/// Lists of rows the core draws as cards (`Look::RowList`), as the Profiles page declares them: a
/// card with the row of a switch, and a titled list of names with a note and a button each. Then
/// a row of levels, as the agents page declares it.
fn lists(page: &NodeId) -> [TreeNode; 3] {
    let card = page.child("automatic");
    let row = card.keyed("row", "automatic");
    let switch = TreeNode::new(row.child("control"), NodeKind::Switch)
        .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
        .with_state(NodeState::Checked(true));
    let automatic = TreeNode::new(row, NodeKind::ListRow)
        .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
        .with_child(switch);
    let access = page.child("access");
    let row = access.child("card").keyed("row", "levels");
    let copy = row.child("copy");
    let levels = row.child("level");
    let level = |key: &str, checked| {
        TreeNode::new(levels.keyed("level", key), NodeKind::Chip)
            .with_text(TextRef::verbatim(key.to_owned()))
            .with_state(NodeState::Checked(checked))
    };
    let may_change = MAY_CHANGE.get();
    let levels = TreeNode::new(row, NodeKind::ListRow)
        .with_child(
            TreeNode::new(copy.clone(), NodeKind::Group)
                .with_child(
                    TreeNode::new(copy.child("title"), NodeKind::Info)
                        .with_text(TextRef::new(ids::UI_SECTION_ACTIONS)),
                )
                .with_child(
                    TreeNode::new(copy.child("description"), NodeKind::Note)
                        .with_text(TextRef::new(ids::UI_HEADER_DESC_APPLICATION)),
                ),
        )
        .with_child(
            TreeNode::new(levels.clone(), NodeKind::Group)
                .with_look(Look::Levels)
                .with_children([level("see", !may_change), level("change", may_change)]),
        );
    let list = page.child("list");
    let lines = LINES.map(|key| {
        let line = list.child("card").keyed("line", key);
        TreeNode::new(line.clone(), NodeKind::ListRow)
            .with_text(TextRef::verbatim(key.to_owned()))
            .with_child(
                TreeNode::new(line.child("meta"), NodeKind::Note)
                    .with_text(TextRef::new(ids::UI_HEADER_DESC_APPLICATION)),
            )
            .with_child(
                TreeNode::new(line.child("use"), NodeKind::Button)
                    .with_text(TextRef::new(ids::UI_SECTION_ACTIONS)),
            )
    });
    [
        card_at(card, vec![automatic]).with_look(Look::RowList),
        TreeNode::new(list.clone(), NodeKind::Group)
            .with_child(
                TreeNode::new(list.child("heading"), NodeKind::Info)
                    .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
                    .with_heading(HeadingLevel::Two),
            )
            .with_child(card_at(list.child("card"), lines.into()).with_look(Look::RowList)),
        TreeNode::new(access.clone(), NodeKind::Group)
            .with_child(card_at(access.child("card"), vec![levels]).with_look(Look::Boxed)),
    ]
}

/// The line of the name and the tag of the row [`marked`] declares.
fn marked_title(page: &NodeId) -> NodeId {
    page.child("marked")
        .keyed("row", "marked")
        .child("copy")
        .child("title")
}

/// A row with a number that is only drawn, a tag beside its name and a button that is only a
/// symbol, as the Profiles page declares the profile in use. Under it, a row with a text field.
fn marked(page: &NodeId) -> TreeNode {
    let card = page.child("marked");
    let row = card.keyed("row", "marked");
    let title = marked_title(page);
    let line = |id: NodeId| {
        TreeNode::new(id, NodeKind::Group).with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: Some(Spacing::Tight),
            wrap: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
    };
    let name = TreeNode::new(title.child("name"), NodeKind::Info)
        .with_text(TextRef::verbatim("marked".to_owned()))
        .with_layout(LayoutSpec {
            weight: Weight::Semibold,
            ..LayoutSpec::of(NodeKind::Info)
        });
    let tag = TreeNode::new(title.child("in-use"), NodeKind::Info)
        .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
        .with_look(Look::Tag(TagTone::Brand));
    let edit = TreeNode::new(row.child("controls").child("edit"), NodeKind::Button)
        .with_accessible_name(TextRef::verbatim("Edit marked".to_owned()))
        .with_symbol(Symbol::Edit)
        .with_look(Look::Borderless);
    let controls = line(row.child("controls")).with_child(edit);
    let place = TreeNode::new(title.child("place"), NodeKind::Info)
        .with_text(TextRef::verbatim("7".to_owned()))
        .with_layout(LayoutSpec {
            ink: Some(Color::SecondaryText),
            weight: Weight::Semibold,
            ..LayoutSpec::of(NodeKind::Info)
        })
        .with_decorative(true);
    let mut row = form_row(
        row,
        [line(title).with_children([place, name, tag])],
        [controls],
    );
    row.layout.compact = Compact::Stack;
    let typed = card.keyed("row", "typed");
    let title = TreeNode::new(typed.child("copy").child("title"), NodeKind::Info)
        .with_text(TextRef::verbatim("typed".to_owned()));
    let field = TreeNode::new(typed.child("field"), NodeKind::TextField)
        .with_accessible_name(TextRef::verbatim("typed".to_owned()))
        .with_state(NodeState::Text("words".to_owned()));
    let mut typed = form_row(typed, [title], [field]);
    typed.layout.compact = Compact::Stack;
    card_at(card, vec![row, typed]).with_look(Look::RowList)
}

/// The kinds of control a page may hold outside any row, by the last segment of their ids.
const LOOSE: [&str; 5] = ["switch", "choice", "number", "entry", "color"];

/// One control of each kind of [`LOOSE`] under `parent`, with no row around it.
fn loose(parent: &NodeId) -> Vec<TreeNode> {
    let control = |key: &'static str, kind, state| {
        TreeNode::new(parent.child(key), kind)
            .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
            .with_state(state)
    };
    let option = |key: &str| ChoiceOption {
        key: key.to_owned(),
        text: TextRef::verbatim(key.to_owned()),
        accessible_name: None,
    };
    vec![
        control("switch", NodeKind::Switch, NodeState::Checked(false)),
        TreeNode::new(parent.child("choice"), NodeKind::Choice)
            .with_text(TextRef::new(ids::UI_SECTION_ACTIONS))
            .with_options([option("one"), option("two")], Some(0)),
        control(
            "number",
            NodeKind::Number,
            NodeState::Number(NumberState {
                value: 3,
                low: 0,
                high: 9,
                step: 1,
                draft: None,
            }),
        ),
        control(
            "entry",
            NodeKind::Entry,
            NodeState::Text("first".to_owned()),
        ),
        control(
            "color",
            NodeKind::Color,
            NodeState::Text("#112233".to_owned()),
        ),
    ]
}

/// The keys of the feature rows and the symbol each leads with.
const FEATURES: [(&str, Symbol); 2] = [
    ("edit", Symbol::Edit),
    ("layouts", Symbol::Section(SectionId::Layouts)),
];

/// A card of rows, each a glyph before its copy, as the Pro page lists its features.
fn features(page: &NodeId) -> TreeNode {
    let id = page.child("features");
    let mut rows: Vec<_> = FEATURES
        .iter()
        .map(|(key, symbol)| {
            let row = id.child("card").keyed("row", *key);
            let mut node = form_row(
                row.clone(),
                [
                    TreeNode::new(row.child("copy").child("label"), NodeKind::Info)
                        .with_text(TextRef::new(ids::UI_SECTION_ACTIONS)),
                ],
                [],
            );
            node.layout.min_height = Some(Measure::LicenseFeatureMinHeight);
            node.children.insert(
                0,
                TreeNode::new(row.child("glyph"), NodeKind::Diagram)
                    .with_decorative(true)
                    .with_symbol(*symbol)
                    .with_layout(LayoutSpec {
                        size: SizeRule::Metric(Measure::IconSide),
                        ..LayoutSpec::of(NodeKind::Diagram)
                    }),
            );
            node
        })
        .collect();
    let row = id.child("card").keyed("row", "stacked");
    let controls = row.child("controls");
    rows.push(
        form_row(
            row.clone(),
            [
                TreeNode::new(row.child("copy").child("path"), NodeKind::Info)
                    .with_text(TextRef::verbatim("~/Sync/tessera".to_owned())),
            ],
            [
                TreeNode::new(controls.clone(), NodeKind::Group).with_children([
                    TreeNode::new(controls.child("choose"), NodeKind::Button)
                        .with_text(TextRef::new(ids::UI_FOLDER_CHOOSER_TITLE)),
                    TreeNode::new(controls.child("disable"), NodeKind::Button)
                        .with_text(TextRef::new(ids::UI_SECTION_ACTIONS)),
                ]),
            ],
        )
        .with_layout(LayoutSpec {
            axis: Axis::Vertical,
            align: Align::Start,
            gap: Some(Spacing::Stacked),
            ..LayoutSpec::of(NodeKind::ListRow)
        }),
    );
    rows.push(nested(&id));
    group_card(id, Some(TextRef::new(ids::UI_SECTION_ACTIONS)), rows)
}

/// The two buttons of [`nested`], by the last segment of their ids.
const NESTED: [&str; 2] = ["choose", "disable"];

/// The line that holds the buttons of the row `nested` of `features`.
fn nested_line(features: &NodeId) -> NodeId {
    features
        .child("card")
        .keyed("row", "nested")
        .child("controls")
        .child("line")
}

/// A row whose buttons share a line one group below its controls, as the Sync page lays out its
/// folder row: side by side while they fit, one under the other in the compact form.
fn nested(features: &NodeId) -> TreeNode {
    let row = features.child("card").keyed("row", "nested");
    let line = nested_line(features);
    let buttons = TreeNode::new(line.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Start,
            gap: Some(Spacing::Tight),
            compact: Compact::Stack,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(NESTED.map(|key| {
            TreeNode::new(line.child(key), NodeKind::Button)
                .with_text(TextRef::verbatim(format!("nested {key}")))
        }));
    form_row(
        row.clone(),
        [
            TreeNode::new(row.child("copy").child("path"), NodeKind::Info)
                .with_text(TextRef::verbatim("~/Sync/nested".to_owned())),
        ],
        [TreeNode::new(row.child("controls"), NodeKind::Group).with_child(buttons)],
    )
    .with_layout(LayoutSpec {
        axis: Axis::Vertical,
        align: Align::Start,
        gap: Some(Spacing::Stacked),
        ..LayoutSpec::of(NodeKind::ListRow)
    })
}

/// The object name of the glyph of the feature row `key`.
fn glyph(key: &str) -> String {
    page()
        .child("features")
        .child("card")
        .keyed("row", key)
        .child("glyph")
        .to_string()
}

thread_local! {
    /// What the reader did to the nodes of the page, as the page heard it.
    static HEARD: RefCell<Vec<(String, Edit)>> = const { RefCell::new(Vec::new()) };
    /// Whether the page holds the level `change`, not `see`.
    static MAY_CHANGE: Cell<bool> = const { Cell::new(false) };
}

struct Panel {
    content: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    tree: Tree,
}

impl PreferencesPage for Panel {
    fn section(&self) -> SectionId {
        SECTION
    }
    fn tree(&self) -> &Tree {
        &self.tree
    }
    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        HEARD.with_borrow_mut(|heard| heard.push((node.to_string(), input)));
        let Some(level) = node.key("level") else {
            return Some(Vec::new());
        };
        MAY_CHANGE.set(level == "change");
        self.tree = tree(&self.content, &(self.snapshot)());
        Some(vec![PageEffect::Realize])
    }
    fn handle_escape(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
    fn session_changed(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }
}

struct Section;

impl SectionContribution for Section {
    fn section(&self) -> SectionId {
        SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(Panel {
            tree: tree(&content, &snapshot()),
            content,
            snapshot,
        }))
    }
}

/// Whether this is the child run of `test`; the parent starts it and asserts it passed.
fn in_the_child(test: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let name = format!("{}::{test}", module_path!());
    let status = rerun::rerun_with_env(&["--exact", &name], &[(CHILD, "1".as_ref())], &[]);
    assert!(status.success(), "{name} failed in its child run: {status}");
    false
}

/// The window open on the contributed page at `width`, `height` high.
fn open(width: &str, height: &str) -> OpenWindow {
    tessera_ui::register_sections(&SECTIONS).expect("the child registers the section once");
    let sections: Vec<Arc<dyn SectionContribution>> = vec![Arc::new(Section)];
    let (r, g, b) = tessera_ui_qt::platform::shim::highlight();
    let drawn =
        tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::provider::Design::Kde)
            .with_accent(tessera_ui::preview::PreviewColor(r, g, b));
    let open = OpenWindow::builder().sections(sections).drawn(drawn).open();
    assert!(open.root.set_text("preferences", "fixedWidth", width));
    assert!(open.root.set_text("preferences", "openHeight", height));
    support::settle();
    open.show(SECTION);
    assert!(
        support::until(|| open
            .root
            .item_rect(&object(&["panel", "artwork"]))
            .is_some()),
        "the contributed page never drew its panel"
    );
    open
}

fn rect(open: &OpenWindow, path: &[&'static str]) -> [f64; 4] {
    let name = object(path);
    open.root
        .item_rect(&name)
        .unwrap_or_else(|| panic!("{name} is not drawn"))
}

/// The point size of the font of `path` (`family,pointSize,...`).
fn point_size(open: &OpenWindow, path: &[&'static str]) -> f64 {
    let font = open.text(&object(path), "font");
    font.split(',')
        .nth(1)
        .and_then(|size| size.parse().ok())
        .unwrap_or_else(|| panic!("{font} names no point size"))
}

crate::support::qt_tests! {
    fn the_arrows_and_enter_open_a_contributed_page_from_the_sidebar() {
        if !in_the_child("the_arrows_and_enter_open_a_contributed_page_from_the_sidebar") {
            return;
        }
        let open = open("1120", "780");
        let pages = open.state.pages();
        let target = pages.iter().position(|page| page.section == SECTION).expect("the page has a row");
        // From the first and from the last row, so both arrows are used.
        for start in [0, pages.len() - 1].into_iter().filter(|start| *start != target) {
            open.show(pages[start].section);
            support::settle();
            assert!(open.root.emit("sections", "forceActiveFocus"));
            support::settle();
            let key = if start < target { KEY_DOWN } else { KEY_UP };
            for _ in 0..start.abs_diff(target) {
                assert!(open.root.press_key("sections", key, 0, ""));
            }
            assert!(open.root.press_key("sections", KEY_RETURN, 0, ""));
            support::settle();
            assert_eq!(open.text("page-title", "text"), open.state.text(ids::UI_SECTION_RETURN_MONITORS.as_str()), "from row {start}");
            assert_eq!(
                open.text("preferences", "title"),
                open.state.text_for_page("ui-preferences-window-title", &pages[target].title),
                "the window names the page as its row does, not by its longer heading"
            );
        }
    }

    fn feature_rows_keep_their_height_at_both_widths() {
        if !in_the_child("feature_rows_keep_their_height_at_both_widths") {
            return;
        }
        let open = open("1120", "780");
        for width in ["1120", "430"] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            for (key, _) in FEATURES {
                let name = format!("settings-row-{key}");
                let [_, _, _, height] = open.root.item_rect(&name).expect("the feature row is drawn");
                assert!(height >= 72.0, "{width} px: {key} is only {height} px high");
            }
        }
    }

    fn primary_and_permission_buttons_paint_the_native_default_and_checked_states() {
        const NAME: &str = "primary_and_permission_buttons_paint_the_native_default_and_checked_states";
        if !in_the_child(NAME) {
            return;
        }
        use crate::support::fixtures::QmlProbe;
        use tessera_ui_qt::platform::shim;

        let open = open("1120", "1600");
        let primary = object(&["panel", "copy", "buy"]);
        let levels = page().child("access").child("card").keyed("row", "levels").child("level");
        let selected = levels.keyed("level", "see").to_string();
        let unselected = levels.keyed("level", "change").to_string();
        let label = open.text(&primary, "text");
        let fixture = format!(r#"
import QtQuick
import QtQuick.Controls as QQC2
QQC2.ApplicationWindow {{
    width: 420; height: 180; visible: true
    Column {{
        QQC2.Button {{ objectName: "native-default"; text: {}; Accessible.defaultButton: true }}
        QQC2.Button {{ objectName: "native-checked"; text: "see"; checkable: true; checked: true }}
        QQC2.Button {{ objectName: "native-unchecked"; text: "change"; checkable: true }}
    }}
}}"#, serde_json::to_string(&label).expect("the caption is a QML string"));
        let qml = QmlProbe::write_file("NativeButtonStates.qml", &fixture);
        let native = shim::load(&qml.url).expect("native button reference");
        support::settle();
        let pixels = |root: shim::Root, name| {
            let [_, _, _, height] = root.item_rect(name).expect("the button is drawn");
            [7.0, 14.0].map(|x| root.item_pixel(name, x, height / 2.0).expect("button pixel"))
        };
        for (actual, reference) in [(&primary, "native-default"), (&selected, "native-checked"), (&unselected, "native-unchecked")] {
            let expected = pixels(native, reference);
            assert!(expected.iter().any(|pixel| pixel[0] == 255), "native {reference} did not paint");
            assert_eq!(pixels(open.root, actual), expected, "{actual} does not paint like {reference}");
        }
        let assert_caption = |actual, reference| {
            let ink = native.text_of(reference, "contentItem.color").expect("native caption ink");
            assert_eq!(open.text(actual, "contentItem.color"), ink, "{actual} caption does not paint like {reference}");
        };
        assert_caption(&selected, "native-checked");
        assert_caption(&unselected, "native-unchecked");

        open.click(&unselected, "choose the other permission level");
        assert!(support::until(|| open.text(&unselected, "checked") == "true" && open.text(&selected, "checked") == "false"));
        assert!(native.set_text("native-checked", "checked", "false"));
        assert!(native.set_text("native-unchecked", "checked", "true"));
        support::settle();
        assert_caption(&selected, "native-checked");
        assert_caption(&unselected, "native-unchecked");
    }

    fn agent_permissions_have_a_card_face() {
        if !in_the_child("agent_permissions_have_a_card_face") {
            return;
        }
        let open = open("1120", "1080");
        for group in ["access", "listener"] {
            let name = object(&[group, "card"]);
            let [_, _, width, height] = open.root.item_rect(&name).expect("the card is laid out");
            let pixel = open.root.item_pixel(&name, width - 8.0, height / 2.0).expect("the card is drawn");
            assert_eq!(pixel[0], 255, "{group} paints an opaque card face");
        }
    }

    fn free_mode_paints_a_tag_outline() {
        if !in_the_child("free_mode_paints_a_tag_outline") {
            return;
        }
        let open = open("1120", "780");
        let name = object(&["panel", "copy", "status"]);
        let [_, _, width, _] = open.root.item_rect(&name).expect("the status is drawn");
        let pixel = open.root.item_pixel(&name, width / 2.0, 0.0).expect("the tag is drawn");
        assert!(pixel[0] > 0, "the status has a painted outline above its text");
    }
    fn a_long_status_tag_wraps_inside_the_contributed_panel() {
        if !in_the_child("a_long_status_tag_wraps_inside_the_contributed_panel") {
            return;
        }
        let open = open("430", "900");
        let rect = |path: &[&'static str]| {
            let name = object(path);
            open.root.item_rect(&name).unwrap_or_else(|| panic!("{name} is not drawn"))
        };
        let [copy_x, _, copy_width, _] = rect(&["panel", "copy"]);
        let [short_x, _, short_width, short_height] = rect(&["panel", "copy", "status"]);
        let [long_x, _, long_width, long_height] = rect(&["panel", "copy", "long-status"]);
        assert!(short_x >= copy_x && short_x + short_width < copy_x + copy_width);
        assert!(long_x >= copy_x && long_x + long_width <= copy_x + copy_width);
        assert!(long_width > short_width && long_height > short_height);
    }

    fn a_wide_window_puts_the_copy_beside_the_picture_and_a_compact_one_stacks_them() {
    if !in_the_child("a_wide_window_puts_the_copy_beside_the_picture_and_a_compact_one_stacks_them") {
        return;
    }
    let open = open("1120", "780");
    let (copy, art) = (rect(&open, &["panel", "copy"]), rect(&open, &["panel", "artwork"]));
    assert!(
        art[0] >= copy[0] + copy[2] && art[1] < copy[1] + copy[3],
        "1120 px: the picture sits beside the copy: copy {copy:?}, picture {art:?}"
    );
    assert!(open.root.set_text("preferences", "fixedWidth", "430"));
    support::settle();
    let stacked = support::until(|| {
        let (copy, art) = (rect(&open, &["panel", "copy"]), rect(&open, &["panel", "artwork"]));
        art[1] >= copy[1] + copy[3]
    });
    assert!(
        stacked,
        "compact: the picture sits under the copy: copy {:?}, picture {:?}",
        rect(&open, &["panel", "copy"]),
        rect(&open, &["panel", "artwork"])
    );
}

    fn the_status_is_a_status_the_name_is_brand_sized_and_the_note_is_muted() {
        if !in_the_child("the_status_is_a_status_the_name_is_brand_sized_and_the_note_is_muted") {
            return;
        }
        let open = open("1120", "780");
        assert_eq!(
            open.root.accessible_role(&object(&["panel", "copy", "status"])),
            Some(0x17),
            "the live status line has the StatusBar role"
        );
        let (name, terms) = (
            point_size(&open, &["panel", "copy", "name"]),
            point_size(&open, &["panel", "copy", "terms"]),
        );
        assert!(name > terms, "the brand name ({name} pt) is larger than the body ({terms} pt)");
        assert_ne!(
            open.text(&object(&["panel", "copy", "terms"]), "color"),
            open.text(&object(&["panel", "copy", "name"]), "color"),
            "the note is drawn in the muted text colour"
        );
    }

    fn every_feature_row_leads_with_its_glyph_wide_and_compact() {
        if !in_the_child("every_feature_row_leads_with_its_glyph_wide_and_compact") {
            return;
        }
        let open = open("1120", "780");
        for width in ["1120", "430"] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            for (key, _) in FEATURES {
                let name = glyph(key);
                let drawn = support::until(|| {
                    open.root.item_rect(&name).is_some_and(|[_, _, w, h]| w > 0.0 && h > 0.0)
                        && open.root.text_of(&name, "visible").as_deref() == Some("true")
                });
                assert!(drawn, "{width} px: the row {key} paints its glyph: {:?}", open.root.item_rect(&name));
                let label = format!("settings-row-{key}-label");
                let ([gx, _, gw, _], [lx, ..]) = (
                    open.root.item_rect(&name).expect("the glyph is drawn"),
                    open.root.item_rect(&label).unwrap_or_else(|| panic!("{label} is not drawn")),
                );
                assert!(gx + gw <= lx, "{width} px: the glyph of {key} leads its copy: glyph at {gx}+{gw}, copy at {lx}");
            }
        }
    }

    fn stacked_form_row_places_both_grouped_buttons_below_the_copy() {
        if !in_the_child("stacked_form_row_places_both_grouped_buttons_below_the_copy") {
            return;
        }
        let open = open("1120", "780");
        for width in ["1120", "430"] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            let bounds = |part| {
                let name = format!("settings-row-stacked-{part}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("{width} px: {name} is not drawn"))
            };
            let [x, y, _, height] = bounds("path");
            let [choose_x, choose_y, choose_width, choose_height] = bounds("choose");
            let [disable_x, disable_y, disable_width, disable_height] = bounds("disable");
            assert!(choose_width > 0.0 && choose_height > 0.0);
            assert!(disable_width > 0.0 && disable_height > 0.0);
            assert!(choose_y >= y + height - 1.0, "{width} px: choose overlaps the path");
            assert!(disable_y >= choose_y + choose_height - 1.0, "{width} px: buttons overlap");
            assert!((choose_x - x).abs() <= 1.0 && (disable_x - x).abs() <= 1.0,
                "{width} px: copy and controls do not share their leading edge");
        }
    }

    /// The rows of a list the core draws as one card stand on its fill, edge to edge, with the
    /// label at their start; the rows of a form have no card.
    fn the_rows_of_a_declared_list_stand_on_one_card() {
        if !in_the_child("the_rows_of_a_declared_list_stand_on_one_card") {
            return;
        }
        let open = open("1120", "2000");
        let rect = |name: &str| open.root.item_rect(name).unwrap_or_else(|| panic!("{name} is not drawn"));
        let lines = LINES.map(|key| format!("settings-line-{key}"));
        let rows = [&["settings-row-automatic".to_owned()][..], &lines[..]].concat();
        for row in &rows {
            let card = format!("{row}-card");
            assert_eq!(open.root.text_of(&card, "visible").as_deref(), Some("true"), "{card}");
            assert_eq!(rect(&card)[2], rect(row)[2], "{row} spans the card");
            let inset = rect(&format!("{row}-label"))[0] - rect(row)[0];
            assert!(inset <= 24.0, "the label of {row} starts at its edge, not at {inset}");
        }
        for pair in lines.windows(2) {
            let ([_, y, _, h], [_, next, ..]) = (rect(&pair[0]), rect(&pair[1]));
            // The core leaves a hairline between two rows of a list, as on every other page.
            assert!((0.0..=1.0).contains(&(next - y - h)), "{pair:?} share one card: {y} + {h}, {next}");
        }
        assert_eq!(open.text("settings-row-stacked-card", "visible"), "false");
        HEARD.with_borrow_mut(Vec::clear);
        for (key, line) in LINES.iter().zip(&lines) {
            let button = format!("settings-action-{key}-use");
            let ([_, y, _, h], [_, top, _, high]) = (rect(&button), rect(line));
            assert!(y >= top && y + h <= top + high, "{button} stands in {line}");
            open.click(&button, "press the button of a line");
        }
        let card = page().child("list").child("card");
        assert_eq!(
            HEARD.with_borrow(Vec::clone),
            LINES.map(|key| (card.keyed("line", key).child("use").to_string(), Edit::Press))
        );
        keep_both_schemes(open.root, "contributed-lists");
    }

    /// The page draws its levels again after a press.
    fn a_press_on_a_level_keeps_the_keyboard_on_it() {
        if !in_the_child("a_press_on_a_level_keeps_the_keyboard_on_it") {
            return;
        }
        let open = open("1120", "2000");
        let levels = page().child("access").child("card").keyed("row", "levels").child("level");
        for key in ["change", "see"] {
            let level = levels.keyed("level", key).to_string();
            assert!(open.root.emit(&level, "forceActiveFocus"), "no {level}");
            open.click(&level, "press a level");
            assert!(support::until(|| open.text(&level, "checked") == "true"), "{key}");
            assert!(
                support::until(|| open.text(&level, "activeFocus") == "true"),
                "{key} lost the focus"
            );
        }
    }

    /// Buttons a group below the controls of a row are drawn on the axis the core declares, and
    /// each press reaches the page.
    fn a_line_of_buttons_inside_the_controls_of_a_row_is_drawn_and_answers() {
        if !in_the_child("a_line_of_buttons_inside_the_controls_of_a_row_is_drawn_and_answers") {
            return;
        }
        let open = open("1120", "780");
        for (width, stacked) in [("1120", false), ("430", true)] {
            assert!(open.root.set_text("preferences", "fixedWidth", width));
            support::settle();
            let bounds = |key: &str| {
                let name = format!("settings-row-nested-{key}");
                open.root.item_rect(&name).unwrap_or_else(|| panic!("{width} px: {name} is not drawn"))
            };
            let [[_, first, _, height], [_, second, ..]] = NESTED.map(bounds);
            assert_eq!(second >= first + height, stacked, "{width} px: {first}+{height}, {second}");
        }
        HEARD.with_borrow_mut(Vec::clear);
        for key in NESTED {
            open.click(&format!("settings-row-nested-{key}"), "press a button of the line");
        }
        let line = nested_line(&page().child("features"));
        assert_eq!(
            HEARD.with_borrow(Vec::clone),
            NESTED.map(|key| (line.child(key).to_string(), Edit::Press))
        );
    }

    /// A tag beside the name of a row is a pill, and a button with no words is its symbol with
    /// the name the core gives it.
    fn a_row_draws_a_tag_beside_its_name_and_a_button_that_is_a_symbol() {
        if !in_the_child("a_row_draws_a_tag_beside_its_name_and_a_button_that_is_a_symbol") {
            return;
        }
        let open = open("1120", "6000");
        let tag = marked_title(&page()).child("in-use").to_string();
        let [_, _, width, height] = open.root.item_rect(&tag).expect("the tag is drawn as a pill");
        assert!(width > 0.0 && height > 0.0, "the tag has an area: {width} x {height}");
        let edit = "settings-row-marked-edit";
        assert!(open.text(edit, "icon.source").starts_with("image://tessera-symbol/"));
        assert_eq!(open.root.accessible_name(edit).as_deref(), Some("Edit marked"));
    }

    /// The controls of a row that stacks start under its words, though the core centres them on
    /// the line of the wide row.
    fn the_controls_of_a_stacked_row_start_under_its_words() {
        if !in_the_child("the_controls_of_a_stacked_row_start_under_its_words") {
            return;
        }
        let open = open("1120", "6000");
        let part = |name: &str| {
            let name = format!("settings-row-marked-{name}");
            open.root.item_rect(&name).unwrap_or_else(|| panic!("{name} is not drawn"))
        };
        let ([place_x, ..], [edit_x, ..]) = (part("place"), part("edit"));
        assert!(edit_x > place_x + 100.0, "wide: the button stands at the end of the row");
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        support::settle();
        let ([place_x, place_y, _, height], [edit_x, edit_y, ..]) = (part("place"), part("edit"));
        assert!(edit_y >= place_y + height - 1.0, "narrow: the button stands under the words");
        assert!((edit_x - place_x).abs() <= 1.0, "narrow: {edit_x} is not {place_x}");
    }

    /// The core gives a text field the whole width of a row that stacks.
    fn a_text_field_fills_a_stacked_row() {
        if !in_the_child("a_text_field_fills_a_stacked_row") {
            return;
        }
        let open = open("1120", "6000");
        let part = |name: &str| {
            let name = format!("settings-row-typed-{name}");
            open.root.item_rect(&name).unwrap_or_else(|| panic!("{name} is not drawn"))
        };
        let ([title_x, ..], [field_x, ..]) = (part("title"), part("field"));
        assert!(field_x > title_x + 100.0, "wide: the field stands beside the words");
        assert!(open.root.set_text("preferences", "fixedWidth", "430"));
        support::settle();
        let ([title_x, _, title_width, _], [x, _, width, _]) = (part("title"), part("field"));
        assert!((x - title_x).abs() <= 1.0, "narrow: {x} is not {title_x}");
        assert!((width - title_width).abs() <= 1.0, "narrow: {width} is not {title_width}");
    }

    /// The name and the order number of a row take the weight and the ink the core declares.
    fn the_texts_of_a_row_take_the_weight_and_the_ink_of_the_core() {
        if !in_the_child("the_texts_of_a_row_take_the_weight_and_the_ink_of_the_core") {
            return;
        }
        let open = open("1120", "6000");
        let (name, place) = ("settings-row-marked-name", "settings-row-marked-place");
        for text in [name, place] {
            assert_eq!(open.text(text, "font.weight"), Weight::Semibold.css().to_string(), "{text}");
        }
        let (plain, muted) = (&["panel", "copy", "name"], &["panel", "copy", "terms"]);
        assert_eq!(open.text(name, "color"), open.text(&object(plain), "color"));
        assert_eq!(open.text(place, "color"), open.text(&object(muted), "color"));
        assert_ne!(open.text(name, "color"), open.text(place, "color"));
    }

    /// The order number of a row is drawn, and a screen reader does not read it.
    fn a_decorative_text_of_a_row_is_drawn_and_not_read() {
        if !in_the_child("a_decorative_text_of_a_row_is_drawn_and_not_read") {
            return;
        }
        let open = open("1120", "6000");
        assert_eq!(open.text("settings-row-marked-place", "text"), "7");
        let read = open.root.accessible_names("settings-row-marked").expect("the row is drawn");
        let read: Vec<_> = read.lines().collect();
        assert!(read.contains(&"marked"), "{read:?}");
        assert!(!read.contains(&"7"), "{read:?}");
    }

    fn every_text_a_contributed_page_declares_is_drawn() {
        if !in_the_child("every_text_a_contributed_page_declares_is_drawn") {
            return;
        }
        let open = open("1120", "6000");
        let faults = super::declared_nodes::faults_at_each_width(&open);
        assert!(faults.is_empty(), "not drawn:\n{}", faults.join("\n"));
    }

    fn a_search_answer_scrolls_to_its_control_and_focuses_it() {
        if !in_the_child("a_search_answer_scrolls_to_its_control_and_focuses_it") {
            return;
        }
        let open = open("1120", "420");
        let page = open.page_of(SECTION);
        let act = object(&["foot", "act"]);
        assert!(open.root.invoke_text("selectSection", ANCHOR, i32::try_from(page).unwrap()));
        assert!(
            support::until(|| open.root.text_of(&act, "activeFocus").as_deref() == Some("true")),
            "the anchored control takes the focus"
        );
        let height = open.number("preferences", "height");
        let shown = support::until(|| {
            let [_, y, _, h] = rect(&open, &["foot", "act"]);
            y >= 0.0 && y + h <= height
        });
        assert!(shown, "the control is scrolled into view: {:?} in {height}", rect(&open, &["foot", "act"]));
    }

    /// A control the page holds outside any row, on the page itself or in a group with no row, is
    /// drawn with its name, and what the reader does to it reaches the page.
    fn a_control_outside_any_row_is_drawn_and_answers() {
        if !in_the_child("a_control_outside_any_row_is_drawn_and_answers") {
            return;
        }
        let open = open("1120", "780");
        let name = open.state.text(ids::UI_SECTION_ACTIONS.as_str());
        for at in [&[][..], &["group"][..]] {
            let id = |key: &'static str| object(&[at, &[key]].concat());
            for key in LOOSE {
                let control = id(key);
                let drawn = open.root.item_rect(&control).is_some_and(|[_, _, w, h]| w > 0.0 && h > 0.0);
                assert!(drawn, "{control} is not drawn");
                assert_eq!(open.text(&control, "visible"), "true", "{control}");
                assert_eq!(open.root.accessible_name(&control).as_deref(), Some(name.as_str()), "{control}");
            }
            HEARD.with_borrow_mut(Vec::clear);
            assert!(open.root.set_text(&id("switch"), "checked", "true"));
            assert!(open.root.emit(&id("switch"), "toggled"));
            assert!(open.root.emit_int(&id("choice"), "activated", 1));
            assert!(open.root.set_text(&id("number"), "value", "5"));
            assert!(open.root.emit(&id("number"), "valueModified"));
            assert!(open.root.set_text(&id("entry"), "text", "second"));
            assert!(open.root.emit(&id("entry"), "editingFinished"));
            assert!(open.root.set_text(&id("color"), "text", "#445566"));
            assert!(open.root.emit(&id("color"), "editingFinished"));
            support::settle();
            assert_eq!(
                HEARD.with_borrow(Vec::clone),
                [
                    (id("switch"), Edit::Toggle(true)),
                    (id("choice"), Edit::Choice(1)),
                    (id("number"), Edit::Number(5)),
                    (id("entry"), Edit::Text("second".to_owned())),
                    (id("color"), Edit::Text("#445566".to_owned())),
                ]
            );
        }
        assert!(open.root.scroll_to_end());
        support::settle();
        keep_both_schemes(open.root, "contributed-loose-controls");
    }
}
