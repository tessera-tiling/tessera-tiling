// SPDX-License-Identifier: GPL-3.0-or-later
//! The `ToolkitFactory` impl: each node kind goes to the family that realizes it.

use tessera_ui::preferences::pages::nav::list_id;
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, Tree};
use tessera_ui::toolkit::factory::{ResolvedNode, ToolkitFactory};

use super::board::TurningStack;
use super::factory::AppKitFactory;
use super::native::Native;
use super::peer::AppKitPeer;
use crate::UserNotificationCenterBackend;
use crate::hud::HudWindow;
use crate::tray::NativeStatusBarBackend;

impl ToolkitFactory for AppKitFactory {
    type Control = AppKitPeer;
    type Window = AppKitPeer;
    type List = AppKitPeer;
    type Card = AppKitPeer;
    type Board = AppKitPeer;
    type Dialog = AppKitPeer;
    type Toast = AppKitPeer;
    type ShortcutRecorder = AppKitPeer;
    type Search = AppKitPeer;
    type Diagram = AppKitPeer;
    type Hud = HudWindow;
    type Tray = NativeStatusBarBackend;
    type Notifier = UserNotificationCenterBackend;

    fn realized(&self, tree: &Tree) {
        self.share_heights(tree);
    }

    fn window(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.shell_window(node)
    }

    fn header(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_header(node)
    }

    fn footer(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.container(node, NodeKind::Footer)
    }

    fn sidebar(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.container(node, NodeKind::Sidebar)
    }

    fn nav_item(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_nav_item(node)
    }

    fn search(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_search(node)
    }

    fn page(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.container(node, NodeKind::Page)
    }

    /// The tree draws a segmented group as one control.
    fn group(&mut self, node: &ResolvedNode) -> AppKitPeer {
        if matches!(node.look, Look::Segmented | Look::Levels) {
            self.realize_segments(node)
        } else if node.look == Look::Carded {
            self.carded(node, NodeKind::Group)
        } else {
            self.realize_group(node)
        }
    }

    fn card(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_card(node)
    }

    fn list(&mut self, node: &ResolvedNode) -> AppKitPeer {
        if node.id == list_id() {
            return self.sidebar_list_of(node);
        }
        if node.look == Look::Carded {
            self.carded(node, NodeKind::List)
        } else {
            if node.look == Look::RowList {
                return self.realize_row_list(node);
            }
            self.container(node, NodeKind::List)
        }
    }

    /// A row: its own text, then the parts it holds, as the page declared them. A row that
    /// declares a chosen state is one the reader picks: a click or an Accessibility press on it
    /// is a press on its node, and the page decides what that shows.
    fn list_row(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let peer = self.titled(node, NodeKind::ListRow);
        if let NodeState::Checked(_) = node.state
            && let Native::Titled { outer, .. } = &peer.native
            && let Some(row) = outer.downcast_ref::<TurningStack>()
        {
            row.report_press(node, &self.events);
            if node.look == Look::CycleRow {
                row.allow_drag();
            }
        }
        peer
    }

    /// A chip of a segmented group is a segment of its control.
    fn chip(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_segment(node)
            .unwrap_or_else(|| self.realize_chip(node))
    }

    fn diagram(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_diagram(node)
    }

    fn preview(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_preview(node)
    }

    fn switch(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_switch(node)
    }

    fn choice(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_choice(node)
    }

    fn radio(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_radio(node)
    }

    fn entry(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_entry(node)
    }

    fn number(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_number(node)
    }

    fn color(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_color(node)
    }

    fn fold(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_fold(node)
    }

    fn button(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_button(node)
    }

    fn menu_button(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_menu_button(node)
    }

    fn link(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.button_of(node, NodeKind::Link, true)
    }

    fn note(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.titled(node, NodeKind::Note)
    }

    fn field_button(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.button_of(node, NodeKind::FieldButton, false)
    }

    fn feedback(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.label_of(node, NodeKind::Feedback)
    }

    fn info(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_info(node)
    }

    /// A banner is led by its title, when it has one, and its lines and action follow.
    fn banner(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.titled(node, NodeKind::Banner)
    }

    /// A table is a column of rows: the rows of the tree are its children, each with the
    /// cells the tree gives it.
    fn table(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.container(node, NodeKind::Table)
    }

    fn dialog(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.window_of(node, NodeKind::Dialog)
    }

    fn question(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.window_of(node, NodeKind::Question)
    }

    fn sheet(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.window_of(node, NodeKind::Sheet)
    }

    /// The notice: its text, then its action (the Undo of a move), as the page declared them.
    fn toast(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.titled(node, NodeKind::Toast)
    }

    fn secondary_surface(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.window_of(node, NodeKind::SecondarySurface)
    }

    fn hud(&mut self, node: &ResolvedNode) -> HudWindow {
        self.realize_hud(node)
    }

    fn tray_menu(&mut self, node: &ResolvedNode) -> NativeStatusBarBackend {
        self.realize_tray_menu(node)
    }

    fn menu_item(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_menu_item(node)
    }

    fn notification(&mut self, node: &ResolvedNode) -> UserNotificationCenterBackend {
        self.realize_notification(node)
    }

    fn shortcut_recorder(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_shortcut_recorder(node)
    }

    fn area_board(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_area_board(node)
    }

    fn search_popup(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.container(node, NodeKind::SearchPopup)
    }

    fn text_field(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_text_field(node)
    }

    fn separator(&mut self, node: &ResolvedNode) -> AppKitPeer {
        self.realize_nav_separator(node)
    }
}
