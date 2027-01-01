// SPDX-License-Identifier: GPL-3.0-or-later
//! Row fixtures for the contributed page: lists, marked profiles, and loose controls.

use super::*;

/// The names of the lines of [`lists`].
pub(super) const LINES: [&str; 3] = ["docked", "meeting", "travel"];

/// Lists of rows the core draws as cards (`Look::RowList`), as the Profiles page declares them: a
/// card with the row of a switch, and a titled list of names with a note and a button each. Then
/// a row of levels, as the agents page declares it.
pub(super) fn lists(page: &NodeId) -> [TreeNode; 3] {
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
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    gap: Some(Spacing::RowDescription),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(copy.child("title"), NodeKind::Button)
                        .with_layout(LayoutSpec {
                            flush: true,
                            ..LayoutSpec::of(NodeKind::Button)
                        })
                        .with_look(Look::Borderless)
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
                .with_children([
                    level("none", false),
                    level("see", !may_change),
                    level("change", may_change),
                ]),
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
pub(super) fn marked_title(page: &NodeId) -> NodeId {
    page.child("marked")
        .keyed("row", "marked")
        .child("copy")
        .child("title")
}

/// A row with a number that is only drawn, a tag beside its name and a button that is only a
/// symbol, as the Profiles page declares the profile in use. Under it, a row with a text field.
pub(super) fn marked(page: &NodeId) -> TreeNode {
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
pub(super) const LOOSE: [&str; 5] = ["switch", "choice", "number", "entry", "color"];

/// One control of each kind of [`LOOSE`] under `parent`, with no row around it.
pub(super) fn loose(parent: &NodeId) -> Vec<TreeNode> {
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
pub(super) const FEATURES: [(&str, Symbol); 2] = [
    ("edit", Symbol::Edit),
    ("layouts", Symbol::Section(SectionId::Layouts)),
];

/// A card of rows, each a glyph before its copy, as the Pro page lists its features.
pub(super) fn features(page: &NodeId) -> TreeNode {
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
pub(super) const NESTED: [&str; 2] = ["choose", "disable"];

/// The line that holds the buttons of the row `nested` of `features`.
pub(super) fn nested_line(features: &NodeId) -> NodeId {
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
pub(super) fn glyph(key: &str) -> String {
    page()
        .child("features")
        .child("card")
        .keyed("row", key)
        .child("glyph")
        .to_string()
}
