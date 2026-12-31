// SPDX-License-Identifier: GPL-3.0-or-later
//! Declarations used by the Windows preferences painter.

use super::*;
use crate::preferences::WinUiThemePalette;

#[test]
fn a_permission_segment_keeps_its_size_and_shows_the_chosen_one_by_an_outline() {
    let drawn = DrawnValues::for_design(Design::Windows);
    let outline = DesignValues::LEVEL_OUTLINE_PX;
    let chosen = level_edge_in(is_dark(), crate::platform::theme::contrast().as_ref());
    for (checked, edge) in [
        (true, chosen),
        (false, WinUiThemePalette::brush(drawn.levels().0)),
    ] {
        let expected = WinUiThemePalette::level_label("See".to_owned(), checked)
            .border_thickness(Thickness::uniform(outline))
            .border_brush(edge)
            .padding(Thickness::xy(
                f64::from(drawn.chip.padding_inline) - outline,
                f64::from(drawn.chip.padding_block) - outline,
            ))
            .corner_radius(f64::from(drawn.control_radius));
        let segment = level_segment("See".to_owned(), checked);
        assert_eq!(
            segment.clone().border_brush(edge),
            segment,
            "the outline has the wrong colour, chosen={checked}"
        );
        assert_eq!(segment, expected);
    }
}

#[test]
fn verdict_keeps_both_insets_inside_its_fill() {
    let rules = DrawnValues::for_design(Design::Windows).rules;
    let expected = Border::new()
        .background(rgb(verdict_fill(Level::Success, false)))
        .padding(Thickness::xy(
            f64::from(rules.verdict_padding_inline),
            f64::from(rules.verdict_padding_block),
        ));
    assert_eq!(verdict_frame(Level::Success, false), expected);
}

#[test]
fn wrapped_verdict_text_and_edit_share_a_center() {
    for view in [View::from(TextBlock::new()), View::from(Button::new())] {
        let expected: View = Border::new()
            .vertical_alignment(VerticalAlignment::Center)
            .content(view.clone())
            .into();
        assert_eq!(wrapped_cell(view, Align::Center, Span::Content), expected);
    }
}

#[test]
fn vertical_lead_replaces_the_gap_after_the_first_visible_child() {
    let align = HorizontalAlignment::Stretch;
    let plain = Border::new().horizontal_alignment(align);
    let table = WinUiTranslation::default();
    let gap = f64::from(table.spacing(Spacing::Related));
    let section = f64::from(table.spacing(Spacing::Section));
    assert_eq!(vertical_cell(align, 0, Some(Spacing::Section), gap), plain);
    assert_eq!(vertical_cell(align, 1, None, gap), plain);
    for parent in [0.0, gap] {
        assert_eq!(
            vertical_cell(align, 1, Some(Spacing::Section), parent),
            plain
                .clone()
                .margin(Thickness::new(0.0, section - parent, 0.0, 0.0))
        );
    }
}

#[test]
fn missing_swatch_uses_the_window_accent_and_preserves_black() {
    let blue = || tessera_ui::preview::PreviewColor(0, 120, 215);
    assert_eq!(
        swatch_rgb(&NodeState::Text(String::new()), blue),
        [0, 120, 215]
    );
    assert_eq!(
        swatch_rgb(&NodeState::Text("#000000".to_owned()), blue),
        [0; 3]
    );
    assert_eq!(
        swatch_rgb(&NodeState::Text("#336699".to_owned()), blue),
        [51, 102, 153]
    );
}
