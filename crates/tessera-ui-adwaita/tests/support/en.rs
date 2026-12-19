// SPDX-License-Identifier: GPL-3.0-or-later
//! The English catalog text of an id.

/// The English catalog text of `id`.
pub fn en(id: &str) -> String {
    tessera_i18n::Localizer::with_locale("en").text(id)
}
