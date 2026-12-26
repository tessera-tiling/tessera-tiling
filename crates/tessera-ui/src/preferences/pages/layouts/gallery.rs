// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout gallery: the cycle, its rows and the main pane options.

use super::super::rows::{LINE_ROW, limit_line};
use super::*;

/// The sizes of the main pane, in percent, that its slider stops at. A size between or outside
/// them (a shortcut, a dragged window edge, the file) stays until the user moves the slider.
pub const MAIN_PANE_SIZES: [u32; 5] = [30, 40, 50, 60, 70];

/// The numbers under the slider, each under its step: the slider says its value, so they are
/// for the eye alone.
fn step_labels(id: &NodeId, percent: u32) -> TreeNode {
    let last = MAIN_PANE_SIZES[MAIN_PANE_SIZES.len() - 1];
    let label = |size: u32| {
        let on = size == percent;
        TreeNode::new(id.keyed("step", size.to_string()), NodeKind::Info)
            .with_text(TextRef::verbatim(size.to_string()))
            .with_decorative(true)
            .with_layout(LayoutSpec {
                // The numbers are equally wide, so equal parts before the last one put each number
                // under its step, from one end of the track to the other.
                size: if size == last {
                    SizeRule::Intrinsic
                } else {
                    SizeRule::Fill
                },
                text: Some(Text::Caption),
                weight: if on {
                    Weight::Semibold
                } else {
                    Weight::Regular
                },
                ink: Some(if on {
                    Color::Text
                } else {
                    Color::SecondaryText
                }),
                ..LayoutSpec::of(NodeKind::Info)
            })
    };
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            gap: None,
            compact: Compact::Keep,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_children(MAIN_PANE_SIZES.into_iter().map(label))
}

/// The main pane the card of `shown` draws and its controls show: the one in force for the
/// layout in use, and for another layout the one it starts with, which keeps the count.
pub(super) fn main_pane_of(shown: LayoutId, model: &PreferencesModel) -> PreviewSpacing {
    let in_force = previews::spacing_of(model);
    if shown == model.selected_layout {
        return in_force;
    }
    PreviewSpacing {
        main_pane_ratio_percent: PreviewSpacing::default().main_pane_ratio_percent,
        ..in_force
    }
}

/// The heading of the main pane and its two controls, in the card of the layout shown: its
/// count and its size, the size with its unit. A layout with no main pane has the line that
/// says so instead of the controls, and the size is offered only where the layout uses it. The
/// controls change the layout in use: on the card of another layout they are disabled, and the
/// line under them says why.
pub(super) fn main_pane(
    bindings: &mut Bindings,
    knobs: &NodeId,
    shown: LayoutId,
    model: &PreferencesModel,
    refused: Option<&TextRef>,
) -> Vec<TreeNode> {
    let heading = TreeNode::new(knobs.child("heading"), NodeKind::Info)
        .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_MAIN_AREA))
        .with_heading(HeadingLevel::Three)
        // Small, semibold and muted (`.knobs h4`).
        .with_look(Look::Muted)
        .with_layout(LayoutSpec {
            text: Some(Text::Subhead),
            weight: Weight::Semibold,
            ..LayoutSpec::of(NodeKind::Info)
        });
    if !shown.is_paned() {
        return vec![
            heading,
            TreeNode::new(knobs.child("no-main-pane"), NodeKind::Note)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_NO_MAIN_PANE)),
        ];
    }
    let in_use = shown == model.selected_layout;
    let main = main_pane_of(shown, model);
    let percent = main.main_pane_ratio_percent;
    let reason = (!in_use).then(|| {
        TreeNode::new(knobs.child("main-pane-not-in-use"), NodeKind::Note).with_text(TextRef::new(
            tessera_i18n::ids::UI_LAYOUTS_MAIN_PANE_NOT_IN_USE,
        ))
    });
    let described: Vec<NodeId> = reason.iter().map(|line| line.id.clone()).collect();
    // Keyed like the row of any page, so the one rule that reads a number reads these.
    let count = slider_bounds(ControlId::MainPaneCount.id()).map(|(low, high)| NumberState {
        value: main.main_pane_count,
        low,
        high,
        step: 1,
        draft: None,
    });
    let count_row = knobs.keyed("row", ControlId::MainPaneCount.id());
    // Why the last number was refused: under the title, beside the box. The limit of the box is
    // told meanwhile no more.
    let refusal = refused.filter(|_| in_use).map(|reason| {
        TreeNode::new(count_row.child("reason"), NodeKind::Note)
            .with_level(Level::Failure)
            .with_symbol(Symbol::Level(Level::Warning))
            .with_live(crate::toolkit::component::Live::Assertive)
            .with_layout(LayoutSpec {
                ink: Some(Color::Danger),
                ..LayoutSpec::of(NodeKind::Note)
            })
            .with_text(reason.clone())
    });
    let limit = count
        .as_ref()
        .filter(|_| in_use && refusal.is_none())
        .and_then(|count| limit_line(knobs.child("main-pane-count-limit"), count));
    let mut number = |id: NodeId, control: ControlId, state: Option<NumberState>| {
        let state = state.map_or(NodeState::None, NodeState::Number);
        bindings
            .control(id, NodeKind::Number, Message::Control)
            .with_text(TextRef::new(control.label_id()))
            .with_state(state)
            .with_anchor(control.id())
            .with_enabled(in_use)
            .with_described_by(described.clone())
    };
    let count_box = number(count_row.child("control"), ControlId::MainPaneCount, count)
        .with_stepper()
        .with_described_by(refusal.iter().chain(&limit).map(|line| line.id.clone()));
    let mut parts = vec![
        heading,
        TreeNode::new(count_row, NodeKind::ListRow)
            .with_text(TextRef::new(ControlId::MainPaneCount.label_id()))
            .with_look(Look::Knob)
            .with_layout(LayoutSpec {
                // As tall as its box: the knobs of the card stand close.
                size: SizeRule::Intrinsic,
                weight: LayoutSpec::of(NodeKind::Number).weight,
                ..LINE_ROW
            })
            .with_children(refusal)
            .with_child(count_box),
    ];
    parts.extend(limit);
    if shown.uses_main_pane_ratio() {
        parts.push(
            number(
                knobs.keyed("row", ControlId::MainPaneRatio.id()),
                ControlId::MainPaneRatio,
                Some(NumberState {
                    value: percent,
                    low: MAIN_PANE_SIZES[0],
                    high: MAIN_PANE_SIZES[MAIN_PANE_SIZES.len() - 1],
                    step: MAIN_PANE_SIZES[1] - MAIN_PANE_SIZES[0],
                    draft: None,
                }),
            )
            .with_value_text(
                TextRef::new(tessera_i18n::ids::UI_LAYOUTS_MAIN_PANE_SIZE_VALUE)
                    .arg("value", TextArg::Count(percent.into())),
            )
            .with_unit(TextRef::new(tessera_i18n::ids::UI_UNIT_PERCENT))
            .with_look(Look::KnobLine)
            .with_layout(LayoutSpec {
                span: Span::Full,
                ..LayoutSpec::of(NodeKind::Number)
            }),
        );
        parts.push(step_labels(&knobs.child("main-pane-steps"), percent));
    }
    parts.extend(reason);
    parts
}

/// One row of the cycle: the layout at `place`, the handle it is dragged by, its picture, its name and, while it
/// is in use, where. The row of the layout the card shows is the selected one.
pub(super) fn cycle_row(
    bindings: &mut Bindings,
    gallery: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
    place: usize,
    layout: LayoutId,
) -> TreeNode {
    let id = cards::card_id(gallery, layout.key());
    bindings.0.insert(id.clone(), Message::Show(place));
    let name = TextRef::new(layout_message(layout));
    let copy_id = id.child("copy");
    let in_use = state.in_use_text(layout).map(|text| {
        TreeNode::new(copy_id.child("in-use"), NodeKind::Info)
            .with_text(text)
            .with_level(Level::Success)
            .with_live(crate::toolkit::component::Live::Polite)
            .with_layout(LayoutSpec {
                // `.cycle-pick small`: the status line under the name.
                text: Some(Text::Status),
                // One line, cut at its tail; the whole text is the accessible name.
                lines: Some(std::num::NonZeroU8::MIN),
                size: SizeRule::Fill,
                ink: Some(crate::toolkit::names::Color::Accent),
                ..LayoutSpec::of(NodeKind::Info)
            })
    });
    let described: Vec<NodeId> = in_use.iter().map(|line| line.id.clone()).collect();
    // The handle the row is dragged by; the row's name says its place.
    let grip = TreeNode::new(id.child("grip"), NodeKind::Diagram)
        .with_symbol(Symbol::Grip)
        .with_decorative(true);
    let copy = TreeNode::new(copy_id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            gap: None,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(copy_id.child("name"), NodeKind::Info)
                .with_text(name.clone())
                .with_layout(LayoutSpec {
                    weight: Weight::Semibold,
                    ..LayoutSpec::of(NodeKind::Info)
                }),
        )
        .with_children(in_use);
    TreeNode::new(id.clone(), NodeKind::ListRow)
        .with_accessible_name(
            TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ROW_LABEL)
                .arg(
                    "position",
                    TextArg::Count(crate::preferences::labels::display_ordinal(place)),
                )
                .arg("name", TextArg::Text(name)),
        )
        .with_described_by(described)
        .with_state(NodeState::Checked(state.shown() == layout))
        .with_look(Look::CycleRow)
        .with_layout(LayoutSpec {
            compact: Compact::Keep,
            divider: true,
            // `.cycle-row` has no `min-height`: the picture and the padding set its height.
            size: SizeRule::Intrinsic,
            selected_fill: Some(model.drawn.selected_fill()),
            ..LayoutSpec::of(NodeKind::ListRow)
        })
        .with_child(grip)
        .with_child(previews::thumbnail_preview(
            &id,
            layout.key(),
            layout,
            &model.drawn,
            f64::from(model.drawn.layouts.row_thumbnail_width),
        ))
        .with_child(copy)
}

/// The heading over the cycle (`.list-head h3`), the title that names the boxed list.
pub(super) const CYCLE_TITLE: tessera_i18n::Message = tessera_i18n::ids::UI_SECTION_LAYOUTS_CYCLE;

/// The cycle column: its title above the list.
pub(super) fn cycle(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
) -> TreeNode {
    let head = head_row_id(page);
    TreeNode::new(cycle_id(page), NodeKind::Group)
        .with_layout(LayoutSpec {
            size: SizeRule::Fill,
            gap: Some(Spacing::Related),
            flush: true,
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_child(
            TreeNode::new(head.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::Related),
                    // The list starts at the height of the card beside it, under the hint.
                    shared_extent: Some(SharedExtent::Height),
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(heading(page)),
        )
        .with_child(gallery(bindings, page, state, model))
}

/// The hint over the card of the layout shown (`.cycle-hint`); in the compact form it stands
/// under the list.
pub(super) fn reorder_hint(page: &NodeId, model: &PreferencesModel) -> TreeNode {
    use tessera_i18n::ids::{
        UI_LAYOUTS_REORDER_HINT, UI_LAYOUTS_REORDER_HINT_AFTER_DOWN,
        UI_LAYOUTS_REORDER_HINT_BEFORE_ALT, UI_LAYOUTS_REORDER_HINT_BEFORE_DOWN,
    };

    let id = reorder_hint_id(page);
    let alt = crate::preferences::shortcuts::base_key_text(
        tessera_i18n::ids::UI_KEY_ALT,
        model.general.terms.modifier_names,
    );
    let prose = |name, message| {
        TreeNode::new(id.child(name), NodeKind::Info)
            .with_text(TextRef::new(message))
            .with_look(Look::Help)
    };
    let keycap = |name, text| {
        TreeNode::new(id.child(name), NodeKind::Info)
            .with_text(text)
            .with_look(Look::Keycap)
    };
    TreeNode::new(id.clone(), NodeKind::Group)
        .with_layout(LayoutSpec {
            axis: Axis::Horizontal,
            align: Align::Center,
            gap: None,
            wrap: true,
            shared_extent: Some(SharedExtent::Height),
            ..LayoutSpec::of(NodeKind::Group)
        })
        .with_accessible_name(
            TextRef::new(UI_LAYOUTS_REORDER_HINT).arg("alt", TextArg::Text(alt.clone())),
        )
        .with_children([
            prose("before-alt", UI_LAYOUTS_REORDER_HINT_BEFORE_ALT),
            // The keycap is a word of the sentence before it: it runs on in its last line.
            keycap("alt", alt).with_layout(LayoutSpec {
                inline_run: true,
                ..LayoutSpec::of(NodeKind::Info)
            }),
            TreeNode::new(id.child("plus"), NodeKind::Info)
                .with_text(TextRef::verbatim(" + "))
                .with_look(Look::Help),
            keycap("up", TextRef::verbatim("↑")),
            prose("before-down", UI_LAYOUTS_REORDER_HINT_BEFORE_DOWN),
            keycap("down", TextRef::verbatim("↓")),
            prose("after-down", UI_LAYOUTS_REORDER_HINT_AFTER_DOWN),
        ])
}

/// The heading over the cycle, the title that names the boxed list.
pub(super) fn heading(page: &NodeId) -> TreeNode {
    TreeNode::new(head_row_id(page).child("heading"), NodeKind::Group)
        .with_text(TextRef::new(CYCLE_TITLE))
        .with_heading(HeadingLevel::Two)
        // Bare: the heading stands over the boxed list, and the list carries the border.
        .with_look(Look::Headed)
}

/// The line of the heading over the cycle (`.list-head`).
pub(super) fn head_row_id(page: &NodeId) -> NodeId {
    cycle_id(page).child("head")
}

/// The tallest the box of the cycle grows in the narrow form before its list scrolls.
pub(super) const CYCLE_COMPACT_MAX_HEIGHT: u32 = 320;

/// The cycle: one row per layout, in cycle order, and in the same list the row that adds one.
/// It takes the height its column has left beside the card.
pub(super) fn gallery(
    bindings: &mut Bindings,
    page: &NodeId,
    state: &CycleState,
    model: &PreferencesModel,
) -> TreeNode {
    let id = gallery_id(page);
    TreeNode::new(id.clone(), NodeKind::List)
        .with_look(Look::Boxed)
        .with_anchor("layouts.gallery")
        .with_reorderable(true)
        // The heading over the list names it (`aria-labelledby`).
        .with_accessible_name(TextRef::new(CYCLE_TITLE))
        .with_layout(LayoutSpec {
            // `.cycle-box`: the room of the column under the header.
            size: SizeRule::Fill,
            // The rows touch: the dividers set them apart.
            gap: None,
            // Narrow, the list stops growing and scrolls inside its frame.
            compact_max_height: Some(CYCLE_COMPACT_MAX_HEIGHT),
            flush: true,
            scrolls: true,
            ..LayoutSpec::of(NodeKind::List)
        })
        .with_children(
            state
                .cycle()
                .iter()
                .enumerate()
                .map(|(place, layout)| cycle_row(bindings, &id, state, model, place, *layout)),
        )
        .with_child(
            bindings
                .control(add_id(page), NodeKind::Button, Message::Add)
                .with_text(TextRef::new(tessera_i18n::ids::UI_LAYOUTS_ADD_LAYOUT))
                .with_symbol(Symbol::Plus)
                .with_look(Look::AddRow)
                .with_layout(LayoutSpec {
                    sticky: true,
                    divider: true,
                    // The line over it spans the list, as the lines between the rows do.
                    span: Span::Full,
                    ..LayoutSpec::of(NodeKind::Button)
                }),
        )
}

/// The id the pictures and parts of the card shown hang under.
pub(super) fn id_of(page: &NodeId) -> NodeId {
    detail_id(page)
}

#[cfg(test)]
mod reorder_hint_tests {
    use super::*;

    #[test]
    fn reorder_hint_has_keycaps_in_every_locale() {
        for locale in tessera_i18n::shipped_locales() {
            let localizer = tessera_i18n::Localizer::with_locale(locale);
            let model = PreferencesModel::new(&localizer);
            let state = CycleState::new(&model, &localizer);
            let page = NodeId::root(crate::toolkit::id::Surface::Preferences);
            let cycle = cycle(&mut Bindings::default(), &page, &state, &model);
            let head = &cycle.children[0];
            tessera_ui_test_support::assert_eq!(head.id, head_row_id(&page));
            tessera_ui_test_support::assert_eq!(cycle.children[1].id, gallery_id(&page));
            let hint = reorder_hint(&page, &model);
            let resolved =
                |part: &TreeNode| part.text.as_ref().expect("hint text").resolve(&localizer);
            let caps: Vec<_> = hint
                .children
                .iter()
                .filter(|node| node.look == Look::Keycap)
                .map(resolved)
                .collect();
            let alt = crate::preferences::shortcuts::base_key_text(
                tessera_i18n::ids::UI_KEY_ALT,
                model.general.terms.modifier_names,
            )
            .resolve(&localizer);
            tessera_ui_test_support::assert_eq!(caps, [alt, "↑".into(), "↓".into()], "{locale}");
            let sentence: String = hint.children.iter().map(resolved).collect();
            let spoken = hint
                .accessible_name
                .as_ref()
                .expect("hint name")
                .resolve(&localizer);
            tessera_ui_test_support::assert_eq!(sentence, spoken, "{locale}");
        }
    }
}
