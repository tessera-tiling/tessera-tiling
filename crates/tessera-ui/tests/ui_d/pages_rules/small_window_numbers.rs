// SPDX-License-Identifier: GPL-3.0-or-later
//! The small-window row of the Rules page and the number row it holds: the core declares when
//! the line breaks and when the number stacks its title, no library decides a width.

use super::*;

/// A table whose number row asks what a native one does: a title no less than 160 px, a knob
/// 200 px wide and a box of 180 px (558 px side by side), beside a 180 px sidebar.
struct Native;

impl TranslationTable for Native {
    fn spacing(&self, name: Spacing) -> u32 {
        Table.spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        Table.control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        Table.text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        match name {
            Measure::MinTextWidth => 160,
            Measure::SliderWidth => 200,
            Measure::SliderNarrowWidth => 96,
            Measure::ValueWidth => 180,
            Measure::SwatchWidth => 50,
            Measure::EntryMinWidth => 140,
            Measure::SidebarWidth => 180,
            _ => Table.metric(name),
        }
    }

    fn rule_row_step(&self) -> u32 {
        self.metric(tessera_ui::toolkit::names::Measure::RuleRowMinHeight)
            + self.metric(tessera_ui::toolkit::names::Measure::Hairline)
    }
    fn one_control(&self, _look: tessera_ui::toolkit::component::Look) -> bool {
        false
    }
    fn row_cards(&self) -> bool {
        false
    }
    fn page_head_in_list(&self) -> bool {
        true
    }
    fn shell_frame(&self, role: tessera_ui::toolkit::layout::ShellFrame) -> u32 {
        match role {
            tessera_ui::toolkit::layout::ShellFrame::PageBlock => 22,
            tessera_ui::toolkit::layout::ShellFrame::TreeGap => {
                self.spacing(tessera_ui::toolkit::names::Spacing::Tight)
            }
            tessera_ui::toolkit::layout::ShellFrame::SelectorMargin
            | tessera_ui::toolkit::layout::ShellFrame::SelectorHeight => 0,
        }
    }
}

const LINE: u32 = 20;

/// The room the page has in a window `window` wide: what the sidebar leaves, less the padding.
fn room(window: u32) -> u32 {
    window - Native.metric(Measure::SidebarWidth) - 2 * PAGE
}

/// The frames of the small-window line in a window `window` wide, where the number is measured
/// as a native one is: stacked or side by side as the core declares for the width it is given.
fn frames_in(window: u32, compact: bool) -> (Vec<Frame>, NodeId) {
    let (tree, _) = page_with_small_windows(true, 640);
    let line = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("small-windows");
    let viewport = Viewport {
        size: Size {
            width: window - Native.metric(Measure::SidebarWidth),
            height: 2000,
        },
        compact,
    };
    let frames = solve(
        &tree,
        &Native,
        viewport,
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        |node, limit| match &node.state {
            NodeState::Number(number) => {
                let own = Native.metric(number.knob_width(compact))
                    + Native.spacing(Spacing::Related)
                    + Native.metric(Measure::ValueWidth);
                if number.stacks(&Native, limit, compact) {
                    Size {
                        width: own.min(limit),
                        height: 2 * LINE,
                    }
                } else {
                    Size {
                        width: number.side_by_side_width(&Native).min(limit),
                        height: LINE,
                    }
                }
            }
            _ => Size {
                width: if node.kind == NodeKind::Switch {
                    120
                } else {
                    40
                }
                .min(limit),
                height: LINE,
            },
        },
    );
    (frames, line)
}

#[test]
fn the_number_stacks_its_title_between_the_compact_width_and_about_eight_hundred() {
    let (tree, _) = page_with_small_windows(true, 640);
    let line = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("small-windows");
    let NodeState::Number(number) = &node_of(&tree, &line.child("threshold")).state else {
        panic!("the limit is a number");
    };
    let compact_width = tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.compact_width();

    let side_by_side = Native.metric(Measure::MinTextWidth)
        + Native.metric(Measure::SliderWidth)
        + Native.metric(Measure::ValueWidth)
        + 2 * Native.spacing(Spacing::Related);
    assert_eq!(number.side_by_side_width(&Native), side_by_side);
    assert!(number.stacks(&Native, room(compact_width + 1), false));
    assert!(number.stacks(&Native, room(700), false));
    assert!(!number.stacks(&Native, room(800), false));
    assert!(
        number.stacks(&Native, room(1000), true),
        "compact always stacks"
    );
}

#[test]
fn the_small_window_row_fits_its_parts_in_a_700_px_window() {
    let (frames, line) = frames_in(700, false);
    let row = frame_of(&frames, &line).rect;

    for part in ["threshold", "unit", "switch"] {
        let rect = frame_of(&frames, &line.child(part)).rect;
        assert!(
            rect.x + rect.width <= row.x + row.width,
            "{part} ends inside the row: {rect:?} in {row:?}"
        );
    }
}

#[test]
fn the_value_box_declares_a_minimum_not_a_width() {
    let (tree, _) = page_with_small_windows(true, 640);
    let line = rules::page_id(&content())
        .child("others")
        .child("card")
        .child("small-windows");
    let NodeState::Number(number) = &node_of(&tree, &line.child("threshold")).state else {
        panic!("the limit is a number");
    };

    assert_eq!(
        number.value_width(),
        tessera_ui::toolkit::layout::SizeRule::AtLeast(Measure::ValueWidth)
    );
}
