// SPDX-License-Identifier: GPL-3.0-or-later
//! Pop-up choices and radio buttons.

use objc2::rc::Retained;
use objc2::{MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSButton, NSMenuItem, NSPopUpButton, NSPopUpButtonCell};
use objc2_foundation::NSString;
use tessera_ui::toolkit::component::{Look, NodeKind};
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::layout::{SizeRule, TranslationTable};

use super::face::FacePopUp;
use super::factory::AppKitFactory;
use super::peer::AppKitPeer;
use crate::peers::helpers::child;

/// The cell of a pop-up: the one that draws the closed pop-up.
fn popup_cell(popup: &NSPopUpButton) -> Option<Retained<NSPopUpButtonCell>> {
    popup.cell()?.downcast::<NSPopUpButtonCell>().ok()
}

/// Whether the closed pop-up draws the item it has picked (`NSPopUpButtonCell`).
pub(super) fn uses_item_from_menu(popup: &NSPopUpButton, uses: bool) {
    if let Some(cell) = popup_cell(popup) {
        cell.setUsesItemFromMenu(uses);
    }
}

/// The closed pop-up draws `text` and not the item picked, with no item of it in the menu: a
/// menu item of its own, which stays drawn because the pop-up no longer follows its pick.
pub(super) fn draw_choice_text(popup: &NSPopUpButton, text: &str) {
    let shown = NSMenuItem::new(MainThreadMarker::from(popup));
    shown.setTitle(&NSString::from_str(text));
    uses_item_from_menu(popup, false);
    if let Some(cell) = popup_cell(popup) {
        cell.setMenuItem(Some(&shown));
    }
}

impl AppKitFactory {
    pub(super) fn realize_choice(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let popup = NSPopUpButton::new(self.mtm);
        // `.window select` keeps a `min-height` the pop-up's own cell is under.
        popup
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(f64::from(node.drawn.choice_row_min_height))
            .setActive(true);
        self.reporting(node, NodeKind::Choice, popup)
    }

    /// A pull-down pop-up: it draws the node's own text and acts on the option picked.
    pub(super) fn realize_menu_button(&mut self, node: &ResolvedNode) -> AppKitPeer {
        let popup = if node.look == Look::Borderless {
            // A borderless menu is the text and its arrow, with no face behind them.
            let popup = NSPopUpButton::initWithFrame_pullsDown(
                NSPopUpButton::alloc(self.mtm),
                objc2_foundation::NSRect::ZERO,
                true,
            );
            popup.setBordered(false);
            popup
        } else {
            Retained::into_super(FacePopUp::new(self.mtm, node.drawn.clone()))
        };
        // `.btn` keeps a min-height the unbordered pop-up no longer has.
        popup
            .heightAnchor()
            .constraintGreaterThanOrEqualToConstant(f64::from(node.drawn.button_min_height))
            .setActive(true);
        // A selector field, not a pill: it is as wide as the core declares.
        if let SizeRule::Metric(width) = child(node).size {
            popup
                .widthAnchor()
                .constraintEqualToConstant(f64::from(self.table.metric(width)))
                .setActive(true);
        }
        self.reporting(node, NodeKind::MenuButton, popup)
    }

    pub(super) fn realize_radio(&mut self, node: &ResolvedNode) -> AppKitPeer {
        // SAFETY: a radio button with no target and no action is valid; `reporting` sets both.
        let radio = unsafe {
            NSButton::radioButtonWithTitle_target_action(&NSString::new(), None, None, self.mtm)
        };
        self.reporting(node, NodeKind::Radio, radio)
    }
}
