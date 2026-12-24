// SPDX-License-Identifier: GPL-3.0-or-later
//! What the recorder shows: the chord in progress, the recorded shortcut and the keycaps of what is shown.

use super::*;
use crate::peers::helpers::child;

impl Recorder {
    /// Draws what the node declares: the key caps, the off text, the prompt while it records
    /// and the spoken label.
    pub(in crate::peers) fn show(&self, node: &ResolvedNode) {
        let ivars = self.ivars();
        // The caps follow the names a Mac session gives the modifier keys (glyphs), as the key
        // caps of the page do; the core's own (`node.keycaps`) are the generic catalog names.
        *ivars.keycaps.borrow_mut() = match &node.state {
            NodeState::Text(accelerator) => keycap_titles_on(
                tessera_ui::session_terms(Some(tessera_ui::Platform::MacOs)).modifier_names,
                accelerator,
                &ivars.localizer,
            ),
            _ => node.keycaps.clone(),
        };
        *ivars.off_text.borrow_mut() = node.off_text.clone();
        *ivars.action.borrow_mut() = node.text.clone().filter(|_| node.shortcut_action);
        // The core's sentence ends with its generic combination; VoiceOver reads the caps drawn.
        *ivars.spoken.borrow_mut() = node.spoken_label.as_ref().map(|spoken| {
            let generic = node.keycaps.concat();
            match spoken.strip_suffix(generic.as_str()) {
                Some(lead) if !generic.is_empty() => {
                    format!("{lead}{}", ivars.keycaps.borrow().concat())
                }
                _ => spoken.clone(),
            }
        });
        *ivars.prompt.borrow_mut() = node.shortcut_prompt.clone().unwrap_or_default();
        *ivars.chip.borrow_mut() = node.drawn.keycap;
        ivars.tag.set(node.drawn.areas.tag);
        // The row draws what its node declares: the core records, the row shows the prompt.
        // Its own capture machine never starts here — only `begin_capture` starts one.
        ivars.recording.set(node.recording);
        ivars.capture.borrow_mut().reset();
        ivars.field.set([
            f64::from(node.drawn.field.padding.block),
            f64::from(node.drawn.field.padding.inline),
            f64::from(node.drawn.field.border_width),
            f64::from(node.drawn.control_radius),
        ]);
        ivars.prompt_weight.set(child(node).weight.css().into());
        ivars
            .prompt_size
            .set(child(node).text.map_or(ivars.caption, font_size));
        ivars
            .end
            .set(node.layout.text_align_in(node.compact) == Align::End);
        self.shown();
    }

    /// One key press of a recording: a combination goes to the state; Tab tells the core the
    /// recorder left; Escape alone goes to the page, which answers what it drops; anything
    /// else keeps it going.
    pub(super) fn recorded(&self, event: &NSEvent) {
        let transition = self
            .ivars()
            .capture
            .borrow_mut()
            .handle_native(&AppKitKeyTranslator, event);
        match transition {
            CaptureTransition::Committed(accelerator) => {
                // A combination the state keeps as it is sends no new node: the caps come back here.
                self.shown();
                self.report(Edit::Text(accelerator));
            }
            CaptureTransition::Cleared => {
                self.shown();
                self.report(Edit::Text(String::new()));
            }
            CaptureTransition::Left => {
                self.shown();
                self.report(Edit::Toggle(false));
            }
            CaptureTransition::Cancelled => {
                self.shown();
                if let Some(escape) = &self.ivars().escape
                    && escape() == Escape::Pass
                    && let Some(window) = self.window()
                {
                    window.performClose(None);
                }
            }
            CaptureTransition::PreviewModifiers(_)
            | CaptureTransition::RejectedNeedsModifier
            | CaptureTransition::Ignored => {}
        }
    }

    /// What the node declares: one chip per key cap, the prompt while it records, or the off
    /// text of a command whose shortcut is off; the spoken label names the caps for VoiceOver.
    pub(in crate::peers) fn shown(&self) {
        let ivars = self.ivars();
        let caps = &ivars.caps;
        let active = ivars.capture.borrow().is_active();
        // A recording has the room of its box around the prompt; the caps need none.
        let [block, inline, ..] = if active { ivars.field.get() } else { [0.0; 4] };
        for (pin, constant) in ivars
            .pins
            .borrow()
            .iter()
            .zip([block, -block, inline, -inline])
        {
            pin.setConstant(constant);
        }
        // The caps at the end let go of the leading edge: they keep their width and trail.
        if let Some(lead) = ivars.pins.borrow().get(2) {
            let free = ivars.end.get() && !active;
            lead.setPriority(if free {
                1.0
            } else {
                NSLayoutPriorityRequired - 1.0
            });
        }
        objc2_app_kit::NSView::setNeedsDisplay(self, true);
        while let Some(view) = caps.arrangedSubviews().firstObject() {
            caps.removeArrangedSubview(&view);
            view.removeFromSuperview();
        }
        let prompt = |text: &str, accent: bool| {
            let label = NSTextField::labelWithString(
                &NSString::from_str(text),
                MainThreadMarker::from(&**caps),
            );
            let font = if accent {
                widgets::weighted_font(ivars.prompt_size.get(), ivars.prompt_weight.get())
            } else {
                NSFont::systemFontOfSize(ivars.caption)
            };
            label.setFont(Some(&font));
            if accent {
                label.setTextColor(Some(&super::super::accent_color()));
            }
            caps.addArrangedSubview(&label);
        };
        if active || ivars.recording.get() {
            prompt(&ivars.prompt.borrow(), true);
            return;
        }
        let titles = ivars.keycaps.borrow();
        let action = ivars.action.borrow();
        if titles.is_empty() || action.is_some() {
            let system = |color| {
                tinted(Tint {
                    color,
                    percent: 100,
                })
            };
            let (stack, label) = pill(
                MainThreadMarker::from(&**caps),
                &PillLook {
                    values: &ivars.tag.get(),
                    fill: None,
                    outline: system(Color::Separator),
                    ink: system(Color::SecondaryText),
                    role: Text::Body,
                },
            );
            label.setStringValue(&NSString::from_str(
                action
                    .as_deref()
                    .or(ivars.off_text.borrow().as_deref())
                    .unwrap_or_default(),
            ));
            caps.addArrangedSubview(&stack);
        }
        let chip = ivars.chip.borrow();
        let shown = if action.is_some() { 0 } else { titles.len() };
        for (index, title) in titles.iter().take(shown).enumerate() {
            if index > 0 {
                prompt(tessera_ui::preferences::KEY_JOIN, false);
            }
            caps.addArrangedSubview(&cap(MainThreadMarker::from(&**caps), &chip, title).0);
        }
        // VoiceOver reads a group's label and not its value, so the spoken label (the command
        // and its combination) goes in the label of the caps.
        if let Some(spoken) = ivars.spoken.borrow().as_deref() {
            widgets::set_accessibility_label(&**caps, spoken);
        }
        // The control is a button, which VoiceOver reads by label and value: the combination
        // is its value.
        let value = NSString::from_str(&titles.concat());
        // SAFETY: the accessibility value of a button is an `NSString` here, which AppKit accepts.
        unsafe { self.setAccessibilityValue(Some(AsRef::<AnyObject>::as_ref(&value))) };
    }
}
