// SPDX-License-Identifier: GPL-3.0-or-later
//! What the factory shows of a realized tree: the visible area of a peer, the surface that owns it, the compact layout and the miniatures and boards it draws.

use super::*;

impl GtkFactory {
    /// The visible area a dialog of `node` is kept inside: the work area of the monitor its
    /// owner is on, else the first one. Where none is known nothing limits it, and the core's
    /// size stands.
    pub(super) fn visible_area(&self, node: &ResolvedNode) -> Size {
        use tessera_ui::preferences::PreferencesWindowPolicy;
        let owner = self.owner_surface(node).map(|owner| match owner {
            Surface::Window(window) => window.upcast::<gtk4::Widget>(),
            Surface::Layer(layer) => layer,
        });
        let display = owner
            .as_ref()
            .map_or_else(gtk4::gdk::Display::default, |owner| Some(owner.display()));
        let monitor = owner
            .and_then(|owner| owner.native()?.surface())
            .zip(display.clone())
            .and_then(|(surface, display)| display.monitor_at_surface(&surface));
        let size = |monitor: gtk4::gdk::Monitor| {
            let area = work_area(&monitor);
            Size {
                width: area.width().unsigned_abs(),
                height: area.height().unsigned_abs(),
            }
        };
        PreferencesWindowPolicy::dialog_work_area(monitor.map(size), || {
            display?.monitors().item(0)?.downcast().ok().map(size)
        })
    }

    /// The surface a window of the tree belongs to: the nearest one above its node.
    pub(super) fn owner_surface(&self, node: &ResolvedNode) -> Option<Surface> {
        self.parent_host(node)
            .and_then(|parent| parent.surface.clone())
    }
}

impl tessera_ui::toolkit::factory::ResponsiveFactory for GtkFactory {
    fn set_compact(&self, compact: bool) {
        Self::set_compact(self, compact);
    }

    fn show_miniatures(&self, tree: &tessera_ui::toolkit::component::Tree) {
        Self::show_miniatures(self, tree);
    }
}

impl GtkFactory {
    pub(crate) fn comparison_targets(&self, tree: &Tree) -> Option<(Shown, Shown)> {
        let comparison = tessera_ui::toolkit::hud::HudParts::of(tree)?.comparison?;
        let shown = self.miniatures.borrow();
        Some((
            shown.get(&comparison.now.id)?.clone(),
            shown.get(&comparison.suggested.id)?.clone(),
        ))
    }

    /// Draws on every preview the miniature its node of `tree` carries: the realization leaves
    /// the picture out of the resolved node, so a caller shows it after each `realize`.
    pub fn show_miniatures(&self, tree: &Tree) {
        let mut shown = self.miniatures.borrow_mut();
        shown.retain(|_, (area, _)| area.upgrade().is_some());
        for node in tree.nodes() {
            let Some((area, held)) = shown.get(&node.id) else {
                continue;
            };
            if *held.borrow() != node.miniature {
                held.replace(node.miniature.clone());
                if let Some(area) = area.upgrade() {
                    area.queue_draw();
                }
            }
        }
        self.show_boards(tree);
        let mut moves = self.moves.borrow_mut();
        moves.clear();
        if !self.boards.borrow().is_empty() {
            moves.extend(
                tree.nodes()
                    .filter(|node| node.kind == NodeKind::Choice && node.id.key("row").is_some())
                    .cloned(),
            );
        }
    }

    /// Measures the cards of every grid of `tree` by the core's track rule, with the natural
    /// widths of their widgets, and lays each grid out again by it.
    pub(super) fn show_grids(&self, tree: &Tree) {
        let mut pending = false;
        let mut grids = self.grids.borrow_mut();
        grids.retain(|_, grid| grid.wrap.upgrade().is_some());
        for node in tree.nodes() {
            let Some(grid) = grids.get(&node.id) else {
                continue;
            };
            let Some(wrap) = grid.wrap.upgrade() else {
                continue;
            };
            // Until the grid joins a window, CSS scoped under `window.tessera-preferences`
            // does not match its labels yet.
            if wrap.root().is_none() {
                pending = true;
                continue;
            }
            let Some(track) = tessera_ui::toolkit::layout::grid_track(
                tree,
                node,
                &self.table,
                grid.compact,
                &grid.drawn,
                |node, width| self.natural_size(node, width),
                u32::MAX,
            ) else {
                continue;
            };
            grid.track.set(track);
            lay_out_grid(&wrap, grid.least, track, grid.columns);
        }
        drop(grids);
        if pending {
            self.pending_grids.replace(Some(tree.clone()));
        } else {
            self.pending_grids.take();
        }
    }

    /// Measures grids realized before their widgets joined a window.
    pub(crate) fn show_pending_grids(&self) {
        if let Some(tree) = self.pending_grids.take() {
            self.show_grids(&tree);
        }
    }

    /// Gives the widgets of the nodes that share an extent in `tree` ([`shared_peers`]) the
    /// largest of theirs along it, through the size group GTK has for it.
    pub(super) fn share_extents(&self, tree: &Tree) {
        let mut shared = self.shared.borrow_mut();
        for (group, ..) in shared.drain(..) {
            for widget in group.widgets() {
                group.remove_widget(&widget);
            }
        }
        let beside = shared_peers(tree, true);
        for (id, peers) in shared_peers(tree, false) {
            // Each group is made once, from its first part.
            let Some(first) = peers.first().filter(|first| first.id == id) else {
                continue;
            };
            let mode = match child_form(&first.layout, false).shared_extent {
                Some(SharedExtent::Width) => gtk4::SizeGroupMode::Horizontal,
                // In a vertical group GTK measures the other widgets without a width, so a text that
                // wraps counts as one line. The columns these parts stand in are equally wide.
                Some(SharedExtent::Height | SharedExtent::Both) => gtk4::SizeGroupMode::Both,
                None => continue,
            };
            let group = gtk4::SizeGroup::new(mode);
            for widget in peers.iter().filter_map(|peer| self.widgets.get(&peer.id)) {
                group.add_widget(widget);
            }
            shared.push((group, mode, !beside.contains_key(&id)));
        }
        drop(shared);
        self.share_in_form(self.compact.get());
    }

    /// Lets the groups whose widgets the compact form stacks share nothing in that form.
    pub(super) fn share_in_form(&self, compact: bool) {
        for (group, mode, stacks) in self.shared.borrow().iter() {
            group.set_mode(if compact && *stacks {
                gtk4::SizeGroupMode::None
            } else {
                *mode
            });
        }
    }

    /// The natural size of the widget of `node` at most `width` wide, its margins left out: the
    /// size the core measures a leaf by. The title of a titled node has no widget of its own:
    /// it is the first label the widget of its parent draws.
    fn natural_size(&self, node: &TreeNode, width: u32) -> Size {
        let avail = i32::try_from(width).unwrap_or(i32::MAX);
        let natural = |widget: &gtk4::Widget, orientation, for_size| {
            widget.measure(orientation, for_size).1.max(0)
        };
        let (widget, across) = if let Some(widget) = self.widgets.get(&node.id) {
            let across = widget.margin_start() + widget.margin_end();
            (widget.clone(), across)
        } else if node.id.name() == Some("title")
            && let Some(label) = self
                .widgets
                .iter()
                .find(|(parent, _)| node.id.is_child_of(parent))
                .and_then(|(_, parent)| first_label(parent))
        {
            (label.upcast(), 0)
        } else {
            return Size {
                width: 0,
                height: 0,
            };
        };
        let wide = (natural(&widget, gtk4::Orientation::Horizontal, -1) - across).clamp(0, avail);
        let high = natural(&widget, gtk4::Orientation::Vertical, wide + across);
        Size {
            width: u32::try_from(wide).unwrap_or(0),
            height: u32::try_from(high).unwrap_or(0),
        }
    }

    /// Hands every board the node of `tree` it lays its cards out by, and lays them out again.
    pub(super) fn show_boards(&self, tree: &Tree) {
        let mut boards = self.boards.borrow_mut();
        boards.retain(|_, (wrap, _)| wrap.upgrade().is_some());
        for node in tree.nodes() {
            let Some((wrap, read)) = boards.get(&node.id) else {
                continue;
            };
            read.replace(Some(BoardRead { node: node.clone() }));
            if let Some(wrap) = wrap.upgrade() {
                lay_out_board(&wrap, read);
            }
        }
    }

    /// The symbolic icon name of `glyph`: the one fixed table of the GTK looks: monochrome line
    /// glyphs shipped in the icon bundle of this crate.
    #[must_use]
    pub fn symbolic_app_glyph(glyph: AppGlyph) -> &'static str {
        match glyph {
            AppGlyph::Browser => "tessera-app-browser-symbolic",
            AppGlyph::Terminal => "tessera-app-terminal-symbolic",
            AppGlyph::Editor => "tessera-app-editor-symbolic",
            AppGlyph::Calculator => "tessera-app-calculator-symbolic",
            AppGlyph::Folder => "tessera-app-folder-symbolic",
            AppGlyph::Music => "tessera-app-music-symbolic",
            AppGlyph::Window => "tessera-app-window-symbolic",
        }
    }
}

/// The first label under `widget`, depth first.
fn first_label(widget: &gtk4::Widget) -> Option<gtk4::Label> {
    let mut child = widget.first_child();
    while let Some(next) = child {
        if let Ok(label) = next.clone().downcast::<gtk4::Label>() {
            return Some(label);
        }
        if let Some(label) = first_label(&next) {
            return Some(label);
        }
        child = next.next_sibling();
    }
    None
}
