// SPDX-License-Identifier: GPL-3.0-or-later
//! The keys of a page: the shortcuts it installs, what each key does and the order hint it draws.

use super::*;
use tessera_ui::preferences::chord::{ChordMods, NamedKey};
use tessera_ui::toolkit::event::reorder::{
    DirectionalOrder, combined_order_hint, order_arrow, ordered_rows,
};

impl PageView {
    /// Puts the key controller of the page on `root`, once.
    pub(super) fn install_keys(&self, root: &gtk4::Widget) {
        if self
            .keyed
            .borrow()
            .as_ref()
            .and_then(glib::WeakRef::upgrade)
            .as_ref()
            == Some(root)
        {
            return;
        }
        let keys = gtk4::EventControllerKey::new();
        keys.connect_key_pressed({
            let me = self.me.clone();
            move |_, key, _, state| {
                if me.upgrade().is_some_and(|view| view.key(key, state)) {
                    Propagation::Stop
                } else {
                    Propagation::Proceed
                }
            }
        });
        root.add_controller(keys);
        *self.keyed.borrow_mut() = Some(root.downgrade());
    }

    /// The keys of the rows the reader puts in order, on the row or the card of a layout that holds
    /// the focus: Alt plus an arrow moves what it shows one place, Delete (on the row or the card
    /// of a layout itself, not on a field inside it) presses its remove button. Whether the move or
    /// the press is offered is the state's to say.
    pub(in crate::preferences::window) fn key(&self, key: Key, modifiers: ModifierType) -> bool {
        let mods = ChordMods {
            alt: modifiers.contains(ModifierType::ALT_MASK),
            ..ChordMods::default()
        };
        let Some(tree) = self.tree.borrow().clone() else {
            return false;
        };
        let page = tree.root().id.clone();
        let detail = detail_id(&page);
        let arrow = match key {
            Key::Up => Some(NamedKey::Up),
            Key::Down => Some(NamedKey::Down),
            Key::Left => Some(NamedKey::Left),
            Key::Right => Some(NamedKey::Right),
            Key::Delete => None,
            _ => return false,
        };
        let arrow = match arrow {
            Some(key) => match order_arrow(key, mods, DirectionalOrder::AnyArrow) {
                Some(arrow) => Some(arrow),
                None => return false,
            },
            None => None,
        };
        let Some(focus) = self
            .native(&page)
            .and_then(|page| page.root())
            .and_then(|window| window.focus())
        else {
            return false;
        };
        let target = ordered_rows(&tree)
            .filter(|row| key != Key::Delete || row.look == Look::CycleRow)
            .chain(tree.get(&detail))
            .find_map(|node| {
                let widget = self.native(&node.id)?;
                // The focus may sit on the row/card itself or on the wrapper around it.
                let holds = if key == Key::Delete {
                    focus == widget || widget.parent().as_ref() == Some(&focus)
                } else {
                    focus == widget
                        || focus.is_ancestor(&widget)
                        || widget.parent().as_ref() == Some(&focus)
                };
                holds.then_some(node)
            });
        let Some(held) = target else {
            return false;
        };
        let Some(arrow) = arrow else {
            if held.kind == NodeKind::ListRow && held.state != NodeState::Checked(true) {
                (self.post)(WindowInput::Edit(held.id.clone(), Edit::Press));
            }
            (self.post)(WindowInput::Edit(remove_id(&page), Edit::Press));
            return true;
        };
        // The core moves what the row or the card shows.
        (self.post)(WindowInput::Reorder {
            node: held.id.clone(),
            arrow,
        });
        true
    }

    /// The hint of the areas list reads as one sentence with the keys of the order drawn as key
    /// caps in the same text, so they wrap with it. The sentence starts with the hint the tree
    /// declares, so the label keeps what the tree says and adds the keys.
    pub(super) fn draw_order_hint(
        &self,
        realizer: &dyn TreeRealizer,
        page: &NodeId,
        segments: Vec<Segment>,
    ) {
        // The tree declares the hint as a sentence and the keys sentence; the sentence label
        // takes both, so the keys sentence is hidden.
        let (sentence, more) = combined_order_hint(page);
        let Some(label) = realizer.native(&sentence).and_downcast::<gtk4::Label>() else {
            return;
        };
        if let Some(more) = realizer.native(&more) {
            more.set_visible(false);
        }
        let lead = segments
            .iter()
            .take_while(|segment| matches!(segment, Segment::Text(_)))
            .count();
        let sentence: Vec<&str> = segments[..lead]
            .iter()
            .filter_map(|segment| match segment {
                Segment::Text(text) => Some(text.as_str()),
                Segment::Key(_) => None,
            })
            .collect();
        label.set_text(&sentence.join(" "));
        // The keys, the plus and the "or" are one unit beside the sentence: the line breaks
        // before the whole phrase, never inside it.
        // A wrapping group holds each child in a `FlowBoxChild`: the keys take a child of their
        // own after the sentence's, so the line breaks before them as one unit.
        let slot = label.parent().and_downcast::<gtk4::FlowBoxChild>();
        let flow = slot
            .as_ref()
            .and_then(|slot| slot.parent())
            .and_downcast::<gtk4::FlowBox>();
        let Some(parent) = label.parent() else {
            return;
        };
        let mut sibling = match (&slot, &flow) {
            (Some(slot), Some(_)) => slot.next_sibling(),
            _ => label.next_sibling(),
        };
        while let Some(widget) = sibling {
            sibling = widget.next_sibling();
            let held = widget
                .downcast_ref::<gtk4::FlowBoxChild>()
                .and_then(gtk4::FlowBoxChild::child);
            if held.as_ref().unwrap_or(&widget).widget_name() == ORDER_KEYS {
                match &flow {
                    Some(flow) => flow.remove(&widget),
                    None => widget.unparent(),
                }
            }
        }
        let keys = gtk4::Box::new(gtk4::Orientation::Horizontal, self.order_key_gap);
        keys.set_widget_name(ORDER_KEYS);
        // The core declares this phrase an inline run of the sentence before it: mark it so
        // the wrapping layout runs it on in that sentence's last line when it fits there.
        keys.add_css_class(crate::peers::INLINE_RUN);
        keys.set_valign(gtk4::Align::Center);
        for segment in &segments[lead..] {
            let (text, cap) = match segment {
                Segment::Text(text) => (text, false),
                Segment::Key(key) => (key, true),
            };
            let part = gtk4::Label::new(Some(text));
            part.set_valign(gtk4::Align::Center);
            if cap {
                part.add_css_class("keycap");
            }
            keys.append(&part);
        }
        match (&slot, &flow) {
            (Some(slot), Some(flow)) => {
                flow.insert(&keys, slot.index() + 1);
                // The child that GTK puts around the keys has the padding of the theme.
                if let Some(item) = keys.parent() {
                    item.add_css_class("tessera-flow-child");
                }
            }
            _ => keys.insert_after(&parent, Some(&label)),
        }
    }
}
