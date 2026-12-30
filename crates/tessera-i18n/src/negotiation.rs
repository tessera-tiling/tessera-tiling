// SPDX-License-Identifier: GPL-3.0-or-later
//! Locale negotiation: which shipped catalog a process speaks, from the override,
//! the preference and the system's preferred languages, in that order.

use fluent_langneg::{
    LanguageIdentifier as NegotiationId, NegotiationStrategy, negotiate_languages,
};
use i18n_embed::unic_langid::LanguageIdentifier;

use crate::{FALLBACK_LOCALE, Localizer, shipped_locales};

/// The links of the language chain, in precedence order.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct LocaleSources<'a> {
    /// `TESSERA_LANG`.
    pub tessera_lang: Option<&'a str>,
    /// The `language` preference.
    pub language: Option<&'a str>,
    /// The operating system's languages, most preferred first.
    pub system: &'a [String],
}

/// Environment links read once: `TESSERA_LANG` and the system language list.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct LocaleEnv {
    tessera_lang: Option<String>,
    system: Vec<String>,
}

/// The POSIX variables that name the system's languages, most preferred first.
const POSIX_LOCALE_VARS: [&str; 3] = ["LC_ALL", "LC_MESSAGES", "LANG"];

impl LocaleEnv {
    /// Links from explicit values, for callers that read nothing.
    pub fn new(tessera_lang: Option<&str>, system: &[&str]) -> Self {
        Self {
            tessera_lang: tessera_lang.map(str::to_owned),
            system: system.iter().map(|tag| (*tag).to_owned()).collect(),
        }
    }

    /// Links read through `get`: `TESSERA_LANG`, and the POSIX variables
    /// (`POSIX_LOCALE_VARS`) as the system list. A caller that knows the
    /// system's own list replaces it with [`LocaleEnv::with_system_languages`].
    pub fn from_vars(get: impl Fn(&str) -> Option<String>) -> Self {
        Self {
            tessera_lang: get("TESSERA_LANG"),
            system: POSIX_LOCALE_VARS.into_iter().filter_map(&get).collect(),
        }
    }

    /// Sets the system's languages, most preferred first.
    pub fn with_system_languages(mut self, tags: &[String]) -> Self {
        self.system = tags.to_vec();
        self
    }

    /// The raw `TESSERA_LANG` value, if set.
    pub fn tessera_lang(&self) -> Option<&str> {
        self.tessera_lang.as_deref()
    }

    /// The chain inputs, including the `language` preference.
    pub fn sources<'a>(&'a self, language: Option<&'a str>) -> LocaleSources<'a> {
        LocaleSources {
            tessera_lang: self.tessera_lang.as_deref(),
            language,
            system: &self.system,
        }
    }
}

/// Picks the locale from `TESSERA_LANG`, the `language` preference and the
/// operating system's languages.
///
/// Precedence: `TESSERA_LANG` > `language` > the first system language this
/// build ships > English. Regional variants negotiate against the catalogs.
/// An unsupported explicit `TESSERA_LANG` resolves to English.
///
/// The `language` link only answers with a shipped locale. `auto` (its
/// default) and a language this build does not ship pass the request on to
/// the environment instead of forcing English: the configuration keeps the
/// value and reports it, and the language follows the system. The function
/// is pure so the negotiation table is testable without touching the process
/// environment.
pub fn requested_locale_from(sources: LocaleSources<'_>) -> &'static str {
    let LocaleSources {
        tessera_lang,
        language,
        system,
    } = sources;
    tessera_lang
        .filter(|value| !is_auto(value) && !value.trim().is_empty())
        .map(normalize_locale)
        .or_else(|| language.and_then(shipped_locale_for))
        .or_else(|| system.iter().find_map(|tag| shipped_locale_for(tag)))
        .unwrap_or(FALLBACK_LOCALE)
}

/// The resolved startup language and, when present, the rejected override.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocaleChoice {
    /// The shipped locale to use.
    pub locale: &'static str,
    /// The raw `TESSERA_LANG` value when it named an unsupported language.
    pub rejected_override: Option<String>,
}

impl LocaleChoice {
    /// Builds a localizer for the chosen locale.
    pub fn localizer(&self) -> Localizer {
        Localizer::with_locale(self.locale)
    }
}

/// The `TESSERA_LANG` value that asks for a specific language: set, not blank
/// and not [`AUTO`]. Anything else counts as unset.
fn explicit_override(tessera_lang: Option<&str>) -> Option<&str> {
    tessera_lang.filter(|raw| !raw.trim().is_empty() && !is_auto(raw))
}

/// Maps a supported override onto a shipped locale, or `None` when rejected.
///
/// `C` and `POSIX` mean "unlocalized", which is English here; every other tag
/// goes through [`shipped_locale_for`], so a new catalog never needs a change.
fn override_locale(raw: &str) -> Option<&'static str> {
    let base = raw.split(['.', '@']).next().unwrap_or_default().trim();
    if base.eq_ignore_ascii_case("c") || base.eq_ignore_ascii_case("posix") {
        return Some(FALLBACK_LOCALE);
    }
    shipped_locale_for(raw)
}

/// Resolves the startup locale from the injected language sources.
///
/// A set, non-blank `tessera_lang` other than `auto` wins. An unsupported
/// value is rejected with an English fallback; it never silently falls
/// through to the environment, because the user asked for a specific
/// language. `auto` ([`is_auto`]) asks for none, so it counts as unset and
/// negotiation is delegated to [`requested_locale_from`].
pub fn resolve_locale(sources: LocaleSources<'_>) -> LocaleChoice {
    match explicit_override(sources.tessera_lang) {
        Some(raw) => match override_locale(raw) {
            Some(locale) => LocaleChoice {
                locale,
                rejected_override: None,
            },
            None => LocaleChoice {
                locale: FALLBACK_LOCALE,
                rejected_override: Some(raw.trim().to_owned()),
            },
        },
        None => LocaleChoice {
            locale: requested_locale_from(LocaleSources {
                tessera_lang: None,
                ..sources
            }),
            rejected_override: None,
        },
    }
}

/// The language the user chose for Tessera itself: an explicit `TESSERA_LANG`
/// (English when unsupported, as [`resolve_locale`] reports it), else the
/// `preference`; `None` when both are unset, so the system's languages stay
/// in force.
pub fn chosen_locale(
    tessera_lang: Option<&str>,
    preference: Option<&'static str>,
) -> Option<&'static str> {
    match explicit_override(tessera_lang) {
        Some(raw) => Some(override_locale(raw).unwrap_or(FALLBACK_LOCALE)),
        None => preference,
    }
}

/// The word that hands the language on to the next link of the chain: the
/// default of the `language` preference.
pub const AUTO: &str = "auto";

/// Whether `value` is [`AUTO`], in any case and with blanks around it.
///
/// `auto` means "not set" wherever the chain reads it: the `language`
/// preference passes the request on, and so does `TESSERA_LANG=auto`, instead
/// of being answered with English as a language this build does not ship.
pub fn is_auto(value: &str) -> bool {
    value.trim().eq_ignore_ascii_case(AUTO)
}

/// The shipped locale `tag` names, or `None` when this build ships no catalog
/// for its language.
///
/// The shipped locales are the catalog directories, and `fluent-langneg`
/// negotiates against them, so the answer follows whatever languages this
/// build ships: an exact match wins and a regional variant or script resolves
/// to the catalog of the same language (`es_MX` is `es`, `zh_SG` and `zh_Hans`
/// are `zh-CN`, `pt_PT` is `pt-BR`). Unlike [`requested_locale_from`] it
/// never falls back: `xx`, `C`, and `auto` answer `None`, which is how the
/// `language` preference tells a value it can honour from one it reports and
/// reads as `auto`.
pub fn shipped_locale_for(tag: &str) -> Option<&'static str> {
    negotiate(tag, &shipped_locales())
}

/// The locale of `available` that `tag` negotiates to, or `None` when `tag`
/// is malformed or names a language none of them carries.
fn negotiate(tag: &str, available: &[&'static str]) -> Option<&'static str> {
    let requested: NegotiationId = canonical_tag(tag).parse().ok()?;
    let identifiers: Vec<NegotiationId> = available
        .iter()
        .map(|locale| {
            locale
                .parse()
                .expect("shipped locale ids are valid language identifiers")
        })
        .collect();
    let best = negotiate_languages(
        &[requested],
        &identifiers,
        None,
        NegotiationStrategy::Lookup,
    )
    .into_iter()
    .next()?;
    let index = identifiers
        .iter()
        .position(|identifier| identifier == best)?;
    Some(available[index])
}

/// Collapses an arbitrary locale tag onto a shipped locale.
///
/// A language this build does not ship degrades to the fallback locale.
pub(super) fn normalize_locale(raw: &str) -> &'static str {
    shipped_locale_for(raw).unwrap_or(FALLBACK_LOCALE)
}

/// The canonical form of a locale tag: lowercase and `-` separated, without
/// the encoding or the modifier.
fn canonical_tag(raw: &str) -> String {
    raw.split(['.', '@'])
        .next()
        .unwrap_or_default()
        .trim()
        .replace('_', "-")
        .to_ascii_lowercase()
}

/// Parses a shipped locale id into a language identifier.
pub(super) fn language_identifier(locale: &str) -> LanguageIdentifier {
    locale
        .parse()
        .expect("shipped locale ids are valid language identifiers")
}

/// Negotiation against a fixed set of catalogs, so each rule is pinned
/// whichever catalogs this tree holds.
#[cfg(test)]
mod negotiation_tests {
    use super::negotiate;

    const SHIPPED: &[&str] = &[
        "de", "en", "es", "fr", "it", "ja", "ko", "pt-BR", "ru", "zh-CN",
    ];

    #[test]
    fn every_language_negotiates_from_its_posix_tags_and_regional_variants() {
        for (tag, locale) in [
            ("es_ES.UTF-8", "es"),
            ("es_MX", "es"),
            ("fr_FR.UTF-8", "fr"),
            ("fr_CA", "fr"),
            ("de_DE@euro", "de"),
            ("de_AT", "de"),
            ("it_IT.UTF-8", "it"),
            ("it_CH", "it"),
            ("ru_RU.UTF-8", "ru"),
            ("ru_UA", "ru"),
            ("zh_CN.UTF-8", "zh-CN"),
            ("zh_SG", "zh-CN"),
            ("zh_Hans", "zh-CN"),
            ("ja_JP.UTF-8", "ja"),
            ("ja", "ja"),
            ("ko_KR.UTF-8", "ko"),
            ("ko", "ko"),
            ("pt_PT", "pt-BR"),
            ("pt", "pt-BR"),
            ("en_GB", "en"),
        ] {
            assert_eq!(negotiate(tag, SHIPPED), Some(locale), "{tag}");
        }
    }

    #[test]
    fn a_language_without_a_catalog_negotiates_to_none() {
        for tag in ["xx_XX.UTF-8", "nl_NL", "C", "POSIX", "auto", "", ".UTF-8"] {
            assert_eq!(negotiate(tag, SHIPPED), None, "{tag}");
        }
    }
}
