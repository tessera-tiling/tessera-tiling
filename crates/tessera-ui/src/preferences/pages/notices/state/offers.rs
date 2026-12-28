// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

impl NoticesState {
    /// The first pending layout suggestion of `rows` shows in the band; none clears it.
    pub fn offer_layout_suggestion(&mut self, rows: &[crate::preferences::LayoutSuggestionRow]) {
        self.layout_suggestion = rows
            .iter()
            .find(|row| {
                row.layout.is_some() && row.class != tessera_core::layout::OutputClass::Standard
            })
            .cloned();
    }

    /// Follow offer and inverse independently so a new refusal does not erase Undo.
    pub fn offer_swap(
        &mut self,
        offer: &Option<crate::preferences::SwapOfferRow>,
        undo: &Option<crate::preferences::SwapUndoRow>,
    ) {
        self.swap_offer.clone_from(offer);
        self.swap_undo.clone_from(undo);
    }

    pub fn swap_bands_under(&self, parent: &NodeId) -> Vec<TreeNode> {
        self.swap_offer
            .as_ref()
            .map(|row| swap_offer_band(parent, row))
            .into_iter()
            .chain(
                self.swap_undo
                    .as_ref()
                    .map(|row| swap_undo_band(parent, row)),
            )
            .collect()
    }
    /// The layout suggestion band, a child of `parent`; `None` while no suggestion is pending.
    pub fn layout_suggestion_band_under(&self, parent: &NodeId) -> Option<TreeNode> {
        if self.swap_offer.is_some() || self.swap_undo.is_some() {
            return None;
        }
        let row = self.layout_suggestion.as_ref()?;
        Some(layout_suggestion_band(parent, row, row.layout?))
    }
}
