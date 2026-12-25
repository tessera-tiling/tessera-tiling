// SPDX-License-Identifier: GPL-3.0-or-later
//! The number control: a slider with a box that reads the same value, or the box alone where
//! the core declares the number `box_only`.

use objc2_app_kit::{
    NSAccessibility, NSAppearanceCustomization, NSFont, NSLayoutConstraintOrientation,
    NSLayoutPriorityDefaultHigh, NSLayoutPriorityRequired, NSSlider, NSStackViewDistribution,
    NSStepper, NSTextAlignment, NSTextField,
};
use objc2_foundation::{NSNumber, NSString};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{GiveWay, SizeRule, Span, TranslationTable};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};

use super::controls::{accent_paint, card_rgb};
use super::factory::AppKitFactory;
use super::helpers::{declared_color, give_way, number_of};
use super::native::{Built, Knob, Native};
use super::peer::AppKitPeer;
use super::target::ControlTarget;
use crate::peers::helpers::child;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
use tessera_ui_tables::macos::font_size;

pub(super) fn track_rgb(dark: bool, card: [u8; 3]) -> [u8; 3] {
    accent_paint(dark, card).mark()
}

/// Shows the value, the range and the step of a number node on its knob, when it has one, and
/// its box. A value past the end of the range rests the knob at the end and shows in the box as
/// it is. The box tells the accessibility tree the range; the core checks what is typed, so the
/// box refuses nothing.
pub(super) fn apply_number(
    slider: Option<&NSSlider>,
    stepper: Option<&NSStepper>,
    field: &NSTextField,
    node: &ResolvedNode,
) {
    field.setEnabled(node.enabled);
    if let Some(slider) = slider {
        slider.setEnabled(node.enabled);
        // A user accent fills the track; the system accent is the slider's own fill.
        let tint = tessera_ui::accent::user_accent()
            .map(|_| declared_color(|dark| track_rgb(dark, card_rgb(dark))));
        slider.setTrackFillColor(tint.as_deref());
    }
    if let Some(stepper) = stepper {
        stepper.setEnabled(node.enabled);
    }
    let NodeState::Number(number) = &node.state else {
        return;
    };
    if let Some(slider) = slider {
        slider.setMinValue(f64::from(number.low));
        slider.setMaxValue(f64::from(number.high));
        slider.setAltIncrementValue(f64::from(number.step));
        // The numbers of a knob line stand under it, each at a tick.
        if node.look == Look::KnobLine {
            let steps = (number.high - number.low) / number.step.max(1);
            slider.setNumberOfTickMarks(steps as isize + 1);
            // AppKit moves a knob that may only rest at a tick to one, and a saved size between
            // two would show there: such a knob is free until the reader moves it.
            let at_a_step = number.step_toward(number.value) == number.knob_value();
            slider.setAllowsTickMarkValuesOnly(at_a_step);
        }
        let said = node.value_text.as_deref().map(NSString::from_str);
        slider.setAccessibilityValueDescription(said.as_deref());
        slider.setDoubleValue(f64::from(number.value.max(number.low).min(number.high)));
    }
    if let Some(stepper) = stepper {
        // One step past each limit: AppKit sends no action for a step it stops, and the box can
        // hold a typed number to step from. The core ends the step at the limits.
        stepper.setMinValue(f64::from(number.low) - f64::from(number.step));
        stepper.setMaxValue(f64::from(number.high) + f64::from(number.step));
        stepper.setIncrement(f64::from(number.step));
        stepper.setTag(number.knob_value() as isize);
        stepper.setIntegerValue(stepper.tag());
    }
    // SAFETY: an NSNumber is the type the AXMinValue and AXMaxValue attributes hold.
    unsafe {
        field.setAccessibilityMinValue(Some(&NSNumber::new_u32(number.low)));
        field.setAccessibilityMaxValue(Some(&NSNumber::new_u32(number.high)));
    }
    // A text the page did not take stays in the box; the knob rests at the value.
    if let Some(text) = &node.shown_text {
        // The value of a knob line is read, with its unit, in place of a box that is typed in.
        let text = match (&node.unit, node.look) {
            (Some(unit), Look::KnobLine) => format!("{text} {unit}"),
            _ => text.clone(),
        };
        field.setStringValue(&NSString::from_str(&text));
    }
}

impl AppKitFactory {
    pub(super) fn realize_number(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let state = number_of(node);
        let knob_line = node.look == Look::KnobLine;
        // A number the core declares box only, or a stepper, has no knob.
        let knob = (!node.box_only && !node.stepper).then(|| {
            let slider = NSSlider::new(self.mtm);
            slider.setTranslatesAutoresizingMaskIntoConstraints(false);
            // The knob reports on release, not at every step of the drag.
            slider.setContinuous(false);
            // The width of the knob in a row of its own line, set when the node is applied; in
            // a stacked row it takes the width of the row, so the box beside it keeps its own.
            // It holds that width below any label, so the knob gives way before every text.
            let width = slider.widthAnchor().constraintEqualToConstant(0.0);
            width.setPriority(NSLayoutPriorityDefaultHigh - 10.0);
            width.setActive(true);
            slider.setContentHuggingPriority_forOrientation(
                1.0,
                NSLayoutConstraintOrientation::Horizontal,
            );
            Knob { slider, width }
        });
        // `.stepper`: the value, with the arrows that step it.
        let stepper = node.stepper.then(|| {
            let stepper = NSStepper::new(self.mtm);
            stepper.setTranslatesAutoresizingMaskIntoConstraints(false);
            stepper.setContinuous(false);
            stepper.setContentCompressionResistancePriority_forOrientation(
                NSLayoutPriorityRequired,
                NSLayoutConstraintOrientation::Horizontal,
            );
            stepper
        });
        let field = NSTextField::textFieldWithString(&NSString::new(), self.mtm);
        field.setTranslatesAutoresizingMaskIntoConstraints(false);
        // The box is a least width, and rests at it: a longer number widens it, a row with
        // room does not.
        let least = f64::from(self.table.metric(match state.value_width() {
            SizeRule::AtLeast(least) | SizeRule::Metric(least) => least,
            _ => Measure::ValueWidth,
        }));
        field
            .widthAnchor()
            .constraintGreaterThanOrEqualToConstant(least)
            .setActive(true);
        // The box a column asks to fill has no rest width: it takes the width of its column. A
        // stepper that fills spreads its label from its arrows instead: the box keeps its width.
        if child(node).size != SizeRule::Fill || node.stepper {
            let rest = field
                .widthAnchor()
                .constraintLessThanOrEqualToConstant(least);
            // Under the required priority, above every stretch a row asks of the box.
            rest.setPriority(NSLayoutPriorityRequired - 1.0);
            rest.setActive(true);
        }
        // A number reads from its last digit, as every number box does.
        field.setAlignment(NSTextAlignment::Right);
        // On a knob line the box is only the reading of the value, a line of text.
        if knob_line {
            field.setEditable(false);
            field.setSelectable(false);
            field.setBordered(false);
            field.setDrawsBackground(false);
        }
        // A number no row of the page titles draws its own title beside it, in the size the
        // core gives its text (`side_field` asks for a caption).
        let caption = (!node.row_captions).then(|| {
            let caption = widgets::label(self.mtm, "", false);
            if let Some(role) = child(node).text.filter(|role| *role != Text::Body) {
                caption.setFont(Some(&NSFont::systemFontOfSize(font_size(role))));
            }
            caption
        });
        // A title keeps its words on one line: the knob, which asks less, gives way to it. Beside
        // a stepper, which never does, it wraps.
        let hold = give_way(GiveWay::Late);
        if let Some(caption) = &caption {
            caption.setContentCompressionResistancePriority_forOrientation(
                hold,
                NSLayoutConstraintOrientation::Horizontal,
            );
        }
        let gap = self.gap_of(node);
        // A knob line or a full-span number puts its knob below its title and value.
        let outer = if knob_line
            || (caption.is_some() && knob.is_some() && child(node).span == Span::Full)
        {
            let line = stack::stack(self.mtm, stack::Axis::Horizontal, gap);
            line.setDistribution(NSStackViewDistribution::Fill);
            if let Some(caption) = &caption {
                caption.setContentHuggingPriority_forOrientation(
                    1.0,
                    NSLayoutConstraintOrientation::Horizontal,
                );
                line.addArrangedSubview(caption);
            }
            line.addArrangedSubview(&field);
            // A knob line is its title line over the knob, a help gap apart, as the core lays it out.
            let outer_gap = if knob_line {
                let role = child(node).text.unwrap_or(Text::Body);
                line.heightAnchor()
                    .constraintGreaterThanOrEqualToConstant(self.table.text(role))
                    .setActive(true);
                f64::from(self.table.spacing(Spacing::Help))
            } else {
                gap
            };
            let outer = stack::stack(self.mtm, stack::Axis::Vertical, outer_gap);
            stack::add_wide(&outer, &line);
            if let Some(knob) = &knob {
                knob.width.setActive(false);
                stack::add_wide(&outer, &knob.slider);
            }
            outer
        } else {
            let outer = stack::stack(self.mtm, stack::Axis::Horizontal, gap);
            outer.setDistribution(NSStackViewDistribution::Fill);
            if let Some(caption) = &caption {
                // `.prev-bar`: a row that fills gives its room to the label, at the start.
                if node.stepper && child(node).size == SizeRule::Fill {
                    caption.setContentHuggingPriority_forOrientation(
                        1.0,
                        NSLayoutConstraintOrientation::Horizontal,
                    );
                }
                outer.addArrangedSubview(caption);
            }
            if let Some(knob) = &knob {
                outer.addArrangedSubview(&knob.slider);
            }
            outer.addArrangedSubview(&field);
            if let Some(stepper) = &stepper {
                outer.addArrangedSubview(stepper);
            }
            outer
        };
        // A number of a drawn look (a knob of the main pane) is never shorter than the look's
        // least height; its controls stand centred in that height.
        if let Some(least) = super::board::hint_of(node).and_then(|hint| hint.min_height) {
            outer
                .heightAnchor()
                .constraintGreaterThanOrEqualToConstant(f64::from(least))
                .setActive(true);
        }
        let targets = (
            knob.as_ref().map(|knob| {
                ControlTarget::wire(&knob.slider, node, NodeKind::Number, &self.events, None)
            }),
            stepper
                .as_ref()
                .map(|stepper| ControlTarget::wire_step(stepper, &field, node, &self.events)),
            ControlTarget::wire(
                &field,
                node,
                NodeKind::Number,
                &self.events,
                self.escape.as_ref(),
            ),
        );
        let built = Built {
            native: Native::Number {
                outer,
                knob,
                field,
                stepper,
                caption,
                hold,
            },
            slot: None,
            owner: Some(Box::new(targets)),
        };
        self.peer(node, NodeKind::Number, built)
    }
}
