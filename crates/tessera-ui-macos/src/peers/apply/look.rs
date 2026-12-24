// SPDX-License-Identifier: GPL-3.0-or-later
//! Applying the drawn look of a node: the toast pill, the banner band, text ink and fonts, the card frame and the key equivalent.

use super::*;
use crate::peers::helpers::{child, states_a_fact};

impl AppKitPeer {
    /// The look of the node: the toast pill, the banner band, the ink and font of its text, the card frame, the key equivalent and the boards that measure it again.
    pub(in crate::peers) fn apply_look(&self, node: &ResolvedNode) {
        // The notice is a pill: the radius, the padding and the gap of its drawn values.
        if node.kind == NodeKind::Toast
            && let Native::Titled { outer, .. } = &self.native
        {
            let values = node.drawn.toast;
            outer.setWantsLayer(true);
            if let Some(pill) = outer.downcast_ref::<super::super::pill::PillStack>() {
                pill.set_radius(f64::from(values.pill_radius));
            }
            outer.setSpacing(f64::from(values.gap));
            outer.setEdgeInsets(NSEdgeInsets {
                top: f64::from(values.padding_block),
                left: f64::from(values.padding_start),
                bottom: f64::from(values.padding_block),
                right: f64::from(values.padding_end),
            });
            crate::preferences::toast::draw_pill(outer, &node.drawn, node.level);
        }
        // The band of a banner is framed only for requests.
        if node.kind == NodeKind::Banner
            && let Native::Titled { outer, .. } = &self.native
            && let Some(band) = outer.downcast_ref::<super::super::band::BandStack>()
        {
            band.draw(node.look == Look::StatusBanner, &node.drawn);
        }
        // The glyph that leads a notice or a status card follows the level the node has now.
        if (node.kind == NodeKind::Banner
            || (node.kind == NodeKind::Card && node.look == Look::StatusBanner))
            && let Some(symbol) = node.symbol
            && let Some(Slot::Stack(stack) | Slot::Titled(stack)) = self.slot()
            && let Some(glyph) = stack
                .subviews()
                .iter()
                .find_map(|view| view.downcast::<NSImageView>().ok())
        {
            crate::peers::containers::paint_glyph(&glyph, node, symbol);
        }
        // The action of a toast is drawn as the toast's own.
        if node.kind == NodeKind::Button
            && let Some(button) = self
                .native
                .view()
                .and_then(|v| v.downcast_ref::<NSButton>())
            && self.parent.as_ref().is_some_and(|parent| {
                self.scene
                    .borrow()
                    .made
                    .iter()
                    .any(|made| &made.id == parent && made.kind == NodeKind::Toast)
            })
        {
            crate::preferences::toast::draw_action(button, &node.drawn);
        }
        // The ink the core declares for the node's text (a line under a banner's title): the
        // system colour of its role.
        // The text of a title, a plain label or the caption of a number takes the ink of its look.
        let styled = match &self.native {
            Native::Titled { label, .. } => Some(label.clone()),
            Native::Number {
                caption: Some(caption),
                ..
            } => Some(caption.clone()),
            Native::View(view) => view
                .downcast_ref::<objc2_app_kit::NSTextField>()
                .map(|field| field.retain()),
            _ => None,
        };
        if let Some(color) = node.look.ink()
            && let Some(label) = &styled
        {
            label.setTextColor(Some(&super::super::helpers::system_color(color)));
        }
        // The title of a group of the rule form is set in the size and weight the core draws
        // it in (`.editor h4`): a share of the body text, semibold.
        if node.look == Look::FormHeading
            && let Some(label) = &styled
        {
            let rules = &node.drawn.rules;
            let size = tessera_ui_tables::macos::font_size(Text::Body)
                * f64::from(rules.form_heading_percent)
                / 100.0;
            label.setFont(Some(&crate::preferences::widgets::weighted_font(
                size,
                u32::from(rules.form_heading_weight.css()),
            )));
        }
        if node.look == Look::BannerTitle
            && let Some(label) = &styled
        {
            let color = super::super::helpers::system_color(Color::Text);
            label.setTextColor(Some(&color));
        }
        if (node.kind == NodeKind::Toast
            || node.look.ink().is_some()
            || child(node).ink.is_some()
            || states_a_fact(node)
            || node.look == Look::FormHeading
            || node.look == Look::BannerTitle)
            && let Some(label) = &styled
            && !label.isEditable()
            && let Some(text) = &node.text
        {
            super::super::text::show_text(label, &NSString::from_str(text));
        }
        if let Some(code) = &node.code
            && let Some(label) = &styled
            && !label.isEditable()
        {
            super::super::text::show_code(label, code);
        }
        // A label whose look names a least height is that tall, as the resolver lays it out.
        if let Native::View(view) = &self.native
            && view.downcast_ref::<NSTextField>().is_some()
            && let Some(least) = node.drawn.look_box(node.look).and_then(|b| b.min_height)
        {
            view.heightAnchor()
                .constraintGreaterThanOrEqualToConstant(f64::from(least))
                .setActive(true);
        }
        // A node whose look has a box of its own keeps the frame of that look, not a card's;
        // the detail of a layout has a box for its room and is a card for its frame.
        if let Native::View(view) = &self.native
            && (node.drawn.look_box(node.look).is_none() || node.look == Look::Detail)
            && let Some(card) = view.downcast_ref::<NSBox>()
        {
            let values = &node.drawn.card;
            card.setCornerRadius(f64::from(values.radius));
            if matches!(node.look, Look::RowList | Look::Boxed)
                && let Some(layer) = card.layer()
            {
                layer.setCornerRadius(f64::from(values.radius));
            }
            let border_width =
                if node.look == Look::AreaCard && node.state == NodeState::Checked(true) {
                    node.drawn.areas.selected_border_width
                } else {
                    values.border_width
                };
            card.setBorderWidth(f64::from(border_width));
            // The card the page shows is outlined; only a chosen area card wears the accent (an
            // open fold is `Checked` too, and keeps the separator).
            let border = if node.look == Look::AreaCard && node.state == NodeState::Checked(true) {
                super::super::accent_color()
            } else {
                NSColor::separatorColor()
            };
            card.setBorderColor(&border);
        }
        // The shortcut hint of a menu entry is its key equivalent: the character and the
        // modifiers the core decides, or none when the key has no character.
        if let Native::Item(item) = &self.native {
            match node
                .accelerator
                .as_ref()
                .and_then(tessera_ui::tray::key_equivalent)
            {
                Some(key) => crate::tray::set_key_equivalent(item, &key),
                None => item.setKeyEquivalent(&NSString::new()),
            }
        }
        // A board places its cards by frame, measured when it lays out: a patched part (a pill
        // with a new effect, a row that now holds another rule) is measured again only when the
        // boards that hold it lay out again.
        // SAFETY: a plain getter of a view of the window, on the main thread.
        let mut above = self
            .native
            .outer()
            .and_then(|view| unsafe { view.superview() });
        while let Some(view) = above {
            if let Some(board) = view.downcast_ref::<super::super::board::WrapBoard>() {
                board.setNeedsLayout(true);
                board.invalidateIntrinsicContentSize();
            }
            // SAFETY: as above.
            above = unsafe { view.superview() };
        }
    }
}
