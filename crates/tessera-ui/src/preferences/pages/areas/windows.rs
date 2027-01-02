// SPDX-License-Identifier: GPL-3.0-or-later
//! The list of windows of the Areas page.

use super::*;
use crate::preferences::PlacementState;

/// The heading of the list and the search over it.
pub(super) fn head(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &AreasState,
    shown: Option<u32>,
    scope: Option<&MonitorScopeSpec>,
) -> TreeNode {
    let head = page.child("head");
    let name = shown.map_or_else(
        || TextArg::Data(String::new()),
        |id| {
            let area = destination_arg(state, id);
            match scope {
                Some(scope) => TextArg::Text(
                    TextRef::new(tessera_i18n::ids::UI_AREAS_CARD_CAPTION_2)
                        .arg("first", area)
                        .arg("second", TextArg::Data(scope.monitor_label())),
                ),
                None => area,
            }
        },
    );
    TreeNode::new(head.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            compact: Compact::Stack,
            // The heading is separated from the board by a section.
            lead: Some(Spacing::Section),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(head.child("title"), NodeKind::Info)
                .with_text(TextRef::new(areas_text::HEADING).arg("name", name))
                .with_heading(HeadingLevel::Two)
                .with_layout(LayoutSpec {
                    size: SizeRule::Fill,
                    // `.list-head h3 { font-weight: 650 }`.
                    weight: Weight::Heading,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_child(
            bindings
                .control(head.child("search"), NodeKind::TextField, Message::Search)
                // The field shows the example; the name a reader hears says what it searches.
                .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH_PLACEHOLDER))
                .with_accessible_name(TextRef::new(tessera_i18n::ids::UI_AREAS_SEARCH))
                .with_state(NodeState::Text(state.query().to_owned()))
                .with_look(Look::ListFilter)
                .with_anchor("session.window-search")
                .with_read_only()
                .with_layout(LayoutSpec {
                    size: SizeRule::AtLeast(Measure::FilterFieldMinWidth),
                    ..LayoutSpec::of(NodeKind::TextField)
                }),
        )
}

pub(super) fn window_row(
    bindings: &mut Bindings,
    list: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    window: &AreaWindow,
    in_main_pane: bool,
) -> TreeNode {
    let id = list.keyed("row", window.window.raw().to_string());
    let app = TextArg::Data(window.app_name.clone());
    let place = area_arg(state, window.area);
    let label = match &window.title {
        Some(title) => TextRef::new(tessera_i18n::ids::UI_AREAS_WINDOW_LABEL)
            .arg(
                "title",
                TextArg::Data(super::super::rules::safe_title(title)),
            )
            .arg("app", app.clone())
            .arg("area", place),
        None => TextRef::new(tessera_i18n::ids::UI_AREAS_WINDOW_LABEL_UNTITLED)
            .arg("app", app.clone())
            .arg("area", place),
    };
    let (mode, tone) = match window.state {
        PlacementState::Tiled => (tessera_i18n::ids::UI_AREAS_ORGANIZED, TagTone::Brand),
        PlacementState::Floating => (tessera_i18n::ids::UI_AREAS_FLOATING, TagTone::Muted),
        PlacementState::FullScreen => (tessera_i18n::ids::UI_AREAS_FULL_SCREEN, TagTone::Muted),
    };
    // The row is two groups: what it says (the check box, the icon, the names, the state) and
    // what it offers (the pop-up and the rule button), one line each in the narrow form.
    let (says, controls) = (id.child("says"), id.child("controls"));
    let offered = destinations(
        state,
        state
            .row_destinations(model, window)
            .into_iter()
            .map(|(id, _)| id),
    );
    // The pop-up shows "Move to…" until a destination is chosen.
    let move_to = (!offered.is_empty()).then(|| {
        bindings
            .control(
                controls.child("move"),
                NodeKind::Choice,
                Message::MoveOne(window.window),
            )
            .with_text(TextRef::new(areas_text::MOVE_TO))
            .with_accessible_name(TextRef::new(areas_text::MOVE_TO_FOR).arg("app", app.clone()))
            .with_options(offered, None)
    });
    // The icon button carries no text: its name is what a reader speaks.
    let rule = bindings
        .control(
            controls.child("rule"),
            NodeKind::Button,
            Message::Rule(window.window),
        )
        .with_symbol(Symbol::Section(SectionId::Rules))
        // `.win-row .ibtn`: a bare glyph, no button frame.
        .with_look(Look::Borderless)
        .with_accessible_name(
            TextRef::new(tessera_i18n::ids::UI_AREAS_CREATE_RULE_FOR).arg("app", app),
        );
    // Without it no window can be selected, so the bar of the selection never shows.
    let select = bindings
        .control(
            says.child("select"),
            NodeKind::Switch,
            Message::Select(window.window),
        )
        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SELECT_HINT))
        .with_state(NodeState::Checked(state.is_selected(window.window)))
        .with_look(Look::Checkbox);
    // The icon of the application: the system's own when it has one, the glyph otherwise.
    let icon = TreeNode::new(says.child("icon"), NodeKind::Diagram)
        .with_text(TextRef::verbatim(&window.app))
        .with_symbol(Symbol::Application(AppGlyph::of([
            window.app.as_str(),
            window.app_name.as_str(),
        ])))
        // `.app-ic` draws the glyph in `var(--brand)`.
        .with_symbol_ink(SymbolInk::Brand)
        .with_decorative(true);
    let copy = says.child("copy");
    let names = TreeNode::new(copy.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            // `.win-row .copy small { display: block }`: the title sits under the name, with
            // no space between them.
            gap: None,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(copy.child("app"), NodeKind::Info)
                .with_text(TextRef::verbatim(&window.app_name))
                .with_layout(LayoutSpec {
                    // `.win-row .copy strong { font-weight: 600 }`.
                    weight: Weight::Semibold,
                    // One line: a name never breaks inside a word when the title under it is shorter.
                    lines: std::num::NonZeroU8::new(1),
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_children(window.title.as_ref().map(|title| {
            TreeNode::new(copy.child("title"), NodeKind::Note)
                .with_text(TextRef::verbatim(super::super::rules::short_area_title(
                    title,
                )))
                .with_accessible_name(TextRef::verbatim(super::super::rules::safe_title(title)))
                .with_layout(LayoutSpec {
                    lines: std::num::NonZeroU8::new(1),
                    ..LayoutSpec::of(NodeKind::Note)
                })
        }));
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_accessible_name(label)
        .with_look(Look::WindowRow)
        .with_state(NodeState::Checked(state.is_selected(window.window)))
        .with_layout(LayoutSpec {
            gap: Some(Spacing::RowPadH),
            // A selected row is filled as the row of a list that is picked (`--sel`).
            selected_fill: Some(model.drawn.selected_fill()),
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(
            TreeNode::new(says, NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::RowPadH),
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(move_to.as_ref().map(|_| {
                    TreeNode::new(id.child("says").child("grip"), NodeKind::Diagram)
                        .with_symbol(Symbol::Grip)
                        .with_decorative(true)
                }))
                .with_child(select)
                .with_child(icon)
                .with_child(names)
                .with_child(
                    TreeNode::new(id.child("says").child("mode"), NodeKind::Info)
                        .with_text(TextRef::new(mode))
                        .with_look(Look::Tag(tone)),
                )
                // `w.mainPane && !w.float`: a second tag beside "Arranged", never on a floating window.
                .with_children(
                    (window.state == PlacementState::Tiled && (in_main_pane || window.main_pane))
                        .then(|| {
                            TreeNode::new(id.child("says").child("pane"), NodeKind::Info)
                                .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_MAIN_PANE))
                                .with_look(Look::Tag(TagTone::Muted))
                        }),
                )
                .with_children(window.sticky.then(|| {
                    TreeNode::new(id.child("says").child("sticky"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_STICKY))
                        .with_look(Look::Tag(TagTone::Muted))
                }))
                .with_children(window.scratchpad.then(|| {
                    TreeNode::new(id.child("says").child("scratchpad"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_SCRATCHPAD))
                        .with_look(Look::Tag(TagTone::Muted))
                }))
                .with_children(window.zoomed.then(|| {
                    TreeNode::new(id.child("says").child("zoomed"), NodeKind::Info)
                        .with_text(TextRef::new(tessera_i18n::ids::UI_AREAS_ZOOMED))
                        .with_look(Look::Tag(TagTone::Brand))
                })),
        )
        .with_child(
            TreeNode::new(controls, NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::RowPadH),
                    // Past the check box and the icon, so the controls stand under the names in
                    // the narrow form; the wide form keeps them on the line with no padding.
                    pad: Some(Spacing::CompactIndent),
                    compact: Compact::Indent,
                    span_compact: Span::Full,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(move_to)
                .with_child(rule),
        )
}

/// What the list says when it has no window: no match for the search, or none in the card.
pub(super) fn empty_list(list: &NodeId, searching: bool) -> TreeNode {
    let (title, hint) = if searching {
        (
            tessera_i18n::ids::UI_AREAS_EMPTY_SEARCH,
            areas_text::EMPTY_SEARCH_HINT,
        )
    } else {
        (
            tessera_i18n::ids::UI_AREAS_EMPTY_AREA,
            areas_text::EMPTY_HINT,
        )
    };
    let empty = list.child("empty");
    TreeNode::new(empty.clone(), NodeKind::Group)
        .with_look(Look::EmptyList)
        .with_layout(LayoutSpec {
            align: Align::Center,
            gap: Some(Spacing::Tight),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(empty.child("title"), NodeKind::Info)
                .with_text(TextRef::new(title))
                .with_layout(LayoutSpec {
                    weight: Weight::Bold,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_child(
            TreeNode::new(empty.child("hint"), NodeKind::Note).with_text(TextRef::new(hint)),
        )
}

/// The windows of the card shown, or the reason there are none to list.
pub(super) fn body(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &AreasState,
    model: &PreferencesModel,
    windows: &[AreaWindow],
    unavailable: Option<TextRef>,
) -> TreeNode {
    if let Some(reason) = unavailable {
        // The reason stands where the list would, so a search for the windows lands on it.
        return TreeNode::new(page.child("unavailable"), NodeKind::Note)
            .with_text(reason)
            .with_anchor("session.windows");
    }
    let list = page.child("windows");
    let main_limit = usize::try_from(model.main_pane_count).unwrap_or(usize::MAX);
    let mut tiled_seen = 0usize;
    let rows: Vec<TreeNode> = windows
        .iter()
        .enumerate()
        .map(|(at, window)| {
            let in_main = if window.state != PlacementState::Tiled {
                false
            } else {
                let current = tiled_seen;
                tiled_seen += 1;
                current < main_limit
            };
            let mut row = window_row(bindings, &list, state, model, window, in_main);
            // A line sets a row apart from the one above it.
            row.layout.divider = at > 0;
            row
        })
        .collect();
    let empty = rows
        .is_empty()
        .then(|| empty_list(&list, !state.query().trim().is_empty()));
    TreeNode::new(list, NodeKind::List)
        .with_look(Look::RowList)
        .with_anchor("session.windows")
        .with_layout(LayoutSpec {
            // The list sits a heading gap under its heading; its rows touch,
            // a line sets one apart from the next.
            gap: None,
            lead: Some(Spacing::Heading),
            flush: true,
            ..LayoutSpec::of(NodeKind::List)
        })
        .with_children(rows)
        .with_children(empty)
}
