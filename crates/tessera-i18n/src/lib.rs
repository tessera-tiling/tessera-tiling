// SPDX-License-Identifier: GPL-3.0-or-later
//! Fluent message catalogs and locale negotiation for Tessera.
//!
//! This crate owns the embedded `i18n/<lang>/tessera.ftl` catalogs and the
//! locale rules recorded in `AGENTS.md` (*Internationalization*). It
//! stays protocol neutral: no GTK, X11, YAML, or transport dependency, and no
//! mutable state beyond the list of shipped locale ids, built once, the shared
//! immutable catalog of each shipped locale, loaded once on first lookup, the
//! extension catalogs registered once ([`register_bundles`]), and a per-thread
//! count of catalog loads ([`catalog_loads_on_this_thread`]).
//!
//! The catalog tree is the source of truth for the shipped locales: adding a
//! language is a matter of adding its catalog directory, never a Rust change.
//! [`shipped_locales`] derives the list from the catalogs, and
//! [`requested_locale_from`] negotiates against it. The directory name is the
//! locale id in its canonical form (`en`, `pt-BR`).
//!
//! [`Localizer`] is cheap to build, so callers create one per rendering
//! context instead of reaching for a process-wide singleton. Tests build
//! localizers with [`Localizer::with_locale`] and never touch the environment.
//!
//! Message ids are lowercase and hyphen-separated by area
//! (`error-layout-empty-area`, `ui-*`, `hud-*`) because Fluent identifiers
//! cannot contain dots. Lookups use those ids verbatim.
//!
//! [`Message`] is the typed id. It keeps an id only when the id follows that
//! rule and the shipped catalogs define it, so the code cannot name a string
//! the user would read as a raw id.
//!
//! [`layout_error_id`] maps every [`tessera_core::layout::LayoutError`] variant
//! to its stable id, and [`Localizer::text`] resolves that id. The dependency
//! runs i18n → core only: `tessera-core` keeps producing typed errors and never
//! depends on this crate.

#![cfg_attr(not(test), deny(clippy::disallowed_methods))]
#![forbid(unsafe_code)]

use std::borrow::Cow;
use std::cell::Cell;
use std::sync::{LazyLock, OnceLock};

pub use fluent::{FluentArgs, FluentBundle, FluentResource, FluentValue, fluent_args};
use i18n_embed::{
    I18nAssets, LanguageLoader, fluent::FluentLanguageLoader, unic_langid::LanguageIdentifier,
};
use rust_embed::RustEmbed;

mod bundle;
pub mod manifest;
mod message;
mod negotiation;
pub use bundle::{
    CatalogBundle, CatalogError, check_bundles, register_bundles, registered_bundles,
};
pub use manifest::{catalog_ids, message_ids};
pub use message::{Message, MessageIdError, layout_error_id};
pub use negotiation::{
    AUTO, LocaleChoice, LocaleEnv, LocaleSources, chosen_locale, is_auto, requested_locale_from,
    resolve_locale, shipped_locale_for,
};
use negotiation::{language_identifier, normalize_locale};

/// Modifier configuration names in editor order, paired with their catalog IDs.
pub const BASE_KEYS: [(&str, Message); 4] = {
    use tessera_core::actions::keys::BaseModifier;
    [
        (BaseModifier::Control.name(), ids::UI_KEY_CTRL),
        (BaseModifier::Alt.name(), ids::UI_KEY_ALT),
        (BaseModifier::Shift.name(), ids::UI_KEY_SHIFT),
        (BaseModifier::Super.name(), ids::UI_KEY_SUPER),
    ]
};

/// Fluent domain; it must match the catalog file name `tessera.ftl`.
const DOMAIN: &str = "tessera";

/// The catalog file every locale directory holds.
const CATALOG_FILE: &str = "tessera.ftl";

/// Fallback locale, used when negotiation finds nothing better.
pub const FALLBACK_LOCALE: &str = "en";

/// Catalog message ID for a plugin entry function that returns no header.
pub const UI_PLUGIN_ENTRY_NO_HEADER: &str = "error-ui-provider-plugin-entry-no-header";
/// Catalog message ID for an unaligned plugin header.
pub const UI_PLUGIN_ENTRY_UNALIGNED_HEADER: &str =
    "error-ui-provider-plugin-entry-unaligned-header";
/// Catalog message ID for a plugin entry function that returns invalid factories.
pub const UI_PLUGIN_ENTRY_INVALID_FACTORIES: &str =
    "error-ui-provider-plugin-entry-invalid-factories";
/// Catalog message ID for a QML load that found no running engine.
pub const UI_QT_QML_ENGINE_NOT_RUNNING: &str = "error-ui-qt-qml-engine-not-running";

/// The embedded Fluent catalogs, laid out as `i18n/<lang>/tessera.ftl`.
#[derive(RustEmbed)]
#[folder = "i18n/"]
struct Localizations;

/// The locales the embedded catalog tree holds.
fn embedded_locales() -> Vec<String> {
    Localizations::iter()
        .filter_map(|path| {
            let (locale, file) = path.as_ref().split_once('/')?;
            (file == CATALOG_FILE).then(|| locale.to_owned())
        })
        .collect()
}

/// The locales this crate ships, derived from the catalog tree.
///
/// The list is derived, never written down: shipping a new language is a
/// matter of adding its catalog directory. The ids are sorted, so the first
/// id of a language is the one a regional variant resolves to.
pub fn shipped_locales() -> Vec<&'static str> {
    SHIPPED.clone()
}

/// The shipped locale ids, sorted, built on first use.
///
/// Each distinct id is leaked once, so the leak is bounded by the number of
/// catalog directories and stays tiny.
static SHIPPED: LazyLock<Vec<&'static str>> = LazyLock::new(|| {
    embedded_locales()
        .into_iter()
        .filter(|locale| is_language_id(locale))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|locale| &*Box::leak(locale.into_boxed_str()))
        .collect()
});

/// Whether `locale` is a language identifier the Fluent loader accepts.
fn is_language_id(locale: &str) -> bool {
    locale.parse::<LanguageIdentifier>().is_ok()
}

/// The catalog sources: the catalogs embedded in the binary.
#[derive(Debug, Default)]
struct CatalogAssets;

impl I18nAssets for CatalogAssets {
    fn get_files(&self, file_path: &str) -> Vec<Cow<'_, [u8]>> {
        Localizations::get(file_path)
            .map(|file| vec![file.data])
            .unwrap_or_default()
    }

    fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
        Box::new(Localizations::iter().map(|name| name.to_string()))
    }
}

/// The deferred [`FluentLanguageLoader`] build for test-only custom assets.
#[cfg(test)]
type LoaderInit = Box<dyn FnOnce() -> FluentLanguageLoader + Send>;

/// One lazily built loader per shipped locale, indexed by its position in [`SHIPPED`].
struct CatalogCache {
    slots: LazyLock<Box<[OnceLock<FluentLanguageLoader>]>>,
}

impl CatalogCache {
    const fn new() -> Self {
        Self {
            slots: LazyLock::new(|| (0..SHIPPED.len()).map(|_| OnceLock::new()).collect()),
        }
    }

    fn get_or_load(
        &self,
        slot: usize,
        locale: &'static str,
        bundles: &[CatalogBundle],
    ) -> &FluentLanguageLoader {
        self.slots[slot].get_or_init(|| build_loader(&CatalogAssets, locale, bundles))
    }
}

/// Shared embedded catalogs used before any extension bundle is registered.
static CORE_CATALOGS: CatalogCache = CatalogCache::new();

/// Shared embedded catalogs with registered extension bundles merged in.
static EXTENDED_CATALOGS: CatalogCache = CatalogCache::new();

/// Builds and configures one [`FluentLanguageLoader`] for `locale` over `assets`.
fn build_loader<A: I18nAssets>(
    assets: &A,
    locale: &'static str,
    bundles: &[CatalogBundle],
) -> FluentLanguageLoader {
    let loader = FluentLanguageLoader::new(DOMAIN, language_identifier(FALLBACK_LOCALE));
    LOADS.set(LOADS.get() + 1);

    // `load_languages` also loads the fallback language, so a key missing
    // from a translation still resolves through English. A broken embedded
    // catalog must not take the UI down: the loader stays empty and every
    // lookup falls back to the key itself.
    let loaded = loader.load_languages(assets, &[language_identifier(locale)]);
    debug_assert!(
        loaded.is_ok(),
        "embedded catalogs must load for locale {locale}"
    );
    // No shipped locale is right-to-left, so the U+2068/U+2069 isolates
    // protect nothing, yet native labels (AppKit) draw them as stray glyphs.
    loader.set_use_isolating(false);
    // The extension catalogs join each language's bundle; registration already
    // refused any id they share with the core catalogs.
    if !bundles.is_empty() {
        loader.with_bundles_mut(|bundle| {
            let Some(language) = bundle.locales.first().map(ToString::to_string) else {
                return;
            };
            for extra in bundles {
                if let Some(source) = (extra.source)(&language)
                    && let Ok(resource) = FluentResource::try_new(source.to_owned())
                {
                    bundle.add_resource_overriding(std::sync::Arc::new(resource));
                }
            }
        });
    }
    // `NUMBER($n, type: "ordinal")` in a catalog (1st, 2nd) is a builtin a bundle
    // does not carry until it is asked for; without it the selector never matches.
    loader.with_bundles_mut(|bundle| {
        bundle
            .add_builtins()
            .expect("a fresh bundle has no function to clash with the builtins");
    });
    loader
}

thread_local! {
    /// Catalog loads run on this thread; see [`catalog_loads_on_this_thread`].
    static LOADS: Cell<usize> = const { Cell::new(0) };
}

/// How many times this thread loaded a language catalog.
///
/// Each shipped language loads lazily on its first lookup and is shared by
/// every [`Localizer`] of that language, so repeated lookups and additional
/// localizers add no further loads.
pub fn catalog_loads_on_this_thread() -> usize {
    LOADS.get()
}

/// The way text and controls run in a locale.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TextDirection {
    /// Left to right.
    Ltr,
    /// Right to left.
    Rtl,
}

/// Resolves Tessera's user-facing messages for one locale.
#[derive(Debug)]
pub struct Localizer {
    locale: &'static str,
    slot: usize,
    #[cfg(test)]
    custom: Option<LazyLock<FluentLanguageLoader, LoaderInit>>,
    direction: Option<TextDirection>,
}

impl Localizer {
    /// Builds a localizer for `tag` after normalizing it to a shipped locale.
    ///
    /// The normalization is a lookup in the shipped locales: a tag this build
    /// does not ship degrades to the fallback locale, so an unsupported or
    /// malformed tag never fails.
    pub fn with_locale(tag: &str) -> Self {
        Self::load(normalize_locale(tag))
    }

    /// Binds an already normalized, shipped locale.
    ///
    /// The catalogs load on the first message lookup, not at construction.
    fn load(locale: &'static str) -> Self {
        let slot = SHIPPED
            .binary_search(&locale)
            .expect("normalized locale is shipped");
        Self {
            locale,
            slot,
            #[cfg(test)]
            custom: None,
            direction: None,
        }
    }

    /// Binds `locale` over custom `assets` laid out by a test.
    #[cfg(test)]
    fn load_from<A: I18nAssets + Send + 'static>(assets: A, locale: &'static str) -> Self {
        let loader = LazyLock::new(Box::new(move || {
            build_loader(&assets, locale, bundle::registered_bundles())
        }) as LoaderInit);

        Self {
            locale,
            slot: 0,
            custom: Some(loader),
            direction: None,
        }
    }

    /// Returns the shared catalog loader for this localizer's locale, loading it once on first use.
    fn loader(&self) -> &FluentLanguageLoader {
        #[cfg(test)]
        if let Some(loader) = &self.custom {
            return loader;
        }
        match bundle::registered_bundles() {
            [] => CORE_CATALOGS.get_or_load(self.slot, self.locale, &[]),
            bundles => EXTENDED_CATALOGS.get_or_load(self.slot, self.locale, bundles),
        }
    }
    /// The same texts in `direction`: no shipped locale runs right to left, so a live test of a
    /// mirrored surface asks for it here.
    #[doc(hidden)]
    #[must_use]
    pub fn with_text_direction(mut self, direction: TextDirection) -> Self {
        self.direction = Some(direction);
        self
    }

    /// The direction [`Self::with_text_direction`] asked for. A localizer rebuilt from
    /// [`Self::locale`] has to be given it again.
    #[doc(hidden)]
    pub const fn direction_override(&self) -> Option<TextDirection> {
        self.direction
    }

    /// The normalized locale in use, always one of [`shipped_locales`].
    pub fn locale(&self) -> &'static str {
        self.locale
    }

    /// The way text and controls run in the locale in use, read from the locale's own catalog
    /// (`language-direction`), so a new catalog directory declares it without a code change. A
    /// catalog that declares nothing, or anything but `rtl`, reads as left to right.
    pub fn text_direction(&self) -> TextDirection {
        if let Some(direction) = self.direction {
            return direction;
        }
        match self.text(ids::LANGUAGE_DIRECTION.as_str()).as_str() {
            "rtl" => TextDirection::Rtl,
            _ => TextDirection::Ltr,
        }
    }

    /// Returns the localized text for the hyphen-separated message id `key`.
    ///
    /// A key missing from every loaded catalog returns `key` itself, which
    /// keeps a missing translation visible instead of panicking or printing an
    /// English sentence the translator never approved.
    ///
    /// A message with variables needs [`Localizer::text_with`]; asking for it
    /// here is a caller bug, which debug builds (and so every test) turn into a
    /// panic instead of the resolver error a release build only logs.
    pub fn text(&self, key: impl AsRef<str>) -> String {
        let key = key.as_ref();
        let loader = self.loader();
        if loader.has(key) {
            debug_assert!(
                Self::formats_without_args(loader, key),
                "message `{key}` needs arguments: format it with `text_with`"
            );
            loader.get(key)
        } else {
            key.to_owned()
        }
    }

    /// Whether `key` formats without a Fluent resolver error when no
    /// arguments are given.
    fn formats_without_args(loader: &FluentLanguageLoader, key: &str) -> bool {
        loader
            .with_fluent_message_and_bundle(key, |message, bundle| {
                let mut errors = Vec::new();
                if let Some(pattern) = message.value() {
                    bundle.format_pattern(pattern, None, &mut errors);
                }
                errors.is_empty()
            })
            .unwrap_or(true)
    }

    /// Returns the localized text for `key`, formatted with Fluent `args`.
    ///
    /// Behaves like [`Localizer::text`] for a missing key, returning `key`
    /// itself.
    pub fn text_with<'a>(&self, key: impl AsRef<str>, args: &FluentArgs<'a>) -> String {
        let key = key.as_ref();
        let loader = self.loader();
        if loader.has(key) {
            loader.get_args_fluent(key, Some(args))
        } else {
            key.to_owned()
        }
    }

    /// [`Localizer::text_with`] for named string arguments given as pairs, the
    /// form a diagnostic carries them in.
    pub fn text_with_pairs(
        &self,
        key: impl AsRef<str>,
        pairs: &[(&'static str, String)],
    ) -> String {
        let mut args = FluentArgs::new();
        for (name, value) in pairs {
            args.set(*name, value.as_str());
        }
        self.text_with(key, &args)
    }
}

/// The areas a message id may start with, one for each kind of user-facing text.
const MESSAGE_ID_AREAS: [&str; 6] = ["error-", "ui-", "hud-", "log-", "cli-", "language-"];

/// Typed identifiers generated from the reference catalog.
pub mod ids {
    include!(concat!(env!("OUT_DIR"), "/ids.rs"));
}

/// The autonym of `locale`: the name of the language in that language, read
/// from the locale's own catalog (`language-name`), such as "English" or
/// "Português (Brasil)".
///
/// The language selector lists the shipped locales by these names, so a new
/// catalog directory names itself without a code change. `locale` is
/// normalized like every other entry point. Each catalog is read once per
/// process: the selector asks again on every render.
pub fn language_name(locale: &str) -> String {
    let locale = normalize_locale(locale);
    LANGUAGE_NAMES
        .get(locale)
        .cloned()
        .unwrap_or_else(|| Localizer::with_locale(locale).text("language-name"))
}

static LANGUAGE_NAMES: LazyLock<std::collections::HashMap<&'static str, String>> =
    LazyLock::new(|| {
        shipped_locales()
            .into_iter()
            .map(|locale| (locale, Localizer::with_locale(locale).text("language-name")))
            .collect()
    });

/// Localized display name for a 1-based XFCE workspace number.
pub fn workspace_name(localizer: &Localizer, number: u32) -> String {
    let mut args = FluentArgs::new();
    args.set("number", number);
    localizer.text_with("ui-workspace-name", &args)
}

#[cfg(test)]
mod embed_tests {
    use super::*;

    /// The catalogs are compiled into the binary in every build, so a
    /// binary whose source tree is gone still has them: the embedded bytes
    /// are borrowed from the binary, never read from disk.
    #[test]
    fn every_shipped_catalog_is_compiled_into_the_binary() {
        for locale in shipped_locales() {
            let file = Localizations::get(&format!("{locale}/{CATALOG_FILE}"))
                .unwrap_or_else(|| panic!("{locale} catalog is missing"));
            assert!(
                matches!(file.data, Cow::Borrowed(_)),
                "{locale} catalog was read from disk, not embedded"
            );
        }
    }
}

/// Ensures no duplicated message IDs and full key parity across the shipped catalogs.
#[cfg(test)]
mod catalog_parity_tests {
    use std::collections::HashSet;

    use crate::manifest::catalog_source;

    /// Message ids in file order, duplicates kept, read from the Fluent AST so
    /// attributes and continuation lines containing `=` are not taken for ids.
    fn message_keys(source: &str) -> Vec<String> {
        let resource = fluent_syntax::parser::parse(source).expect("valid Fluent catalog");
        resource
            .body
            .into_iter()
            .filter_map(|entry| match entry {
                fluent_syntax::ast::Entry::Message(message) => Some(message.id.name.to_owned()),
                _ => None,
            })
            .collect()
    }

    fn parse_catalog_keys(catalog_name: &str) -> Vec<String> {
        let source = catalog_source(catalog_name)
            .unwrap_or_else(|| panic!("{catalog_name} catalog is missing"));
        message_keys(source)
    }

    #[test]
    fn attributes_and_continuation_lines_with_equals_are_not_message_ids() {
        let source = "first = One\n    .label = Label\nsecond =\n    a = b\n    c = d\n-term = T\nfirst2 = Two\n";
        assert_eq!(message_keys(source), ["first", "second", "first2"]);
    }

    #[test]
    fn every_shipped_catalog_has_no_duplicate_keys_and_the_key_set_of_en() {
        let en_keys: HashSet<String> = parse_catalog_keys("en").into_iter().collect();
        for locale in crate::shipped_locales() {
            let mut seen = HashSet::new();
            for key in parse_catalog_keys(locale) {
                assert!(
                    seen.insert(key.clone()),
                    "{locale} catalog contains duplicate message ID: {key}"
                );
            }
            assert_eq!(
                seen, en_keys,
                "{locale} and en catalogs must define the exact same set of message IDs"
            );
        }
    }
}

#[cfg(test)]
mod direction_tests {
    use super::*;

    /// A catalog tree as a new language directory would ship it: each locale declares its own
    /// direction, and the fallback keeps English.
    struct Fixture {
        ar: &'static str,
        en: &'static str,
    }

    impl I18nAssets for Fixture {
        fn get_files(&self, file_path: &str) -> Vec<Cow<'_, [u8]>> {
            match file_path {
                "ar/tessera.ftl" => vec![Cow::Borrowed(self.ar.as_bytes())],
                "en/tessera.ftl" => vec![Cow::Borrowed(self.en.as_bytes())],
                _ => Vec::new(),
            }
        }

        fn filenames_iter(&self) -> Box<dyn Iterator<Item = String> + '_> {
            Box::new(["ar/tessera.ftl".to_owned(), "en/tessera.ftl".to_owned()].into_iter())
        }
    }

    /// A catalog directory that declares a right-to-left language.
    const RTL: Fixture = Fixture {
        ar: "language-name = العربية\nlanguage-direction = rtl\n",
        en: "language-name = English\nlanguage-direction = ltr\n",
    };

    /// A catalog directory that declares no direction at all.
    const UNDECLARED: Fixture = Fixture {
        ar: "language-name = العربية\n",
        en: "language-name = English\n",
    };

    #[test]
    fn every_shipped_locale_runs_left_to_right() {
        for locale in shipped_locales() {
            assert_eq!(
                Localizer::with_locale(locale).text_direction(),
                TextDirection::Ltr,
                "{locale}"
            );
        }
    }

    #[test]
    fn a_catalog_that_declares_right_to_left_runs_right_to_left() {
        assert_eq!(
            Localizer::load_from(RTL, "ar").text_direction(),
            TextDirection::Rtl
        );
    }

    #[test]
    fn a_catalog_that_declares_no_direction_runs_left_to_right() {
        assert_eq!(
            Localizer::load_from(UNDECLARED, "ar").text_direction(),
            TextDirection::Ltr
        );
    }
}
