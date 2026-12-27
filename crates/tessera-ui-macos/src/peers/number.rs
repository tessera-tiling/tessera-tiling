// SPDX-License-Identifier: GPL-3.0-or-later
//! The number control: a slider with a box that reads the same value, or the box alone where
//! the core declares the number `box_only`.

use std::cell::RefCell;
use std::rc::Rc;

use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSButton, NSFont, NSLayoutConstraintOrientation, NSLayoutPriorityDefaultHigh,
    NSLayoutPriorityRequired, NSSlider, NSStackViewDistribution, NSTextAlignment, NSTextField,
};
use objc2_foundation::{NSNumber, NSString};
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, NumberState};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{GiveWay, SizeRule, Span, TranslationTable};
use tessera_ui::toolkit::names::{Measure, Spacing, Text};

use super::controls::{accent_rgb, card_rgb};
use super::factory::AppKitFactory;
use super::helpers::{declared_color, give_way, number_of};
use super::native::{Built, Knob, Native};
use super::peer::AppKitPeer;
use super::target::{ControlTarget, box_text, restore_text};
use crate::peers::helpers::child;
use crate::preferences::widgets::stack;
use crate::preferences::widgets::{self};
use tessera_ui_tables::macos::font_size;

pub(super) fn track_rgb(dark: bool, card: [u8; 3]) -> [u8; 3] {
    tessera_ui::accent::AccentPaint::new(accent_rgb(dark), dark, card).mark()
}

/// Shows the value, the range and the step of a number node on its knob, when it has one, and
/// its box. A value past the end of the range rests the knob at the end and shows in the box as
/// it is. The box tells the accessibility tree the range; the core checks what is typed, so the
/// box refuses nothing.
pub(super) fn apply_number(
    slider: Option<&NSSlider>,
    stepper: Option<&Stepper>,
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
        if stepper.is_some_and(Stepper::took) {
            restore_text(field, &text);
        }
    }
    if let Some(stepper) = stepper {
        stepper.show(number, node.enabled, &box_text(field));
    }
}

/// Minus and plus of a number the core declares a stepper, one on each side of its box.
pub(super) struct Stepper {
    pub(super) less: Retained<NSButton>,
    pub(super) more: Retained<NSButton>,
    /// The number the core last gave, and whether its row is on.
    number: RefCell<Option<(NumberState, bool)>>,
    /// The text this box last handed to the core.
    sent: RefCell<Option<String>>,
}

impl Stepper {
    /// What the box shows while the number stands in use.
    pub(super) fn shown(&self) -> String {
        self.number
            .borrow()
            .as_ref()
            .map_or_else(String::new, |(number, _)| number.shown_text())
    }

    /// Whether `typed` is a text the number in use does not show.
    pub(super) fn edited(&self, typed: &str) -> bool {
        self.shown() != typed
    }

    /// The box handed `typed` to the core.
    pub(super) fn claimed(&self, typed: &str) {
        *self.sent.borrow_mut() = Some(typed.to_owned());
    }

    /// Whether the box handed `typed` to the core already.
    pub(super) fn already(&self, typed: &str) -> bool {
        self.sent.borrow().as_deref() == Some(typed)
    }

    /// The reader typed something of their own: nothing is handed over yet.
    pub(super) fn typing(&self) {
        self.sent.borrow_mut().take();
    }

    /// Whether the box handed its text to the core since the reader last typed.
    pub(super) fn took(&self) -> bool {
        self.sent.borrow().is_some()
    }
    /// Takes the number of the node; each button keeps its step in its tag.
    fn show(&self, number: &NumberState, enabled: bool, typed: &str) {
        let step = number.step as isize;
        self.less.setTag(-step);
        self.more.setTag(step);
        *self.number.borrow_mut() = Some((number.clone(), enabled));
        self.follow(typed);
    }

    /// Each button is on while the core lets the number in the box go its way.
    pub(super) fn follow(&self, typed: &str) {
        if let Some((number, enabled)) = self.number.borrow().as_ref() {
            let (down, up) = number.steps(typed);
            self.less.setEnabled(*enabled && down);
            self.more.setEnabled(*enabled && up);
        }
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
        // `.stepper`: minus, the box and plus.
        let stepper = node.stepper.then(|| {
            let button = |sign: &str| {
                // SAFETY: a button with no target yet, made on the main thread.
                let button = unsafe {
                    NSButton::buttonWithTitle_target_action(
                        &NSString::from_str(sign),
                        None,
                        None,
                        self.mtm,
                    )
                };
                button.setTranslatesAutoresizingMaskIntoConstraints(false);
                // A held button steps again and again, as the buttons of the other systems do.
                button.setContinuous(true);
                button.setPeriodicDelay_interval(0.5, 0.1);
                // A click is a step from the text in the box, not the end of typing.
                button.setRefusesFirstResponder(true);
                button.setContentCompressionResistancePriority_forOrientation(
                    NSLayoutPriorityRequired,
                    NSLayoutConstraintOrientation::Horizontal,
                );
                button
            };
            Rc::new(Stepper {
                less: button("\u{2212}"),
                more: button("+"),
                number: RefCell::new(None),
                sent: RefCell::new(None),
            })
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
            if let Some(stepper) = &stepper {
                outer.addArrangedSubview(&stepper.less);
            }
            outer.addArrangedSubview(&field);
            if let Some(stepper) = &stepper {
                outer.addArrangedSubview(&stepper.more);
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
            stepper.as_ref().map(|stepper| {
                [&stepper.less, &stepper.more].map(|button| {
                    ControlTarget::wire_step(button, &field, node, &self.events, stepper)
                })
            }),
            ControlTarget::wire_box(
                &field,
                node,
                &self.events,
                self.escape.as_ref(),
                stepper.as_ref(),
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
