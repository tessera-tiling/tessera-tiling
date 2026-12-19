// SPDX-License-Identifier: GPL-3.0-or-later
//! The language of the process: before the configuration is read, from the
//! environment alone; after it, with the `language` preference.
//!
//! Negotiation lives in `tessera-i18n`; this module only reads the process
//! environment (through `platform`) and the configuration, and hands both to it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex, PoisonError};

use tessera_i18n::{LocaleChoice, LocaleSources, Localizer, resolve_locale};
/// Resolves the startup locale from the process environment.
pub fn resolve_locale_from_env() -> LocaleChoice {
    resolve_locale(crate::platform::locale_env().sources(None))
}

/// The language the process speaks, as one value the entry owns and hands to whatever
/// must word a message away from the interface: the panic hook, the fatal lines, the
/// failure dialog.
///
/// It is an instance, not a static, and cheap to clone: every clone reads the same
/// language, from any thread. It starts unset, so the environment answers (as before the
/// configuration is read); [`Self::follow_switches`] then keeps it equal to the language
/// the controller puts in force, at startup and at every runtime switch.
#[derive(Clone, Debug, Default)]
pub struct ProcessLanguage(Arc<Mutex<Option<&'static str>>>);

impl ProcessLanguage {
    /// The language in force, or `None` while the environment is the only source.
    pub fn get(&self) -> Option<&'static str> {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The localizer for [`Self::get`], else the environment's.
    pub fn localizer(&self) -> Localizer {
        localizer_for(self.get())
    }

    /// Makes this value follow every language switch of the calling thread. The UI main
    /// thread is the one that switches, so the entry calls this there, once, before the
    /// configuration is applied.
    pub fn follow_switches(&self) {
        let language = self.clone();
        connect_language_changed(move |localizer| {
            *language.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(localizer.locale());
        });
    }
}

/// Returns `false` once its owner is gone, so the next switch drops it.
type LanguageListener = Rc<dyn Fn(&Localizer) -> bool>;

thread_local! {
    /// Listeners of the UI main thread, the only thread that switches languages.
    static LANGUAGE_LISTENERS: RefCell<Vec<LanguageListener>> = const { RefCell::new(Vec::new()) };
}

/// Registers `listener` to run after every runtime language switch on the calling thread.
pub fn connect_language_changed(listener: impl Fn(&Localizer) + 'static) {
    LANGUAGE_LISTENERS.with(|listeners| {
        listeners.borrow_mut().push(Rc::new(move |localizer| {
            listener(localizer);
            true
        }));
    });
}

/// Like [`connect_language_changed`], but holds `owner` only weakly: once the last
/// strong reference to `owner` is dropped, the next switch prunes the listener.
pub fn connect_language_changed_while<T: 'static>(
    owner: &Rc<T>,
    listener: impl Fn(&T, &Localizer) + 'static,
) {
    let owner = Rc::downgrade(owner);
    LANGUAGE_LISTENERS.with(|listeners| {
        listeners.borrow_mut().push(Rc::new(move |localizer| {
            owner.upgrade().is_some_and(|owner| {
                listener(&owner, localizer);
                true
            })
        }));
    });
}

/// Switches the UI language on the calling thread and returns its [`Localizer`].
///
/// A tag this build does not ship degrades to English, like every other locale
/// entry point; every listener on this thread is told.
pub fn switch_language(tag: &str) -> Localizer {
    let localizer = Localizer::with_locale(tag);
    // Cloned out first: a listener may register another listener.
    let listeners: Vec<LanguageListener> =
        LANGUAGE_LISTENERS.with(|listeners| listeners.borrow().clone());
    let dead: Vec<&LanguageListener> = listeners
        .iter()
        .filter(|listener| !listener(&localizer))
        .collect();
    if !dead.is_empty() {
        LANGUAGE_LISTENERS.with(|all| {
            all.borrow_mut()
                .retain(|listener| !dead.iter().any(|gone| Rc::ptr_eq(listener, gone)));
        });
    }
    localizer
}

/// The localizer for an explicit `active` language, else the environment's.
pub(crate) fn localizer_for(active: Option<&'static str>) -> Localizer {
    localizer_for_sources(active, crate::platform::locale_env().sources(None))
}

/// [`localizer_for`] with the fallback sources injected, so tests need no
/// process environment.
fn localizer_for_sources(
    active: Option<&'static str>,
    sources: LocaleSources<'_>,
) -> tessera_i18n::Localizer {
    match active {
        Some(locale) => tessera_i18n::Localizer::with_locale(locale),
        None => resolve_locale(sources).localizer(),
    }
}

/// The language of the controller once its configuration is read:
/// `TESSERA_LANG`, then the `language` preference, then the system's languages.
///
/// Blank links are skipped and an unknown preference passes on to the next
/// link; `en` applies only when no link answers or `TESSERA_LANG` itself is
/// unsupported. `--help`, `--version` and any error before the configuration
/// is read answer from the environment alone ([`resolve_locale_from_env`]).
pub fn configured_locale(
    config: &tessera_config::AppConfig,
    links: &tessera_i18n::LocaleEnv,
) -> &'static str {
    tessera_i18n::requested_locale_from(links.sources(config.language().locale()))
}

/// The language the user chose for Tessera itself: `TESSERA_LANG`, then the
/// `language` preference, as [`configured_locale`] ranks them; `None` when both
/// are `auto` or unset, so the system's languages stay in force.
pub fn chosen_locale(
    config: &tessera_config::AppConfig,
    links: &tessera_i18n::LocaleEnv,
) -> Option<&'static str> {
    tessera_i18n::chosen_locale(links.tessera_lang(), config.language().locale())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_i18n::LocaleEnv;

    #[test]
    fn explicit_active_language_wins_over_environment() {
        assert_eq!(localizer_for(Some("pt-BR")).locale(), "pt-BR");
        assert_eq!(localizer_for(Some("en")).locale(), "en");
    }

    #[test]
    fn no_active_language_falls_back_to_sources() {
        let sources = LocaleSources {
            system: &["pt_BR.UTF-8".to_owned()],
            ..LocaleSources::default()
        };
        assert_eq!(localizer_for_sources(None, sources).locale(), "pt-BR");
        assert_eq!(localizer_for_sources(Some("en"), sources).locale(), "en");
    }

    /// A handle is an instance the entry owns: it follows the switches it listens to, every
    /// clone and thread reads the same language, and another handle is not affected.
    #[test]
    fn a_process_language_follows_the_runtime_switches_it_listens_to() {
        let followed = ProcessLanguage::default();
        let apart = ProcessLanguage::default();
        followed.follow_switches();
        assert_eq!(followed.get(), None);

        assert_eq!(switch_language("pt-BR").locale(), "pt-BR");
        assert_eq!(followed.get(), Some("pt-BR"));
        assert_eq!(followed.localizer().locale(), "pt-BR");
        assert_eq!(
            apart.get(),
            None,
            "a handle that does not listen is untouched"
        );
        let read_elsewhere = std::thread::scope(|scope| {
            let clone = followed.clone();
            scope.spawn(move || clone.get()).join().unwrap()
        });
        assert_eq!(read_elsewhere, Some("pt-BR"));

        assert_eq!(switch_language("en").locale(), "en");
        assert_eq!(followed.get(), Some("en"));
    }

    fn env(variables: &[(&str, &str)]) -> LocaleEnv {
        LocaleEnv::from_vars(|name| {
            variables
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| (*value).to_owned())
        })
    }

    fn configured(language: &str) -> tessera_config::AppConfig {
        let mut config = tessera_config::AppConfig::default();
        let mut preferences = config.preferences().unwrap();
        preferences.language = language.to_owned();
        config.set_preferences(&preferences).unwrap();
        config
    }

    /// Only an explicit choice counts; the POSIX variables never do.
    #[test]
    fn the_chosen_locale_is_tessera_lang_then_the_preference() {
        let cases = [
            ("pt-BR", &[("LANG", "ja_JP.UTF-8")][..], Some("pt-BR")),
            (
                "auto",
                &[("TESSERA_LANG", "zh_CN.UTF-8")][..],
                Some("zh-CN"),
            ),
            ("pt-BR", &[("TESSERA_LANG", "de")][..], Some("de")),
            ("pt-BR", &[("TESSERA_LANG", "auto")][..], Some("pt-BR")),
            ("auto", &[("TESSERA_LANG", "xx")][..], Some("en")),
            (
                "auto",
                &[("TESSERA_LANG", " "), ("LANG", "ja_JP.UTF-8")][..],
                None,
            ),
            ("auto", &[("LC_ALL", "fr_FR.UTF-8")][..], None),
        ];
        for (language, variables, chosen) in cases {
            assert_eq!(
                chosen_locale(&configured(language), &env(variables)),
                chosen,
                "language: {language}, env: {variables:?}"
            );
        }
    }
}
