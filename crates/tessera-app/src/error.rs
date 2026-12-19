// SPDX-License-Identifier: GPL-3.0-or-later
//! The app's failures and the message ids it renders through [`tessera_i18n`].

mod app_error;
mod conversions;
mod ids;
mod reason_text;

use crate::{ProcessLanguage, localizer_for};
pub use app_error::AppError;
pub(crate) use app_error::ErrorArg;
pub use ids::message_ids;
pub(crate) use reason_text::ui_reasons_text;
pub use reason_text::{degraded_reason_text, ui_unavailable_text, unsupported_reason_text};
use tessera_i18n::FluentArgs;

/// Renders `error` in the language the process speaks.
///
/// `main` uses this so a failure is reported in the user's language even
/// before the GTK application exists. Before the configuration is read the
/// environment is the only source ([`crate::resolve_locale_from_env`]); once the
/// controller has applied its configured language, `language` holds it and a
/// later failure speaks that language instead.
pub fn fatal_message(error: &AppError, language: &ProcessLanguage) -> String {
    fatal_message_in(error, language.get())
}

/// [`fatal_message`] for an explicit `active` language: the one the controller
/// speaks, or `None` while the environment is still the only source.
pub fn fatal_message_in(error: &AppError, active: Option<&'static str>) -> String {
    error.render(&localizer_for(active))
}

/// The single stderr line a fatal failure prints: the catalog's program prefix
/// and the message, in the language the process speaks.
pub fn fatal_line(error: &AppError, language: &ProcessLanguage) -> String {
    let localizer = language.localizer();
    let mut args = FluentArgs::new();
    args.set("message", error.render(&localizer));
    localizer.text_with(message_ids::ERROR_PREFIX, &args)
}
