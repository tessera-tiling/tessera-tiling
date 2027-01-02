// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita provider of the registry: the GTK runtime of
//! `tessera-ui-gtk-toolkit`, drawn with the libadwaita rows.

use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::ApplicationHandle;
use tessera_ui::provider::{
    DesktopToolkit, Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts,
    UiUnavailableReason, priority,
};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui_gtk_toolkit::peers::GtkFactory;
use tessera_ui_gtk_toolkit::preferences::{
    DialogHost, GtkLook, PageFrame, PlainLook, TreeRealizer, WindowChrome,
};
use tessera_ui_gtk_toolkit::{GtkRuntimeAdapter, on_display};

use crate::platform::color_scheme::SystemSource;
use crate::platform::loader::{Adw, LibraryLoader, ProcessTrust, SystemLoader};
use crate::platform::requirements;
use crate::platform::{library_path, probe_with};
use crate::preferences::chrome::AdwChrome;
use crate::preferences::{AdwDialogs, page};
use crate::runtime::start;

/// The libadwaita rows in the libadwaita chrome.
///
/// Pattern: Abstract Factory (concrete factory), §4.
#[derive(Clone, Debug)]
pub struct AdwLook {
    adw: Adw,
    locale: &'static str,
}

impl AdwLook {
    /// The look over the loaded `adw`, wording its own messages in `locale`.
    pub fn new(adw: Adw, locale: &'static str) -> Self {
        Self { adw, locale }
    }

    /// The loaded library the look draws with.
    pub fn adw(&self) -> Adw {
        self.adw.clone()
    }
}

impl GtkLook for AdwLook {
    /// The libadwaita page; the plain one where libadwaita does not initialize, as the realizer
    /// falls back to the GTK peers there.
    fn page(&self) -> Box<dyn PageFrame> {
        match self.adw.init() {
            Ok(()) => page(&self.adw),
            Err(reason) => {
                let localizer = Localizer::with_locale(self.locale);
                eprintln!(
                    "{}",
                    configured_text(
                        &localizer,
                        "log-ui-provider-adwaita-left-out",
                        &reason.text(&localizer),
                    )
                );
                PlainLook.page()
            }
        }
    }
    fn dialogs(&self) -> Rc<dyn DialogHost> {
        if self.adw.init().is_ok() {
            Rc::new(AdwDialogs {
                adw: self.adw.clone(),
            })
        } else {
            PlainLook.dialogs()
        }
    }
    /// The libadwaita frame.
    fn chrome(&self) -> Rc<dyn WindowChrome> {
        Rc::new(AdwChrome::new(self.adw.clone()))
    }
    fn dress(
        &self,
        window: &gtk4::ApplicationWindow,
        drawn: &tessera_ui::toolkit::drawn::DrawnValues,
    ) {
        if self.adw.init().is_ok() {
            crate::preferences::chrome::dress(&self.adw, window, drawn);
        } else {
            PlainLook.dress(window, drawn);
        }
    }
    /// The libadwaita header names the open section, so the page draws no title of its own.
    fn draws_page_title(&self) -> bool {
        false
    }
    /// The Areas page in libadwaita peers; the factory falls back to the GTK ones where the
    /// library fails to initialize.
    fn realizer(
        &self,
        app: &gtk4::Application,
        localizer: Rc<Localizer>,
        sink: tessera_ui::toolkit::event::EventSink,
    ) -> Box<dyn TreeRealizer> {
        match crate::peers::AdwFactory::new(
            self.adw.clone(),
            app,
            Rc::clone(&localizer),
            Rc::clone(&sink),
        ) {
            Ok(factory) => Box::new(Realizer::new(factory)),
            Err(_) => Box::new(Realizer::new(GtkFactory::new(app, localizer, sink))),
        }
    }
}

/// Computes the library path to use, ignoring environment overrides if the process is elevated
/// or if the path is relative.
#[must_use]
pub fn session_library_from(variable: Option<&str>, trust: &ProcessTrust<'_>) -> String {
    let variable = variable
        .map(str::trim)
        .filter(|path| !path.is_empty())
        .filter(|path| std::path::Path::new(path).is_absolute())
        .filter(|_| !trust.elevated);
    library_path(variable).to_owned()
}

/// The library this session names: the caller-owned override in the session facts
/// (unless elevated) or the default soname.
fn session_path(facts: &UiSessionFacts<'_>) -> String {
    session_library_from(facts.adwaita_library, &facts.trust)
}

/// The catalog message `id` with the failure `reason`, in the language of `localizer`.
pub(crate) fn configured_text(localizer: &Localizer, id: &str, reason: &str) -> String {
    worded(localizer, id, &[("reason", reason)])
}

/// The libadwaita look of this session, once the library passes the probe; `library` is the
/// caller-owned override (`TESSERA_LIBADWAITA_PATH`) and `trust` the privilege of the process.
///
/// # Errors
///
/// Errors name the reason the library could not be used, in the configured language.
pub fn look(
    locale: &'static str,
    library: Option<&str>,
    trust: &ProcessTrust<'_>,
) -> Result<AdwLook, UiUnavailableReason> {
    let path = session_library_from(library, trust);
    match probe_with(&SystemLoader, &path, trust, &requirements::ADW_CONTRACT) {
        UiProbe::Available => Adw::open(&path, trust)
            .map(|adw| AdwLook::new(adw, locale))
            .map_err(UiUnavailableReason::from),
        UiProbe::Unavailable { reason } => Err(reason),
    }
}

/// libadwaita over GTK 4: the GNOME look, loaded at run time.
///
/// The probe loads the library (or the caller-owned override in the session facts)
/// and checks its version and contract; nothing is linked, so a binary with
/// this provider starts where libadwaita is missing and the registry moves on
/// to GTK.
///
/// Pattern: Strategy (one provider of the registry), Abstract Factory and
/// Factory Method through [`UiProviderFactory`], §4; Protected Variations
/// (the injected [`LibraryLoader`]).
#[derive(Clone, Copy)]
pub struct AdwProvider {
    loader: &'static (dyn LibraryLoader + Sync),
}

impl AdwProvider {
    /// The provider that loads through the system's dynamic loader.
    pub const SYSTEM: Self = Self::with_loader(&SystemLoader);

    /// The provider that loads through `loader`.
    pub const fn with_loader(loader: &'static (dyn LibraryLoader + Sync)) -> Self {
        Self { loader }
    }
}

impl std::fmt::Debug for AdwProvider {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("AdwProvider")
            .finish_non_exhaustive()
    }
}

impl UiProviderFactory for AdwProvider {
    fn id(&self) -> UiProviderId {
        UiProviderId::ADWAITA
    }
    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Linux]
    }
    fn priority(&self) -> u8 {
        priority::ADWAITA
    }
    fn preferred_desktop_toolkit(&self) -> Option<DesktopToolkit> {
        Some(DesktopToolkit::Adwaita)
    }
    /// A display and a usable library; desktop ranking belongs to the registry.
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        on_display(facts, || {
            let path = session_path(facts);
            probe_with(
                self.loader,
                &path,
                &facts.trust,
                &requirements::ADW_CONTRACT,
            )
        })
    }
    /// The GTK runtime with [`AdwLook`]; libadwaita initializes in
    /// `startup`, with the colour scheme of the session.
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        let adw =
            Adw::open(&session_path(facts), &facts.trust).map_err(UiUnavailableReason::from)?;
        let locale = Localizer::with_locale(facts.locale).locale();
        let scheme = facts.scheme;
        let runtime = GtkRuntimeAdapter::new(Rc::new(AdwLook::new(adw.clone(), locale)));
        runtime.connect_startup_fallible(move || {
            start(&adw, scheme, &SystemSource(locale)).map_err(|reason| {
                let localizer = Localizer::with_locale(locale);
                InitFailed(worded(
                    &localizer,
                    "error-ui-adwaita-init-failed",
                    &[("reason", reason.text(&localizer).as_str())],
                ))
            })
        });
        Ok(ApplicationHandle::from_runtime_with_clipboard(runtime))
    }
    fn toolkit(&self) -> Option<String> {
        // The registry asks without session facts, so this names the default soname a
        // process without the root's privilege value would load; a caller-owned override
        // travels in the session facts of `probe` and `open`, never the environment.
        let trust = ProcessTrust::FAIL_CLOSED;
        crate::platform::toolkit_with(self.loader, &session_library_from(None, &trust), &trust)
    }
}

/// The worded failure of libadwaita's startup, shown on stderr.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct InitFailed(String);

/// The catalog message `id` with the Fluent `args`, in `localizer`'s language.
fn worded(localizer: &Localizer, id: &str, args: &[(&str, &str)]) -> String {
    localizer.text_with(id, &args.iter().copied().collect())
}

#[cfg(test)]
mod tests;
