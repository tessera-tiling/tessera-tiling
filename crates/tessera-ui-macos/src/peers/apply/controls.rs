// SPDX-License-Identifier: GPL-3.0-or-later
//! Applying the state of a node's control: pictures, pop-up items, the recorder, chips and row fills.

use super::*;
use crate::peers::helpers::child;

impl AppKitPeer {
    /// The control of the node: its state, picture, pop-up items, recorder, chip and row fill.
    pub(in crate::peers) fn apply_controls(&self, node: &ResolvedNode) {
        if let Native::View(view) = &self.native {
            if let Some(button) = view.downcast_ref::<NSButton>()
                && node.symbol.is_some()
                && button.downcast_ref::<AddRowButton>().is_none()
            {
                button.setImage(super::super::symbol::image(node, button).as_deref());
            }
            apply_state(view, node);
            if node.kind == NodeKind::Diagram
                && node.diagram.is_some()
                && let Some(image) = view.downcast_ref::<NSImageView>()
            {
                crate::preferences::pictures::show_picture(image, node);
            }
            if node.kind == NodeKind::Diagram
                && let Some(stack) = view.downcast_ref::<NSStackView>()
                && let Some(image) = stack
                    .arrangedSubviews()
                    .iter()
                    .find_map(|child| child.downcast::<NSImageView>().ok())
            {
                if let Some(picture) = super::super::symbol::image(node, &image) {
                    image.setContentTintColor(None);
                    image.setImage(Some(&picture));
                }
            }
            // The picture of a preview follows its frame: the spacing the session sets moves it.
            if node.kind == NodeKind::Preview
                && node.preview.is_some()
                && let Some(image) = view.downcast_ref::<NSImageView>()
            {
                crate::preferences::pictures::show_picture(image, node);
            }
            // The thumbnail of a layout card: the miniature its node carries, drawn as the
            // notice draws it.
            if node.kind == NodeKind::Preview
                && node.preview.is_none()
                && node.miniature.is_some()
                && let Some(holder) = view.downcast_ref::<NSStackView>()
                && let Some(picture) = holder
                    .arrangedSubviews()
                    .iter()
                    .find_map(|view| view.downcast::<NSImageView>().ok())
            {
                view.setAccessibilityElement(false);
                crate::preferences::pictures::show_picture(&picture, node);
            }
            if node.look == Look::ListFilter {
                super::super::search::size_filter(view, node);
            }
        }
        if let Native::Captioned { switch, .. } = &self.native {
            apply_state(switch, node);
            if let Some(name) = &node.accessible_name {
                switch.setAccessibilityLabel(Some(&NSString::from_str(name)));
            }
        }
        self.show_reason(node);
        if let Native::View(view) = &self.native
            && let Some(popup) = view.downcast_ref::<NSPopUpButton>()
            && node.kind == NodeKind::Choice
        {
            let titles: Vec<String> = node
                .options
                .iter()
                .map(|option| option.text.clone())
                .collect();
            // With a selection the closed pop-up draws the picked item; with none it draws the
            // node's own text, whatever the user picked since.
            if node.selected.is_some() {
                uses_item_from_menu(popup, true);
            }
            widgets::fill_popup(popup, &titles, node.selected.unwrap_or(0));
            for (index, option) in node.options.iter().enumerate() {
                if let (Some(name), Ok(index)) = (&option.accessible_name, isize::try_from(index))
                    && let Some(item) = popup.itemAtIndex(index)
                {
                    let name = NSString::from_str(name);
                    item.setAccessibilityLabel(Some(&name));
                    item.setToolTip(Some(&name));
                }
            }
            widgets::fit_popup(popup, child(node));
            if node.selected.is_none() {
                popup.selectItemAtIndex(-1);
                if let Some(text) = &node.text {
                    draw_choice_text(popup, text);
                }
            }
        }
        if let Native::View(view) = &self.native
            && let Some(popup) = view.downcast_ref::<NSPopUpButton>()
            && node.kind == NodeKind::MenuButton
        {
            // A pull-down draws its first item as its title: the node's own text, then the options.
            let titles: Vec<String> = node
                .text
                .iter()
                .cloned()
                .chain(node.options.iter().map(|option| option.text.clone()))
                .collect();
            widgets::fill_popup(popup, &titles, 0);
        }
        if let Native::View(view) = &self.native
            && let Some(recorder) = view.downcast_ref::<Recorder>()
        {
            recorder.show(node);
        }
        if let Native::View(view) = &self.native
            && let Some(chip) = view.downcast_ref::<ChipButton>()
        {
            let fill = (node.state == NodeState::Checked(true))
                .then_some(child(node).selected_fill)
                .flatten();
            let mut values = node.drawn.chip;
            // A monitor of the map is a box and not a pill (`.mon-node`).
            if node.id.key("monitor").is_some() {
                values.radius = node.drawn.control_radius;
            }
            chip.style(&values, fill);
            if let Some(summary) = &node.summary {
                chip.show_summary(node.text.as_deref().unwrap_or_default(), summary);
            }
        }
        // A row the reader picked wears the fill its node declares (the row that records).
        if node.kind == NodeKind::ListRow
            && child(node).selected_fill.is_some()
            && let Native::Titled { outer, .. } = &self.native
        {
            outer.setWantsLayer(true);
            if let Some(layer) = outer.layer() {
                let fill = (node.state == NodeState::Checked(true))
                    .then_some(child(node).selected_fill)
                    .flatten()
                    .map(|tint| super::super::helpers::tinted(tint).CGColor());
                layer.setBackgroundColor(fill.as_deref());
            }
        }
        if let Native::View(view) = &self.native
            && let Some(row) = view.downcast_ref::<AddRowButton>()
        {
            let add_text = node
                .text
                .as_deref()
                .map_or_else(NSString::new, NSString::from_str);
            row.style(&node.drawn.layouts, node, &add_text);
        }
    }
}
