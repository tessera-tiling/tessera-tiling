// SPDX-License-Identifier: GPL-3.0-or-later
//! The absent libadwaita, driven end to end: the session names a library
//! that is not there, the provider refuses it with that path, and the
//! registry hands over to GTK. Nothing is renamed or faked — the real
//! system loader is asked for a path no file has.

use tessera_ui::provider::{
    Platform, UiProbe, UiProviderFactory, UiProviderId, UiRegistry, UiSessionFacts,
    UiUnavailableReason,
};
use tessera_ui_adwaita::AdwProvider;
use tessera_ui_adwaita::error::reason;
use tessera_ui_adwaita::platform::loader::{
    AdwLibrary, LibraryLoader, LoadError, ProcessTrust, SystemLoader,
};
use tessera_ui_linux_test_support::adwaita::PlainGtkStandIn;

/// The path no file has: the dynamic loader refuses it.
const MISSING: &str = "/nonexistent/libadwaita-1.so.0";

/// The session names `MISSING`, whatever the default: the real system loader is asked for it.
struct SessionNamesMissing;

impl LibraryLoader for SessionNamesMissing {
    fn load(
        &self,
        _default: &str,
        trust: &ProcessTrust<'_>,
    ) -> Result<Box<dyn AdwLibrary>, LoadError> {
        SystemLoader.load(MISSING, trust)
    }
}

static MISSING_PROVIDER: AdwProvider = AdwProvider::with_loader(&SessionNamesMissing);

/// The refusal names the path that is not there, and the loader's why
/// after it.
fn assert_refusal(reason: &UiUnavailableReason) {
    let UiUnavailableReason::Provider {
        reason_id: reason::CANNOT_LOAD,
        args,
        ..
    } = reason
    else {
        panic!("the refusal is a load failure: {reason:?}");
    };
    assert_eq!(
        args[0],
        ("path", MISSING.to_owned()),
        "the refusal names the missing path"
    );
    assert!(!args[1].1.is_empty(), "the loader must say why: {reason:?}");
}

/// The real provider refuses the missing library explicitly, and the
/// registry serves with GTK, keeping adwaita's reason.
#[test]
fn the_absent_library_is_refused_and_the_registry_falls_back_to_gtk() {
    let facts = UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some("GNOME"))
        .with_session_type(Some("x11"))
        .with_display(Some(":76"));

    // Never a silent success: the probe reports the missing path.
    let probe = MISSING_PROVIDER.probe(&facts);
    let UiProbe::Unavailable { reason } = probe else {
        panic!("a library that is not there cannot be available: {probe:?}");
    };
    assert_refusal(&reason);

    // The hand-over: adwaita is passed over with that reason, GTK serves.
    let registry = UiRegistry::new()
        .register(&PlainGtkStandIn)
        .register(&MISSING_PROVIDER);
    let chosen = registry.preview(&facts).expect("gtk serves");
    assert_eq!(chosen.id, UiProviderId::GTK);
    let fallback = chosen.fallback.expect("adwaita was passed over");
    assert!(fallback.forced.is_none(), "{fallback:?}");
    assert_eq!(fallback.reasons.len(), 1, "{:?}", fallback.reasons);
    let (passed_over, reason) = &fallback.reasons[0];
    assert_eq!(*passed_over, UiProviderId::ADWAITA);
    assert_refusal(reason);
}

/// A loader that loads exactly the path the provider hands it: the real system
/// loader, so a nonexistent path is refused with that path.
struct PassThrough;

impl LibraryLoader for PassThrough {
    fn load(
        &self,
        default: &str,
        trust: &ProcessTrust<'_>,
    ) -> Result<Box<dyn AdwLibrary>, LoadError> {
        SystemLoader.load(default, trust)
    }
}

/// The provider probes the library path the caller supplies in the session facts, not the
/// default soname: with a distinct nonexistent absolute path and no environment change,
/// the refusal names exactly that path.
#[test]
fn the_provider_probe_uses_the_supplied_library_path() {
    const CUSTOM: &str = "/nonexistent-custom/libadwaita-1.so.0";
    static PASSTHROUGH: AdwProvider = AdwProvider::with_loader(&PassThrough);
    let facts = UiSessionFacts::new(Platform::Linux)
        .with_desktop(Some("GNOME"))
        .with_session_type(Some("x11"))
        .with_display(Some(":76"))
        .with_adwaita_library(Some(CUSTOM))
        .with_trust(ProcessTrust {
            elevated: false,
            user: 0,
            home: None,
        });
    let probe = PASSTHROUGH.probe(&facts);
    let UiProbe::Unavailable { reason } = probe else {
        panic!("a library path that is not there cannot be available: {probe:?}");
    };
    let UiUnavailableReason::Provider {
        reason_id,
        ref args,
        ..
    } = reason
    else {
        panic!("the refusal is a load failure: {reason:?}");
    };
    assert_eq!(reason_id, reason::CANNOT_LOAD);
    assert_eq!(
        args[0],
        ("path", CUSTOM.to_owned()),
        "the refusal names the supplied path, not the default soname"
    );
    assert!(!args[1].1.is_empty(), "the loader must say why: {reason:?}");
}

/// The missing-soname refusal words the soname the system directories lack: the English
/// catalog text of `error-ui-provider-adwaita-not-in-system-dirs` names the supplied path.
#[test]
fn the_missing_soname_message_names_the_supplied_path_in_english() {
    const SONAME: &str = "/nonexistent-custom/libadwaita-1.so.0";
    let UiUnavailableReason::Provider {
        reason_id, args, ..
    } = UiUnavailableReason::from(LoadError::NotInSystemDirs {
        soname: SONAME.to_owned(),
    })
    else {
        panic!("a missing soname is a provider refusal");
    };
    assert_eq!(reason_id, reason::NOT_IN_SYSTEM_DIRS);
    let text = worded("en", &reason_id, &args);
    assert!(
        text.contains(SONAME),
        "the English refusal names the soname: {text:?}"
    );
}

/// The German catalog text of the same missing-soname refusal names the supplied path too.
#[test]
fn the_missing_soname_message_names_the_supplied_path_in_german() {
    const SONAME: &str = "/nonexistent-custom/libadwaita-1.so.0";
    let UiUnavailableReason::Provider {
        reason_id, args, ..
    } = UiUnavailableReason::from(LoadError::NotInSystemDirs {
        soname: SONAME.to_owned(),
    })
    else {
        panic!("a missing soname is a provider refusal");
    };
    assert_eq!(reason_id, reason::NOT_IN_SYSTEM_DIRS);
    let text = worded("de", &reason_id, &args);
    assert!(
        text.contains(SONAME),
        "the German refusal names the soname: {text:?}"
    );
}

/// The catalog text of a refusal `reason_id` with `args`, in `locale`.
fn worded(
    locale: &str,
    reason_id: &tessera_i18n::Message,
    args: &[(&'static str, String)],
) -> String {
    let mut fluent = tessera_i18n::FluentArgs::new();
    for (name, value) in args {
        fluent.set(*name, value.as_str());
    }
    tessera_i18n::Localizer::with_locale(locale).text_with(reason_id, &fluent)
}
