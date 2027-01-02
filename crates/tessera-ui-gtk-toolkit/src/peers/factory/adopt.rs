// SPDX-License-Identifier: GPL-3.0-or-later
//! How a realized widget joins its parent: adopting, mounting, replacing and rehoming rows, and the record the factory keeps of each placement.

use super::*;

impl GtkFactory {
    /// Gives the node `id` a widget its owner built, names and wires (the navigation, whose
    /// rows and search carry behaviour of their own): the peer of the node puts `widget` in the
    /// flow of its parent instead of making a native one. Call before the node is realized.
    ///
    /// The kinds a look draws with a component of its own take adopted widgets: a header, a
    /// switch, a choice, a number, an entry, a button and a list row. A peer over an adopted
    /// widget places it and sets no value on it and wires no signal: the look does, and reports
    /// through [`Self::reporter`]. An adopted [`NodeKind::ListRow`] that is a `GtkListBoxRow`
    /// goes straight into the rows of its list, with no row made around it and no title added;
    /// moving and removing the node move and remove that row. [`Self::adopted_control`] makes
    /// the peer of a node over a widget without the map of adoptions.
    pub fn adopt(&mut self, id: NodeId, widget: &impl IsA<gtk4::Widget>) {
        self.adopted.insert(
            id,
            Adoption {
                widget: widget.as_ref().clone(),
                placed: true,
            },
        );
    }

    /// Gives the header node `id` the box `end`, which a look put in a header of its own: the
    /// children of the node (the organization switch and its state) go into the box, and the
    /// peer puts no header in the window. Call before the node is realized.
    pub fn adopt_header_end(&mut self, id: NodeId, end: &gtk4::Box) {
        self.ends.insert(id, end.clone());
    }

    /// Like [`Self::adopt`], for a widget that already sits where its parent wants it.
    pub fn adopt_in_place(&mut self, id: NodeId, widget: &impl IsA<gtk4::Widget>) {
        self.adopted.insert(
            id,
            Adoption {
                widget: widget.as_ref().clone(),
                placed: false,
            },
        );
    }

    /// Appends `widget` to the container of the node `parent`, after what the tree puts there:
    /// the content a surface holds that the tree does not describe (the stack of sections).
    /// `false` where the container of the node takes none.
    pub fn mount(&self, parent: &NodeId, widget: &impl IsA<gtk4::Widget>) -> bool {
        self.registry
            .borrow()
            .get(parent)
            .is_some_and(|host| host.slots.mount(widget.as_ref()))
    }

    /// Makes `widget` the row of the list row `row` in the list it sits in, in its place: the
    /// row a look draws for the control the list row holds (a libadwaita row is a row of the
    /// list itself). The tree keeps moving and removing the list row, and the widget follows.
    /// `false` where the list row sits in no list of rows.
    pub fn replace_row(&self, row: &NodeId, widget: &impl IsA<gtk4::Widget>) -> bool {
        let Some((_, Some(parent))) = self.placed.get(row) else {
            return false;
        };
        self.registry
            .borrow()
            .get(parent)
            .is_some_and(|host| host.replace(row, widget.as_ref()))
    }

    /// Puts `widget` in the middle band of the window `parent`, right after what the node
    /// `after` placed there: the content the tree leaves out of the form it was realized in
    /// (the compact section selector). `false` where the container is not a window.
    pub fn mount_after(
        &self,
        parent: &NodeId,
        after: &NodeId,
        widget: &impl IsA<gtk4::Widget>,
    ) -> bool {
        self.registry
            .borrow()
            .get(parent)
            .is_some_and(|host| host.mount_after(after, widget.as_ref()))
    }

    /// Moves every container of the realization to the compact form, or back to the wide one.
    pub fn set_compact(&self, compact: bool) {
        for host in self.registry.borrow().values() {
            host.set_compact(compact);
        }
        self.compact.set(compact);
        self.share_in_form(compact);
        self.pictures.borrow_mut().retain(|weak| {
            weak.upgrade().is_some_and(|picture| {
                picture.set_compact(compact);
                true
            })
        });
        self.lines.borrow_mut().retain(|weak| {
            weak.upgrade().is_some_and(|line| {
                stack_line(&line, compact);
                true
            })
        });
        let width = slider_width(&self.table, compact);
        self.knobs.borrow_mut().retain(|weak| {
            weak.upgrade().is_some_and(|knob| {
                knob.set_width_request(width);
                true
            })
        });
    }

    /// The widget `node` adopted ([`Self::adopt`]), wrapped as a peer that only places it.
    pub(super) fn adopted(&mut self, node: &ResolvedNode) -> Option<Built> {
        let Adoption { widget, placed } = self.adopted.remove(&node.id)?;
        let mut built = Built::new(&widget, TextSink::Kept);
        built.placed = placed;
        Some(built)
    }

    /// The widget `node` adopted, or the native one `make` builds.
    pub(super) fn adopted_or(
        &mut self,
        node: &ResolvedNode,
        make: impl FnOnce() -> Built,
    ) -> Built {
        self.adopted(node).unwrap_or_else(make)
    }

    pub(super) fn parent_host(&self, node: &ResolvedNode) -> Option<Rc<Host>> {
        let parent = node.parent.as_ref()?;
        self.registry.borrow().get(parent).cloned()
    }

    pub(super) fn record(&mut self, node: &ResolvedNode, native: Option<&'static str>) {
        self.placed
            .insert(node.id.clone(), (node.kind, node.parent.clone()));
        self.made.push(PeerRecord {
            id: node.id.clone(),
            kind: node.kind,
            native,
        });
    }

    /// The kind of the node `id` and the node above it, once the tree placed it.
    pub fn placement_of(&self, id: &NodeId) -> Option<(NodeKind, Option<NodeId>)> {
        self.placed.get(id).cloned()
    }

    /// Whether `node` sits where its parent already says what it is: inside a card, or in a row
    /// that draws its caption (the core's `row_captions`). Its text is then its name and its
    /// tooltip, with no caption beside it.
    pub(super) fn captionless(&self, node: &ResolvedNode) -> bool {
        let parent = node
            .parent
            .as_ref()
            .and_then(|parent| self.placed.get(parent))
            .map(|(kind, _)| *kind);
        tessera_ui::toolkit::realize::captionless(node.row_captions, parent)
    }

    /// What `id` resolves to for relations and lookup is `widget` now: a look moved what the
    /// peer shows into its own row (the unit the row carries as its suffix), while the peer's
    /// own root stays out of the window.
    pub fn rehome(&mut self, id: &NodeId, widget: &impl IsA<gtk4::Widget>) {
        self.widgets.insert(id.clone(), widget.clone().upcast());
        self.relate();
    }
}
