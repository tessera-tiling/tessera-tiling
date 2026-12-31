// SPDX-License-Identifier: GPL-3.0-or-later
//! What the recorder shows: the chord in progress, the recorded shortcut and the keycaps of what is shown.

use super::*;
use objc2_app_kit::NSLayoutConstraintOrientation;

use crate::peers::face::paint_face;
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
        *ivars.face.borrow_mut() = node.shortcut_action.then(|| Rc::clone(&node.drawn));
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

    /// The title of the push button an idle recorder with an action is, and the room of its face
    /// above and below, left and right; `None` while it records and for a row of caps.
    fn push_title(&self) -> Option<(Retained<NSTextField>, f64, f64)> {
        let ivars = self.ivars();
        if ivars.capture.borrow().is_active() || ivars.recording.get() {
            return None;
        }
        let action = ivars.action.borrow();
        let face = ivars.face.borrow();
        let (action, drawn) = (action.as_deref()?, face.as_deref()?);
        let title =
            NSTextField::labelWithString(&NSString::from_str(action), MainThreadMarker::from(self));
        title.setFont(Some(&NSFont::systemFontOfSize(font_size(Text::Body))));
        title.setTextColor(Some(&NSColor::labelColor()));
        for orientation in [
            NSLayoutConstraintOrientation::Vertical,
            NSLayoutConstraintOrientation::Horizontal,
        ] {
            title.setContentHuggingPriority_forOrientation(NSLayoutPriorityRequired, orientation);
            title.setContentCompressionResistancePriority_forOrientation(
                NSLayoutPriorityRequired,
                orientation,
            );
        }
        let line = title.intrinsicContentSize().height;
        let block = ((f64::from(drawn.button_min_height) - line) / 2.0).max(0.0);
        Some((title, block, f64::from(drawn.button_padding_inline)))
    }

    /// Draws the face of a push button while the recorder is one, and none otherwise.
    pub(super) fn paint(&self) {
        let ivars = self.ivars();
        let recording = ivars.capture.borrow().is_active() || ivars.recording.get();
        if let Some(drawn) = ivars.face.borrow().as_deref().filter(|_| !recording) {
            self.setWantsLayer(true);
            paint_face(self, drawn);
        } else if let Some(layer) = self.layer() {
            layer.setBackgroundColor(None);
            layer.setBorderWidth(0.0);
            layer.setShadowOpacity(0.0);
        }
    }

    /// What the node declares: one chip per key cap, the prompt while it records, or the off
    /// text of a command whose shortcut is off; the spoken label names the caps for VoiceOver.
    pub(in crate::peers) fn shown(&self) {
        let ivars = self.ivars();
        let caps = &ivars.caps;
        let active = ivars.capture.borrow().is_active();
        let push = self.push_title();
        // A recording has the room of its box around the prompt, and a push button the room of its
        // face around its title; the caps need none.
        let (block, inline) = if active {
            let [block, inline, ..] = ivars.field.get();
            (block, inline)
        } else {
            push.as_ref()
                .map_or((0.0, 0.0), |(_, block, inline)| (*block, *inline))
        };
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
            let free = ivars.end.get() && !active && push.is_none();
            lead.setPriority(if free {
                1.0
            } else {
                NSLayoutPriorityRequired - 1.0
            });
        }
        self.paint();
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
        if let Some((title, ..)) = &push {
            caps.addArrangedSubview(title);
        } else if titles.is_empty() {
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
                ivars.off_text.borrow().as_deref().unwrap_or_default(),
            ));
            caps.addArrangedSubview(&stack);
        }
        let chip = ivars.chip.borrow();
        let shown = if push.is_some() { 0 } else { titles.len() };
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
        // is its value. Without one it is the text that the recorder shows.
        let value = match ivars.off_text.borrow().as_deref() {
            Some(off) if ivars.action.borrow().is_none() => NSString::from_str(off),
            _ => NSString::from_str(&titles.concat()),
        };
        // SAFETY: the accessibility value of a button is an `NSString` here, which AppKit accepts.
        unsafe { self.setAccessibilityValue(Some(AsRef::<AnyObject>::as_ref(&value))) };
    }
}
