// SPDX-License-Identifier: GPL-3.0-or-later
//! What the factory shows of a realized tree: the visible area of a peer, the surface that owns it, the compact layout and the miniatures and boards it draws.

use super::*;

impl GtkFactory {
    /// The visible area a dialog of `node` is kept inside: the work area of the monitor its
    /// owner is on, else the first one. Where none is known nothing limits it, and the core's
    /// size stands.
    pub(super) fn visible_area(&self, node: &ResolvedNode) -> Size {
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
            .and_then(|(surface, display)| display.monitor_at_surface(&surface))
            .or_else(|| display?.monitors().item(0)?.downcast().ok());
        monitor.map_or(
            Size {
                width: u32::MAX,
                height: u32::MAX,
            },
            |monitor| {
                let area = work_area(&monitor);
                Size {
                    width: area.width().unsigned_abs(),
                    height: area.height().unsigned_abs(),
                }
            },
        )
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
