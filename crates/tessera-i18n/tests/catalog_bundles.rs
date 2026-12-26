// SPDX-License-Identifier: GPL-3.0-or-later
//! Extension catalogs: registration refuses a shared id; a registered bundle resolves.

use tessera_i18n::{CatalogBundle, CatalogError, Localizer, check_bundles, register_bundles};

fn fake(locale: &str) -> Option<&'static str> {
    match locale {
        "en" => Some("ui-fake-extension-title = Fake extension\n"),
        "de" => Some("ui-fake-extension-title = Falsche Erweiterung\n"),
        _ => None,
    }
}

fn colliding(locale: &str) -> Option<&'static str> {
    (locale == "en").then_some("ui-tray-quit = Leave\n")
}

const FAKE: CatalogBundle = CatalogBundle {
    name: "fake",
    source: fake,
};

#[test]
fn a_bundle_that_redefines_a_core_id_is_refused() {
    let bundle = CatalogBundle {
        name: "colliding",
        source: colliding,
    };
    assert_eq!(
        check_bundles(&[bundle]),
        Err(CatalogError::Collision {
            bundle: "colliding",
            owner: "tessera",
            id: "ui-tray-quit".to_owned(),
        })
    );
}

#[test]
fn two_bundles_that_share_an_id_are_refused() {
    let twin = CatalogBundle {
        name: "twin",
        source: fake,
    };
    assert_eq!(
        register_bundles(vec![FAKE, twin]),
        Err(CatalogError::Collision {
            bundle: "twin",
            owner: "fake",
            id: "ui-fake-extension-title".to_owned(),
        })
    );
}

#[test]
fn a_registered_bundle_resolves_in_its_locale_and_falls_back_to_english() {
    register_bundles(vec![FAKE]).expect("the fake bundle shares no id");
    let message = tessera_i18n::Message::new("ui-fake-extension-title").unwrap();
    assert_eq!(
        message.text(&Localizer::with_locale("de")),
        "Falsche Erweiterung"
    );
    assert_eq!(
        register_bundles(vec![FAKE]),
        Err(CatalogError::AlreadyRegistered)
    );

    assert_eq!(
        Localizer::with_locale("de").text("ui-fake-extension-title"),
        "Falsche Erweiterung"
    );
    assert_eq!(
        Localizer::with_locale("fr").text("ui-fake-extension-title"),
        "Fake extension"
    );
    assert_eq!(
        Localizer::with_locale("en").text("ui-tray-quit"),
        "Quit Tessera"
    );
}

#[test]
fn repeated_lookups_load_a_catalog_only_once() {
    use tessera_i18n::catalog_loads_on_this_thread;
    let before = catalog_loads_on_this_thread();
    let localizer = Localizer::with_locale("en");
    assert_eq!(catalog_loads_on_this_thread(), before);
    for _ in 0..2 {
        assert_eq!(localizer.text("ui-tray-quit"), "Quit Tessera");
        assert_eq!(catalog_loads_on_this_thread(), before + 1);
    }
}
