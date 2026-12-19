// SPDX-License-Identifier: GPL-3.0-or-later
//! The English catalog text of an id with arguments.

/// The English catalog text of `id` with the named string `args`.
pub fn en_with(id: &str, args: &[(&'static str, &str)]) -> String {
    let mut fluent = tessera_i18n::FluentArgs::new();
    for (name, value) in args {
        fluent.set(*name, *value);
    }
    tessera_i18n::Localizer::with_locale("en").text_with(id, &fluent)
}
