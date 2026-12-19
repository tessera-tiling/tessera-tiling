// SPDX-License-Identifier: GPL-3.0-or-later
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::test_support::PlainGtkStandIn;
use tessera_ui::provider::{UiError, UiRegistry};

use super::*;
use crate::platform::loader::{AdwLibrary, LoadError};

/// The wording takes the localizer it is given: no process-global language is read.
#[test]
fn init_failure_is_worded_with_the_given_localizer() {
    let worded = |tag: &str| {
        configured_text(
            &Localizer::with_locale(tag),
            "error-ui-adwaita-init-failed",
            "boom",
        )
    };
    assert_ne!(worded("pt-BR"), worded("en"), "the catalogs differ");
}

/// A loader that counts its calls and loads nothing.
struct CountingLoader(AtomicUsize);

impl LibraryLoader for CountingLoader {
    fn load(&self, path: &str, _: &ProcessTrust<'_>) -> Result<Box<dyn AdwLibrary>, LoadError> {
        self.0.fetch_add(1, Ordering::SeqCst);
        Err(LoadError::Dlopen {
            path: path.to_owned(),
            message: "not loaded in tests".to_owned(),
        })
    }
}

fn facts() -> UiSessionFacts<'static> {
    UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some("GNOME"))
        .with_session_type(Some("x11"))
        .with_display(Some(":76"))
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn forcing_gtk_never_loads_libadwaita() {
    static LOADER: CountingLoader = CountingLoader(AtomicUsize::new(0));
    static ADWAITA: AdwProvider = AdwProvider::with_loader(&LOADER);
    let registry = UiRegistry::new()
        .register(&PlainGtkStandIn)
        .register(&ADWAITA);

    let forced = registry
        .preview(&facts().with_forced(Some("gtk")))
        .expect("gtk serves");
    assert_eq!(forced.id, UiProviderId::GTK);
    assert_eq!(
        LOADER.0.load(Ordering::SeqCst),
        0,
        "TESSERA_UI=gtk loads nothing"
    );

    // Without the override the library is tried, and its reason kept.
    let chosen = registry.preview(&facts()).expect("gtk serves");
    assert_eq!(chosen.id, UiProviderId::GTK);
    assert_eq!(LOADER.0.load(Ordering::SeqCst), 1);
    let reasons = chosen.fallback.expect("adwaita was passed over").reasons;
    assert!(
        matches!(
            &reasons[0].1,
            UiUnavailableReason::Provider { reason_id: crate::error::reason::CANNOT_LOAD, args, .. }
                if args.contains(&("error", "not loaded in tests".to_owned()))
        ),
        "{reasons:?}"
    );
}

/// On XFCE plain GTK serves and libadwaita is never loaded; alone, or asked for by name,
/// libadwaita is still tried there. Alone it is the last resort, which is probed before it
/// serves: a library that does not load is its reason, not a provider that opens.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_prefers_plain_gtk_over_libadwaita() {
    static LOADER: CountingLoader = CountingLoader(AtomicUsize::new(0));
    static ADWAITA: AdwProvider = AdwProvider::with_loader(&LOADER);
    let xfce = facts().with_desktop(Some("XFCE"));

    let both = UiRegistry::new()
        .register(&PlainGtkStandIn)
        .register(&ADWAITA);
    let chosen = both.preview(&xfce).expect("gtk serves");
    assert_eq!(chosen.id, UiProviderId::GTK);
    assert_eq!(chosen.fallback, None, "nothing was passed over");
    assert_eq!(LOADER.0.load(Ordering::SeqCst), 0, "libadwaita not loaded");

    let alone = UiRegistry::new().register(&ADWAITA);
    let refused = alone.preview(&xfce).expect_err("the library does not load");
    assert!(
        matches!(
            &refused,
            UiError::NoAvailableProvider { reasons }
                if matches!(
                    reasons.as_slice(),
                    [(UiProviderId::ADWAITA, UiUnavailableReason::Provider { reason_id: crate::error::reason::CANNOT_LOAD, args, .. })]
                        if args.contains(&("error", "not loaded in tests".to_owned()))
                )
        ),
        "adwaita is the last resort, probed: {refused:?}"
    );
    assert_eq!(
        LOADER.0.load(Ordering::SeqCst),
        1,
        "the last resort loads it"
    );

    // Asked for by name, the library is tried on XFCE too.
    let _ = both.preview(&xfce.with_forced(Some("adwaita")));
    assert_eq!(
        LOADER.0.load(Ordering::SeqCst),
        2,
        "TESSERA_UI=adwaita loads it"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_adwaita_provider_needs_a_display_before_the_library() {
    static LOADER: CountingLoader = CountingLoader(AtomicUsize::new(0));
    let provider = AdwProvider::with_loader(&LOADER);
    let facts = facts().with_display(None);
    assert!(matches!(
        provider.probe(&facts),
        UiProbe::Unavailable { .. }
    ));
    assert_eq!(LOADER.0.load(Ordering::SeqCst), 0);
}
