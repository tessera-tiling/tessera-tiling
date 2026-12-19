// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::RefCell;

use gtk4::glib;
use gtk4::prelude::*;

use super::*;
use loader::{AdwLibrary, LoadError, VersionError};
use requirements::{ADW_CONTRACT, TypeContract};

/// The trust the fakes are asked with; they load nothing from disk.
const TRUST: ProcessTrust<'static> = ProcessTrust::FAIL_CLOSED;

/// A library that answers from tables: its version (or why it has none),
/// the type each getter returns, and the symbols it exports.
struct FakeLibrary {
    version: (u32, u32, u32),
    version_error: Option<String>,
    types: Vec<(&'static str, glib::Type)>,
    symbols: Vec<&'static str>,
}

impl AdwLibrary for FakeLibrary {
    fn version(&self) -> Result<(u32, u32, u32), VersionError> {
        match &self.version_error {
            Some(error) => Err(VersionError(error.clone())),
            None => Ok(self.version),
        }
    }
    fn type_from_getter(&self, getter: &str) -> Option<glib::Type> {
        self.types
            .iter()
            .find(|(name, _)| *name == getter)
            .map(|(_, type_)| *type_)
    }
    fn has_symbol(&self, name: &str) -> bool {
        self.symbols.contains(&name)
    }
}

/// A loader that records every path it is asked for and hands out the
/// library `make` builds, or fails with `error`.
struct FakeLoader {
    make: fn() -> Result<FakeLibrary, String>,
    asked: RefCell<Vec<String>>,
}

impl FakeLoader {
    fn new(make: fn() -> Result<FakeLibrary, String>) -> Self {
        Self {
            make,
            asked: RefCell::new(Vec::new()),
        }
    }
}

impl LibraryLoader for FakeLoader {
    fn load(&self, path: &str, _: &ProcessTrust<'_>) -> Result<Box<dyn AdwLibrary>, LoadError> {
        self.asked.borrow_mut().push(path.to_owned());
        (self.make)()
            .map(|library| Box::new(library) as Box<dyn AdwLibrary>)
            .map_err(|error| LoadError::Dlopen {
                path: path.to_owned(),
                message: error,
            })
    }
}

/// One GTK type stands in for an Adw one: a button has `label` and
/// `clicked`.
const BUTTON_CONTRACT: Contract = Contract {
    types: &[TypeContract {
        getter: "fake_button_get_type",
        properties: &["label"],
        signals: &["clicked"],
    }],
    symbols: &["fake_init"],
};

fn button_library() -> Result<FakeLibrary, String> {
    Ok(FakeLibrary {
        version: (1, 5, 0),
        version_error: None,
        // GTK registers `GtkWidget` without a lock, so GTK types are only
        // registered on the one thread `test_synced` keeps; callers of
        // this run there already, where `test_synced` would deadlock.
        types: vec![("fake_button_get_type", gtk4::Button::static_type())],
        symbols: vec!["fake_init"],
    })
}

/// Runs a probe test on the thread `test_synced` keeps, after its GTK
/// init, so no other thread registers GTK types beside it.
fn on_gtk_thread(test: &str, body: impl FnOnce() + Send + std::panic::UnwindSafe + 'static) {
    if tessera_ui_test_support::test_support::test_env::require_profile(
        test,
        tessera_ui_test_support::test_support::test_env::DISPLAY_PROFILES,
    ) {
        gtk4::test_synced(body);
    }
}

/// The typed reason of a probe that found the library unusable.
fn reason(probe: UiProbe) -> UiUnavailableReason {
    match probe {
        UiProbe::Unavailable { reason } => reason,
        UiProbe::Available => panic!("unexpectedly available"),
    }
}

/// The first failing check is kept as a typed record, not only as text.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_missing_library_is_a_typed_reason() {
    let loader = FakeLoader::new(|| Err("no such file".to_owned()));
    assert_eq!(
        reason(probe_with(&loader, DEFAULT_LIBRARY, &TRUST, &ADW_CONTRACT)),
        reason::cannot_load(DEFAULT_LIBRARY.to_owned(), "no such file".to_owned())
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_library_that_meets_the_contract_is_available() {
    on_gtk_thread("a_library_that_meets_the_contract_is_available", || {
        let probe = probe_with(
            &FakeLoader::new(button_library),
            "x",
            &TRUST,
            &BUTTON_CONTRACT,
        );
        assert_eq!(probe, UiProbe::Available);
    });
}

/// The Interface row of About names libadwaita with the version the library reports; a
/// library that does not load names nothing.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_toolkit_is_libadwaita_with_the_reported_version() {
    on_gtk_thread(
        "the_toolkit_is_libadwaita_with_the_reported_version",
        || {
            assert_eq!(
                toolkit_with(&FakeLoader::new(button_library), "x", &TRUST).as_deref(),
                Some("libadwaita 1.5.0")
            );
            let missing = FakeLoader::new(|| Err("no such file".to_owned()));
            assert_eq!(toolkit_with(&missing, "x", &TRUST), None);
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_provider_is_unavailable_below_the_minimum_version() {
    on_gtk_thread(
        "the_adwaita_provider_is_unavailable_below_the_minimum_version",
        || {
            let loader = FakeLoader::new(|| {
                Ok(FakeLibrary {
                    version: (1, 4, 2),
                    ..button_library()?
                })
            });
            assert_eq!(
                reason(probe_with(&loader, "x", &TRUST, &BUTTON_CONTRACT)),
                reason::too_old("1.4.2".to_owned(), "1.5".to_owned())
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_library_without_version_symbols_is_unavailable_before_contract_probe() {
    on_gtk_thread(
        "a_library_without_version_symbols_is_unavailable_before_contract_probe",
        || {
            let loader = FakeLoader::new(|| {
                Ok(FakeLibrary {
                    version_error: Some("missing adw_get_minor_version".to_owned()),
                    ..button_library()?
                })
            });
            // The loader's own message (its `dlerror`, e.g. "undefined symbol:
            // adw_get_minor_version") is kept verbatim for the composition root.
            assert_eq!(
                reason(probe_with(&loader, "x", &TRUST, &ADW_CONTRACT)),
                reason::no_version("x".to_owned(), "missing adw_get_minor_version".to_owned())
            );
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_provider_is_unavailable_when_the_contract_names_something_missing() {
    on_gtk_thread(
        "the_adwaita_provider_is_unavailable_when_the_contract_names_something_missing",
        || {
            let missing = [
                (
                    Contract {
                        types: &[TypeContract {
                            getter: "fake_row_get_type",
                            properties: &[],
                            signals: &[],
                        }],
                        symbols: &[],
                    },
                    "fake_row_get_type",
                ),
                (
                    Contract {
                        types: &[TypeContract {
                            getter: "fake_button_get_type",
                            properties: &["label", "no-such-property"],
                            signals: &[],
                        }],
                        symbols: &[],
                    },
                    "GtkButton:no-such-property",
                ),
                (
                    Contract {
                        types: &[TypeContract {
                            getter: "fake_button_get_type",
                            properties: &[],
                            signals: &["clicked", "no-such-signal"],
                        }],
                        symbols: &[],
                    },
                    "GtkButton::no-such-signal",
                ),
                (
                    Contract {
                        types: &[],
                        symbols: &["fake_init", "fake_missing"],
                    },
                    "fake_missing",
                ),
            ];
            for (contract, lacks) in missing {
                assert_eq!(
                    reason(probe_with(
                        &FakeLoader::new(button_library),
                        "x",
                        &TRUST,
                        &contract
                    )),
                    reason::lacks("1.5.0".to_owned(), lacks.to_owned())
                );
            }
        },
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_library_path_override_is_honoured() {
    on_gtk_thread("the_library_path_override_is_honoured", || {
        assert_eq!(library_path(None), DEFAULT_LIBRARY);
        assert_eq!(library_path(Some("")), DEFAULT_LIBRARY);
        assert_eq!(library_path(Some("  ")), DEFAULT_LIBRARY);
        assert_eq!(library_path(Some("/opt/adw.so")), "/opt/adw.so");

        let loader = FakeLoader::new(button_library);
        probe_with(
            &loader,
            library_path(Some("/opt/adw.so")),
            &TRUST,
            &BUTTON_CONTRACT,
        );
        probe_with(&loader, library_path(None), &TRUST, &BUTTON_CONTRACT);
        assert_eq!(*loader.asked.borrow(), ["/opt/adw.so", DEFAULT_LIBRARY]);
    });
}

/// The contract asks only for what the minimum version has: no type or
/// symbol is named twice, and every getter follows the `adw_*_get_type`
/// convention.
#[test]
fn the_adw_contract_is_well_formed() {
    let mut getters: Vec<_> = ADW_CONTRACT.types.iter().map(|t| t.getter).collect();
    assert!(
        getters
            .iter()
            .all(|g| g.starts_with("adw_") && g.ends_with("_get_type"))
    );
    getters.sort_unstable();
    getters.dedup();
    assert_eq!(getters.len(), ADW_CONTRACT.types.len());
    let mut symbols = ADW_CONTRACT.symbols.to_vec();
    symbols.sort_unstable();
    symbols.dedup();
    assert_eq!(symbols.len(), ADW_CONTRACT.symbols.len());
}
