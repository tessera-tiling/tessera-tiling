// SPDX-License-Identifier: GPL-3.0-or-later
//! The English localizer shared by integration tests.

/// The English localizer.
pub fn en_localizer() -> tessera_i18n::Localizer {
    tessera_i18n::Localizer::with_locale("en")
}
