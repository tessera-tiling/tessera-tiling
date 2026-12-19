// SPDX-License-Identifier: GPL-3.0-or-later
//! Fluent bidi isolates (U+2068/U+2069) must not reach native labels.

use tessera_i18n::{FluentArgs, Localizer};

#[test]
fn formatted_text_has_no_isolation_marks() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let mut args = FluentArgs::new();
        args.set("state", "Não concedida");
        args.set("count", 3);
        for key in ["ui-permission-status", "hud-window-count"] {
            let text = localizer.text_with(key, &args);
            assert_ne!(text, key, "{locale}: `{key}` missing");
            assert!(
                !text.contains(['\u{2068}', '\u{2069}']),
                "{locale}: {text:?}"
            );
        }
    }
}
