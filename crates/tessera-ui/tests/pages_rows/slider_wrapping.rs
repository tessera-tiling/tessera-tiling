// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

/// What a native number asks beside the title of its row: a knob of 200 px, a gap and a box of
/// 180 px, in a window 700 px wide with a 180 px sidebar and a title no less than 160 px.
const NUMBER: u32 = 200 + RELATED + 180;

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
            Measure::ValueWidth => 180,
            Measure::SwatchWidth => 50,
            Measure::EntryMinWidth => 140,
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

#[test]
fn a_slider_row_wraps_so_its_number_keeps_its_width_in_a_700_px_window() {
    let mut sliders = 0;
    for (page, nodes) in titled_pages() {
        let tree = tree_of(nodes);
        let frames = solve(
            &tree,
            &Native,
            Viewport {
                size: Size {
                    width: 700 - 180,
                    height: 4000,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            |node, limit| Size {
                width: match node.kind {
                    NodeKind::Number => NUMBER,
                    // The unit of a number is a few letters ("pt").
                    NodeKind::Info => 24,
                    _ => 160,
                }
                .min(limit),
                height: LINE_HEIGHT,
            },
        );
        for control in page
            .controls
            .iter()
            .filter(|control| control.kind == ControlKind::Slider)
            .filter(|control| tree.get(&rows_page::row_id(&content(), control)).is_some())
        {
            let row = rows_page::row_id(&content(), control);
            let number = rect_of(&frames, &rows_page::control_id(&content(), control));
            let line = rect_of(&frames, &row);
            assert!(number.width >= NUMBER, "{} is not squeezed", control.id);
            assert!(
                number.x + number.width <= line.x + line.width,
                "{} ends inside its row: {number:?} in {line:?}",
                control.id
            );
            sliders += 1;
        }
    }
    assert!(sliders > 0, "a page has a slider row");
}

/// In the narrow window a row stacks only for a control that asks for the whole line (a pop-up, a
/// slider); any other control stays at the end of its row, beside the text that wraps.
#[test]
fn only_a_row_with_a_pop_up_or_a_slider_stacks_in_the_narrow_window() {
    let mut kept = 0;
    for (page, nodes) in titled_pages() {
        let tree = tree_of(nodes);
        for control in &page.controls {
            let Some(row) = tree.get(&rows_page::row_id(&content(), control)) else {
                continue;
            };
            let keeps = matches!(
                control.kind,
                ControlKind::Toggle
                    | ControlKind::Action
                    | ControlKind::Color
                    | ControlKind::TextEntry
            );
            if row.layout.axis == Axis::Horizontal {
                assert_eq!(row.layout.compact == Compact::Keep, keeps, "{}", control.id);
                kept += usize::from(keeps);
            }
        }
    }
    assert!(kept > 0, "a page has a row that keeps its line");
}

/// The rows that stack their parts under their title space them by [`Spacing::Stacked`]: the
/// channel row of the notices.
#[test]
fn a_stacked_row_spaces_its_parts_by_the_stacked_name() {
    use tessera_ui::preferences::edit::ControlId;
    fn find(nodes: &[TreeNode], control: ControlId) -> Option<&TreeNode> {
        nodes.iter().find_map(|node| {
            (node.id.key("row") == Some(control.id()))
                .then_some(node)
                .or_else(|| find(&node.children, control))
        })
    }
    let control = ControlId::NotificationStyle;
    let page = PreferencesDraft::for_locale("en")
        .pages(&Localizer::with_locale("en"))
        .into_iter()
        .find(|page| page.section == SectionId::Application)
        .expect("the page is offered");
    let nodes = rows::<Radios>(&content(), &page).expect("every control has a title");
    let row = find(&nodes, control).unwrap_or_else(|| panic!("{control:?} has a row"));
    assert_eq!(row.layout.gap, Some(Spacing::Stacked), "{control:?}");
}
