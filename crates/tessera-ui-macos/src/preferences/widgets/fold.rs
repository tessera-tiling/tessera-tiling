// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! A fold row of the About page: the title on the left, a short note on the right and the
//! disclosure arrow at the end, over a body that shows or hides below it.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, Message};
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSBezelStyle, NSButton, NSButtonType, NSFont,
    NSLayoutConstraint, NSLayoutConstraintOrientation, NSTextAlignment, NSTextField,
    NSUserInterfaceLayoutDirection, NSView,
};
use objc2_foundation::NSString;

use crate::peers::give_way;
use crate::preferences::widgets::column::Column;
use crate::preferences::widgets::{
    activate, label, secondary_label, set_accessibility_label, view, weighted_font,
};
use tessera_ui::toolkit::layout::{Align, FoldHeader, TranslationTable, fold_summary_line_limit};
use tessera_ui::toolkit::names::{Measure, Spacing};
use tessera_ui_tables::macos::AppKitTable;

fn pad(name: Spacing) -> f64 {
    f64::from(AppKitTable.spacing(name))
}

/// Where a note sits on its line, `Start` and `End` as in the reading direction of the app.
pub(crate) fn alignment(mtm: MainThreadMarker, align: Align) -> NSTextAlignment {
    let reading_right_to_left = NSApplication::sharedApplication(mtm)
        .userInterfaceLayoutDirection()
        == NSUserInterfaceLayoutDirection::RightToLeft;
    match (align, reading_right_to_left) {
        (Align::Start, false) | (Align::End, true) => NSTextAlignment::Left,
        (Align::End, false) | (Align::Start, true) => NSTextAlignment::Right,
        (Align::Center, _) => NSTextAlignment::Center,
        (Align::Stretch, _) => NSTextAlignment::Natural,
    }
}

/// The row of a fold: `body` under a header with a title, a note and the disclosure arrow.
/// The open state is the core's: [`FoldRow::show`] draws what the node says and the
/// arrow only reports a press, through the target the caller wires onto [`FoldRow::arrow`].
pub struct FoldRow {
    /// The header over the body.
    pub view: Retained<NSView>,
    name: Retained<NSTextField>,
    summary: Retained<NSTextField>,
    /// Where the note sits when it is beside the title.
    aligned: NSTextAlignment,
    arrow: Retained<NSButton>,
    /// The constraints that put the note beside the title, and the ones that put it under.
    beside: Vec<Retained<NSLayoutConstraint>>,
    under: Vec<Retained<NSLayoutConstraint>>,
    apply: Box<dyn Fn(bool)>,
}

fn summary_presentation(
    under: bool,
    inline_alignment: NSTextAlignment,
) -> (isize, NSTextAlignment) {
    fold_summary_line_limit(under).map_or((0, NSTextAlignment::Natural), |limit| {
        (isize::from(limit.get()), inline_alignment)
    })
}

#[cfg(test)]
#[test]
fn compact_fold_summary_uses_native_unlimited_lines_and_natural_alignment() {
    let (lines, alignment) = summary_presentation(true, NSTextAlignment::Right);
    assert_eq!(lines, 0);
    assert!(alignment == NSTextAlignment::Natural);
    let (lines, alignment) = summary_presentation(false, NSTextAlignment::Right);
    assert_eq!(lines, 1);
    assert!(alignment == NSTextAlignment::Right);
}

impl FoldRow {
    /// The arrow a press of which toggles the fold.
    pub fn arrow(&self) -> &NSButton {
        &self.arrow
    }

    /// Draws the title, the note and whether the body shows. `under`: the note stands under
    /// the title and wraps (the compact form), not beside it on one line.
    pub fn show(&self, title: &str, note: &str, open: bool, under: bool) {
        self.name.setStringValue(&NSString::from_str(title));
        self.summary.setStringValue(&NSString::from_str(note));
        let (lines, alignment) = summary_presentation(under, self.aligned);
        self.summary.setMaximumNumberOfLines(lines);
        self.summary.setAlignment(alignment);
        // Both sets are never on at once: the old one goes before the new one comes.
        let (off, on) = if under {
            (&self.beside, &self.under)
        } else {
            (&self.under, &self.beside)
        };
        for constraint in off {
            constraint.setActive(false);
        }
        for constraint in on {
            constraint.setActive(true);
        }
        set_accessibility_label(&*self.arrow, title);
        self.arrow.setState(isize::from(open));
        self.arrow.setAccessibilityExpanded(open);
        (self.apply)(open);
    }
}

/// The row of a fold over `body` and the `header` its node declares, closed until
/// [`FoldRow::show`] says otherwise.
pub fn fold_row(mtm: MainThreadMarker, body: &NSView, header_spec: &FoldHeader) -> FoldRow {
    let wrapper = view(mtm);
    wrapper.addSubview(body);
    body.setTranslatesAutoresizingMaskIntoConstraints(false);
    let shown = wrapper
        .heightAnchor()
        .constraintEqualToAnchor(&body.heightAnchor());
    let hidden = wrapper.heightAnchor().constraintEqualToConstant(0.0);
    activate(&[
        body.topAnchor()
            .constraintEqualToAnchor(&wrapper.topAnchor()),
        body.leadingAnchor()
            .constraintEqualToAnchor(&wrapper.leadingAnchor()),
        body.trailingAnchor()
            .constraintEqualToAnchor(&wrapper.trailingAnchor()),
    ]);
    // A folded body is cut off at the edge of its wrapper, which then has no height.
    let apply = {
        let body = body.retain();
        move |open: bool| {
            body.setHidden(!open);
            hidden.setActive(!open);
            shown.setActive(open);
        }
    };
    apply(false);
    // SAFETY: a button with no target and no action is valid; the peer wires them.
    let arrow =
        unsafe { NSButton::buttonWithTitle_target_action(&NSString::new(), None, None, mtm) };
    arrow.setBezelStyle(NSBezelStyle::Disclosure);
    arrow.setButtonType(NSButtonType::PushOnPushOff);
    let arrow = &arrow;
    let name = label(mtm, "", false);
    name.setFont(Some(&weighted_font(
        tessera_ui_tables::macos::font_size(
            tessera_ui::toolkit::design_values::DesignValues::FOLD_NAME_ROLE,
        ),
        header_spec.name_weight.css().into(),
    )));
    let summary = secondary_label(mtm, "");
    // `.fold>summary small`: the note is the hint of the scale, smaller than the caption.
    summary.setFont(Some(&NSFont::systemFontOfSize(
        tessera_ui_tables::macos::font_size(
            tessera_ui::toolkit::design_values::DesignValues::FOLD_SUMMARY_ROLE,
        ),
    )));
    let aligned = alignment(mtm, header_spec.summary_align);
    summary.setAlignment(aligned);
    let header = view(mtm);
    header.addSubview(&name);
    header.addSubview(&summary);
    header.addSubview(arrow);
    for item in [&name, &summary] {
        // A header is one line: what does not fit ends at the tail, and the compression
        // priorities below decide which of the two gives way.
        item.setMaximumNumberOfLines(1);
        item.setTranslatesAutoresizingMaskIntoConstraints(false);
    }
    arrow.setTranslatesAutoresizingMaskIntoConstraints(false);
    for (item, rule) in [(&name, header_spec.title), (&summary, header_spec.summary)] {
        item.setContentCompressionResistancePriority_forOrientation(
            give_way(rule),
            NSLayoutConstraintOrientation::Horizontal,
        );
    }
    let summary_end = summary
        .trailingAnchor()
        .constraintEqualToAnchor_constant(&arrow.leadingAnchor(), -pad(header_spec.arrow_gap));
    activate(&[
        header
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(f64::from(
                AppKitTable.metric(Measure::MinRowHeight),
            )),
        name.leadingAnchor()
            .constraintEqualToAnchor_constant(&header.leadingAnchor(), pad(header_spec.pad_inline)),
        summary_end,
        arrow.trailingAnchor().constraintEqualToAnchor_constant(
            &header.trailingAnchor(),
            -pad(header_spec.pad_inline),
        ),
        arrow
            .centerYAnchor()
            .constraintEqualToAnchor(&header.centerYAnchor()),
    ]);
    // The note beside the title, both centred on the line.
    let beside = vec![
        name.centerYAnchor()
            .constraintEqualToAnchor(&header.centerYAnchor()),
        name.topAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(
                &header.topAnchor(),
                pad(header_spec.pad_block),
            ),
        header
            .bottomAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(
                &name.bottomAnchor(),
                pad(header_spec.pad_block),
            ),
        summary
            .leadingAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(
                &name.trailingAnchor(),
                pad(header_spec.summary_gap),
            ),
        summary
            .centerYAnchor()
            .constraintEqualToAnchor(&header.centerYAnchor()),
    ];
    // The note under the title, as wide as the room the arrow leaves, wrapping onto lines.
    let under = vec![
        name.topAnchor()
            .constraintEqualToAnchor_constant(&header.topAnchor(), pad(header_spec.pad_block)),
        name.trailingAnchor()
            .constraintLessThanOrEqualToAnchor_constant(
                &arrow.leadingAnchor(),
                -pad(header_spec.arrow_gap),
            ),
        summary
            .topAnchor()
            .constraintEqualToAnchor_constant(&name.bottomAnchor(), pad(Spacing::RowDescription)),
        summary
            .leadingAnchor()
            .constraintEqualToAnchor(&name.leadingAnchor()),
        header
            .bottomAnchor()
            .constraintGreaterThanOrEqualToAnchor_constant(
                &summary.bottomAnchor(),
                pad(header_spec.pad_block),
            ),
    ];
    for constraint in &under {
        constraint.setActive(false);
    }
    activate(&beside);
    let mut column = Column::new(mtm);
    column.fill(&header, 0.0);
    column.fill(&wrapper, 0.0);
    FoldRow {
        view: column.finish(),
        name,
        summary,
        aligned,
        arrow: arrow.retain(),
        beside,
        under,
        apply: Box::new(apply),
    }
}
