// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

pub(super) fn fill(session: &App, model: &mut PreferencesModel) {
    let state = session.state();
    model.swap_offer = session.swap_search_outcome().and_then(|outcome| {
        let tessera_core::layout::SwapSearchResult::Found(choice) = &outcome.result else {
            return None;
        };
        let layout = match choice {
            tessera_core::layout::SwapChoice::Builtin(layout) => session
                .localizer()
                .text(tessera_ui::preferences::layout_message(*layout)),
            tessera_core::layout::SwapChoice::Custom(key) => {
                tessera_core::text::sanitize_text(key, tessera_core::text::WINDOW_LABEL_MAX_CHARS)
            }
        };
        Some(tessera_ui::preferences::SwapOfferRow {
            id: outcome.id.clone(),
            outside_cycle: match choice {
                tessera_core::layout::SwapChoice::Builtin(layout) => {
                    !state.configured_layouts().contains(layout)
                }
                tessera_core::layout::SwapChoice::Custom(_) => true,
            },
            layout,
            conflict: session
                .swap_error(&outcome.refusal)
                .render_cause(session.localizer())?,
        })
    });
    model.swap_undo = session.swap_undo_offer().and_then(|offer| {
        let [left, right] = offer.refusal.destinations.as_slice() else {
            return None;
        };
        let name = |id| {
            let identity = &session.state.window(id)?.observed.identity;
            let name = identity
                .app_names
                .first()
                .map(|name| name.as_ref())
                .or_else(|| (!identity.class.is_empty()).then_some(identity.class.as_ref()))?;
            let name =
                tessera_core::text::sanitize_text(name, tessera_core::text::WINDOW_LABEL_MAX_CHARS);
            (!name.is_empty()).then_some(name)
        };
        let anonymous = || session.localizer().text("ui-swap-conflict-anonymous");
        let first = name(left.window).unwrap_or_else(anonymous);
        let second = name(right.window).unwrap_or_else(anonymous);
        let receipt = if first == second {
            session
                .localizer()
                .text_with_pairs("ui-swap-offer-receipt-one", &[("app", first)])
        } else {
            session.localizer().text_with_pairs(
                "ui-swap-offer-receipt",
                &[("first", first), ("second", second)],
            )
        };
        Some(tessera_ui::preferences::SwapUndoRow {
            id: offer.id.clone(),
            receipt,
        })
    });
}
