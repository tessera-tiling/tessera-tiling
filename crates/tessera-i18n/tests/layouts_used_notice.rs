// SPDX-License-Identifier: GPL-3.0-or-later
//! The notice the Layouts page floats after "Use on {area}" takes the layout and the area it names.

use tessera_i18n::{FluentArgs, Localizer, shipped_locales};

#[test]
fn the_used_notice_names_layout_and_place() {
    for locale in shipped_locales() {
        let mut args = FluentArgs::new();
        args.set("layout", "LAYOUT-NAME");
        args.set("place", "PLACE-NAME");
        let text = Localizer::with_locale(locale).text_with("ui-layouts-used-notice", &args);
        assert!(
            text.contains("LAYOUT-NAME") && text.contains("PLACE-NAME"),
            "{locale}: {text}"
        );
    }
}
