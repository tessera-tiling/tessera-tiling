// SPDX-License-Identifier: GPL-3.0-or-later
//! The About page's "View license" button names why the site page did not open.

use tessera_i18n::{Localizer, shipped_locales};

const ID: &str = "error-ui-license-open-failed";

#[test]
fn every_locale_says_why_the_license_page_did_not_open() {
    for locale in shipped_locales() {
        let text =
            Localizer::with_locale(locale).text_with_pairs(ID, &[("reason", "boom".to_owned())]);
        assert_ne!(text, ID, "{locale}: {ID} is missing");
        assert!(
            text.contains("boom"),
            "{locale}: the reason is lost: {text}"
        );
    }
}
