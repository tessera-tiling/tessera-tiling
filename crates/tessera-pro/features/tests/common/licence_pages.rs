// SPDX-License-Identifier: Elastic-2.0
//! States of the licence key row shared by its semantic and frame tests.

use tessera_i18n::Localizer;
use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus, SeatRequest};
use tessera_pro::i18n::ids;
use tessera_pro::preferences::pro::{self, KeyDraft};
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::{NodeId, Surface};

/// The page without a licence: as it opens, while the issuer answers, after a refusal, when the
/// key store does not answer, and when it asks for a new installation.
pub fn pages(localizer: &Localizer) -> Vec<(&'static str, Tree)> {
    let free = FeatureAccess::offered(ProStatus::Free(FreeReason::Absent));
    let store = SeatRequest::StoreError("error-seat-store-locked".to_owned());
    let refused = KeyDraft {
        text: "a pasted key ".repeat(20),
        error: Some(ids::ERROR_SEAT_CONFIRM.text(localizer)),
        ..KeyDraft::default()
    };
    let confirming = KeyDraft {
        confirm_installation: true,
        ..KeyDraft::default()
    };
    [
        ("free", free.clone(), KeyDraft::default()),
        (
            "waiting",
            free.clone().with_request(Some(SeatRequest::Waiting)),
            KeyDraft::default(),
        ),
        (
            "locked",
            free.clone().with_request(Some(store)),
            KeyDraft::default(),
        ),
        ("refused", free.clone(), refused),
        ("confirming", free, confirming),
    ]
    .into_iter()
    .map(|(state, access, draft)| {
        let mut model = PreferencesModel::new(localizer);
        tessera_pro::preferences::set_access(&mut model, &access);
        let content = NodeId::root(Surface::Preferences).child("content");
        (
            state,
            Tree::new(pro::page(&content, &model, &draft)).expect("the page builds"),
        )
    })
    .collect()
}
