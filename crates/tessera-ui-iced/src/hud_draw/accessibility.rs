// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessible card content and button activation.

use tessera_core::geometry::Rect;
use tessera_ui::hud::HUD_BUTTON;

use super::{HudView, button_width};

impl HudView {
    /// The card for a screen reader. `card` is its rectangle in its window, once that is known.
    pub(crate) fn accessibility(&self, card: Option<Rect>) -> accesskit::TreeUpdate {
        use crate::a11y::ROOT;
        use accesskit::{Action, Node, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
        let mut root = Node::new(Role::Window);
        root.set_label(self.said.clone());
        if self.speak {
            root.set_live(accesskit::Live::Polite);
        }
        let mut nodes = Vec::new();
        for (index, label) in self.labels.iter().enumerate() {
            let mut button = Node::new(Role::Button);
            button.set_label(label.clone());
            button.add_action(Action::Click);
            if let Some(card) = card {
                button.set_bounds(self.button_bounds(card, index));
            }
            nodes.push((NodeId(index as u64 + 1), button));
        }
        root.set_children(nodes.iter().map(|(id, _)| *id).collect::<Vec<_>>());
        nodes.insert(0, (ROOT, root));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(ROOT)),
            tree_id: TreeId::ROOT,
            focus: ROOT,
        }
    }

    /// Where `card_element` draws the button `index`: each is as wide as its label and
    /// the last ends at the card's lower padding. Lines with a button are taller than the thumbnail beside them.
    fn button_bounds(&self, card: Rect, index: usize) -> accesskit::Rect {
        let look = &self.card;
        let beside = self
            .thumbnail
            .as_ref()
            .map_or(0, |_| look.thumbnail_width + look.spacing);
        let height = f64::from(HUD_BUTTON.height);
        let below = (self.labels.len() - 1 - index) as f64 * (height + f64::from(look.spacing));
        let (left, top) = (f64::from(card.x()), f64::from(card.y()));
        let bottom = top + f64::from(card.height()) - f64::from(look.padding_bottom) - below;
        let start = look.padding_left + beside;
        let room = card.width().saturating_sub(start + look.padding_right);
        let left = left + f64::from(start);
        accesskit::Rect::new(
            left,
            bottom - height,
            left + f64::from(button_width(&self.labels[index], room)),
            bottom,
        )
    }

    pub(crate) fn activate_requested_button(&self, request: accesskit::ActionRequest) -> bool {
        request.target_tree == accesskit::TreeId::ROOT
            && request.action == accesskit::Action::Click
            && request
                .target_node
                .0
                .checked_sub(1)
                .and_then(|index| usize::try_from(index).ok())
                .is_some_and(|index| self.press.activate_button(index))
    }
}

#[cfg(test)]
mod tests {
    use iced::advanced::layout::{self, Layout};
    use iced::advanced::renderer::Headless as _;
    use tessera_core::geometry::Rect;

    use crate::hud_draw::{card_element, card_geometry};

    /// A reader gets the place at which the card draws each button.
    #[test]
    fn a_button_says_where_the_card_draws_it() {
        let renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("tiny-skia lays out without a display");
        let work = Rect::new(0, 0, 800, 600).expect("rect");
        for (detail, picture) in [
            (None, None),
            (Some("Opening Mail"), None),
            (None, Some(super::super::tests::picture())),
            (Some("Opening Mail"), Some(super::super::tests::picture())),
        ] {
            let mut view = super::super::tests::view("Test notice", detail);
            view.labels = vec!["Open".into(), "Copy".into()];
            view.thumbnail = picture;
            let card = card_geometry(&view, work).expect("the card fits");
            let mut drawn: iced::Element<'_, ()> =
                card_element(&view, std::time::Duration::from_secs(1), |_| ());
            let mut state = iced::advanced::widget::Tree::new(&drawn);
            let size = iced::Size::new(card.width() as f32, card.height() as f32);
            let node = drawn.as_widget_mut().layout(
                &mut state,
                &renderer,
                &layout::Limits::new(iced::Size::ZERO, size),
            );
            let mut lines = Layout::new(&node).child(0);
            if view.thumbnail.is_some() {
                lines = lines.child(1);
            }
            let buttons: Vec<_> = lines.children().skip(1).map(|b| b.bounds()).collect();
            let tree = view.accessibility(Some(card));
            assert_eq!(buttons.len(), 2);
            for (drawn, (_, said)) in buttons.iter().zip(&tree.nodes[1..]) {
                let said = said.bounds().expect("a button has a place");
                let (left, top) = (f64::from(card.x()), f64::from(card.y()));
                for (said, drawn) in [
                    (said.x0 - left, drawn.x),
                    (said.y0 - top, drawn.y),
                    (said.x1 - left, drawn.x + drawn.width),
                    (said.y1 - top, drawn.y + drawn.height),
                ] {
                    // The card rounds the title and the detail up, each by less than a pixel.
                    assert!((said - f64::from(drawn)).abs() < 2.0, "{said} for {drawn}");
                }
            }
        }
    }

    #[test]
    fn missing_windows_are_available_even_on_a_silent_step() {
        let lines = "Editor — missing\nMail — unavailable";
        let mut card = super::super::tests::view("Work", Some(lines));
        card.speak = false;
        let tree = card.accessibility(None);
        let said = tree.nodes[0].1.label().expect("the card has a name");
        assert!(said.ends_with(lines), "{said}");
        assert_eq!(tree.nodes[0].1.live(), None);
    }
}
