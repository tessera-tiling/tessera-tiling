// SPDX-License-Identifier: GPL-3.0-or-later
//! The HUD names a layout through the catalog: it takes the typed `LayoutId`,
//! so no caller can hand it an untranslated name.

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::{HudMessage, hud_text, layout_label};

#[test]
fn hud_text_selects_the_expected_message() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");

    let layout = hud_text(HudMessage::LayoutChanged(LayoutId::Tall), &english);
    assert!(
        layout.contains(&layout_label(LayoutId::Tall, &english)),
        "{layout}"
    );
    assert!(!layout.contains('{'), "{layout}");

    let scope = hud_text(HudMessage::ScopeChanged("All outputs"), &english);
    assert!(scope.contains("All outputs"), "{scope}");

    let adjusted = hud_text(
        HudMessage::GeometryAdjusted {
            requested: "1280x720",
            effective: "1280x712",
        },
        &english,
    );
    assert!(adjusted.contains("1280x720"), "{adjusted}");
    assert!(adjusted.contains("1280x712"), "{adjusted}");

    let rejected = hud_text(
        HudMessage::GeometryRejected {
            layout: LayoutId::Bsp,
        },
        &english,
    );
    assert!(
        rejected.contains(&layout_label(LayoutId::Bsp, &english)),
        "{rejected}"
    );
    assert!(!rejected.contains('{'), "{rejected}");

    let arranged = hud_text(HudMessage::ArrangementChanged("Independiente"), &portuguese);
    assert!(arranged.contains("Independiente"), "{arranged}");
    assert!(!arranged.contains('{'), "{arranged}");

    let counted = hud_text(HudMessage::WindowCount(7), &english);
    assert!(counted.contains('7'), "{counted}");
    assert!(!counted.contains('{'), "{counted}");

    // The same message in two locales is not the same copy.
    assert_ne!(
        hud_text(
            HudMessage::GeometryRejected {
                layout: LayoutId::Bsp
            },
            &english
        ),
        hud_text(
            HudMessage::GeometryRejected {
                layout: LayoutId::Bsp
            },
            &portuguese
        )
    );
    assert_ne!(
        hud_text(HudMessage::WindowCount(7), &english),
        hud_text(HudMessage::WindowCount(7), &portuguese)
    );
}
