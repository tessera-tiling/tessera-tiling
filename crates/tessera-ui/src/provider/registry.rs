// SPDX-License-Identifier: GPL-3.0-or-later
//! The compiled-in UI providers, and the selection among them.

use super::{
    DesktopToolkit, Platform, UiChoice, UiError, UiFallback, UiProbe, UiProviderFactory,
    UiProviderId, UiSelection, UiSessionFacts, UiUnavailableReason,
};

/// The rank of each compiled-in provider (see [`UiProviderFactory::priority`]), named
/// once so no provider restates its number and the order stays one reading.
pub mod priority {
    /// Plain GTK: the fallback on a Linux session with a display.
    pub const GTK: u8 = 50;
    /// libadwaita: outranks plain GTK, so a GNOME-like desktop opens it.
    pub const ADWAITA: u8 = 100;
    /// Qt: the choice on a Qt desktop, over both GTK providers.
    pub const QT: u8 = 120;
    /// iced: opt-in only, tried after every native provider.
    pub const ICED: u8 = 10;
    /// AppKit: the only provider on macOS.
    pub const MACOS: u8 = 100;
    /// Win32: the only provider on Windows.
    pub const WINDOWS: u8 = 100;
    /// WinUI: outranks Win32, which stays the fallback on Windows.
    pub const WINUI: u8 = WINDOWS + 10;
}

/// The compiled-in UI providers, and the selection among them.
///
/// Pattern: Chain of Responsibility (`select` asks each provider in turn,
/// like `BackendRegistry::select`), over `'static` factories (Flyweight).
#[derive(Default)]
pub struct UiRegistry {
    factories: Vec<&'static dyn UiProviderFactory>,
}

impl UiRegistry {
    pub const fn new() -> Self {
        Self {
            factories: Vec::new(),
        }
    }

    /// Adds one compiled-in provider; a second one with the same id is
    /// ignored. The set is fixed by the composition root at build time.
    pub fn register(mut self, factory: &'static dyn UiProviderFactory) -> Self {
        if !self
            .factories
            .iter()
            .any(|known| known.id() == factory.id())
        {
            self.factories.push(factory);
        }
        self
    }

    /// The providers compiled in, best first.
    pub fn ids(&self) -> Vec<UiProviderId> {
        self.ordered().iter().map(|factory| factory.id()).collect()
    }

    /// The providers that can open in this build and install, best first: a stand-in that
    /// only reports why its provider is missing is left out.
    pub fn installed_ids(&self) -> Vec<UiProviderId> {
        self.ordered()
            .iter()
            .filter(|factory| factory.installed())
            .map(|factory| factory.id())
            .collect()
    }

    /// The toolkit the provider draws with and its run-time version, as the
    /// About page states it (`GTK 4.24.1`), or `None` for a provider that
    /// names none. Reads the library's version functions only: no toolkit
    /// is initialized and no window is opened.
    pub fn toolkit(&self, id: UiProviderId) -> Option<String> {
        self.factories
            .iter()
            .find(|factory| factory.id() == id)
            .and_then(|factory| factory.toolkit())
    }

    /// Selects and opens the provider of this process.
    ///
    /// Providers for another platform are skipped unprobed. The rest go by
    /// priority; the one `forced` names (the override) goes first.
    /// Each is probed and, if available, opened; the first that opens wins,
    /// and every one passed over is kept with its reason. A `forced` value
    /// that is unknown, or whose provider cannot serve, falls back to that
    /// order.
    pub fn select(&self, facts: &UiSessionFacts<'_>) -> Result<UiSelection, UiError> {
        let (id, application, fallback) =
            self.chain(facts.os, facts, |factory, facts| factory.open(facts))?;
        Ok(UiSelection {
            id,
            application,
            fallback,
        })
    }

    /// The provider [`Self::select`] would open, found by probing alone:
    /// nothing is opened, so a headless diagnostic can report it.
    pub fn preview(&self, facts: &UiSessionFacts<'_>) -> Result<UiChoice, UiError> {
        let (id, (), fallback) = self.chain(facts.os, facts, |_, _| Ok(()))?;
        Ok(UiChoice { id, fallback })
    }

    /// The factories by priority, best first; equal priorities keep the
    /// order of registration.
    fn ordered(&self) -> Vec<&'static dyn UiProviderFactory> {
        let mut ordered = self.factories.clone();
        ordered.sort_by_key(|factory| std::cmp::Reverse(factory.priority()));
        ordered
    }

    fn chain<T>(
        &self,
        platform: Platform,
        facts: &UiSessionFacts<'_>,
        mut open: impl FnMut(
            &dyn UiProviderFactory,
            &UiSessionFacts<'_>,
        ) -> Result<T, UiUnavailableReason>,
    ) -> Result<(UiProviderId, T, Option<UiFallback>), UiError> {
        let mut candidates: Vec<_> = self
            .ordered()
            .into_iter()
            .filter(|factory| factory.platforms().contains(&platform))
            .collect();
        if candidates.is_empty() {
            return Err(UiError::NoProviderCompiled);
        }

        let forced = facts
            .forced
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let facts = &(*facts).with_forced(forced);
        let mut honored = forced.is_none();
        if let Some(requested) = forced
            && let Some(index) = candidates
                .iter()
                .position(|factory| factory.id().is_named(requested))
        {
            let factory = candidates.remove(index);
            candidates.insert(0, factory);
        }

        let mut reasons = Vec::new();
        // Providers are independent packages; a desktop's preferred family can hand over.
        let mut last_resort: Vec<(&'static dyn UiProviderFactory, bool)> = Vec::new();
        let fallback_for = |honored: bool, reasons: Vec<_>| {
            (!honored || !reasons.is_empty()).then(|| UiFallback {
                forced: (!honored).then(|| forced.unwrap_or_default().to_owned()),
                reasons,
                ..UiFallback::default()
            })
        };
        for factory in candidates {
            let id = factory.id();
            let preferred = DesktopToolkit::for_desktop(facts.desktop.unwrap_or_default());
            let mismatch = !facts.forced.is_some_and(|name| id.is_named(name))
                && factory
                    .preferred_desktop_toolkit()
                    .zip(preferred)
                    .is_some_and(|(provider, desktop)| provider != desktop);
            let probe = if mismatch {
                UiProbe::Unavailable {
                    reason: UiUnavailableReason::NotTheDesktopToolkit {
                        desktop: facts.desktop.unwrap_or_default().to_owned(),
                    },
                }
            } else {
                factory.probe(facts)
            };
            let outcome = match probe {
                UiProbe::Available => open(factory, facts),
                UiProbe::Unavailable {
                    reason: UiUnavailableReason::NotTheDesktopToolkit { .. },
                } if factory.installed() => {
                    last_resort.push((factory, mismatch));
                    continue;
                }
                UiProbe::Unavailable { reason } => Err(reason),
            };
            match outcome {
                Ok(opened) => {
                    honored |= forced.is_some_and(|requested| id.is_named(requested));
                    let fallback = fallback_for(honored, reasons);
                    return Ok((id, opened, fallback));
                }
                Err(reason) => reasons.push((id, reason)),
            }
        }
        for (factory, unprobed) in last_resort {
            // A provider the desktop turned away was never probed: it still has to serve the
            // session (a display, its plugin) before it is opened or previewed.
            let outcome = match unprobed.then(|| factory.probe(facts)) {
                Some(UiProbe::Unavailable { reason })
                    if !matches!(reason, UiUnavailableReason::NotTheDesktopToolkit { .. }) =>
                {
                    Err(reason)
                }
                _ => open(factory, facts),
            };
            match outcome {
                Ok(opened) => {
                    honored |= forced.is_some_and(|requested| factory.id().is_named(requested));
                    let fallback = fallback_for(honored, reasons);
                    return Ok((factory.id(), opened, fallback));
                }
                Err(reason) => reasons.push((factory.id(), reason)),
            }
        }
        Err(UiError::NoAvailableProvider { reasons })
    }
}

#[cfg(test)]
mod registry_tests {
    use super::*;

    struct Fake {
        id: UiProviderId,
        priority: u8,
    }

    impl UiProviderFactory for Fake {
        fn id(&self) -> UiProviderId {
            self.id
        }
        fn platforms(&self) -> &'static [Platform] {
            &[Platform::Linux]
        }
        fn priority(&self) -> u8 {
            self.priority
        }
        fn probe(&self, _facts: &UiSessionFacts<'_>) -> UiProbe {
            UiProbe::Available
        }
        fn open(
            &self,
            _facts: &UiSessionFacts<'_>,
        ) -> Result<crate::ApplicationHandle, UiUnavailableReason> {
            unreachable!("preview never opens");
        }
    }

    #[test]
    fn installed_ids_leave_out_stand_ins() {
        static NATIVE: Fake = Fake {
            id: UiProviderId::GTK,
            priority: priority::GTK,
        };
        static ICED_STAND_IN: crate::plugin::UnloadedPlugin = crate::plugin::UnloadedPlugin::new(
            UiProviderId::ICED,
            UiUnavailableReason::NotCompiled,
        );
        let registry = UiRegistry::new().register(&NATIVE).register(&ICED_STAND_IN);
        assert_eq!(registry.ids(), [UiProviderId::GTK, UiProviderId::ICED]);
        assert_eq!(registry.installed_ids(), [UiProviderId::GTK]);
    }

    #[test]
    fn iced_is_tried_only_when_forced() {
        static ICED: Fake = Fake {
            id: UiProviderId::ICED,
            priority: priority::ICED,
        };
        static NATIVE: Fake = Fake {
            id: UiProviderId::GTK,
            priority: priority::GTK,
        };
        let registry = UiRegistry::new().register(&ICED).register(&NATIVE);
        let facts = UiSessionFacts::new(Platform::Linux)
            .with_desktop(Some("GNOME"))
            .with_display(Some(":97"));
        assert_eq!(
            registry.preview(&facts).expect("a provider").id,
            UiProviderId::GTK
        );
        assert_eq!(
            registry
                .preview(&facts.with_forced(Some("iced")))
                .expect("a provider")
                .id,
            UiProviderId::ICED
        );
    }
}
