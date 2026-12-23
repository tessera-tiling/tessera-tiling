// SPDX-License-Identifier: GPL-3.0-or-later
//! The selection chain: the provider the registry opens, the one a forced choice names and
//! the reasons it records for each one it passes over.

use std::cell::RefCell;

use tessera_ui::provider::UiUnavailableReason;
use tessera_ui::{
    ApplicationHandle, Platform, UiError, UiProbe, UiProviderFactory, UiProviderId, UiRegistry,
    UiSessionFacts,
};

use crate::common::fake_provider::take_log;
use crate::ui_provider_registry::{BROKEN, ELSEWHERE, LINUX, MISSING, PLAIN, RICH, facts};

#[test]
fn a_forced_choice_names_the_registered_provider() {
    let registry = UiRegistry::new().register(&PLAIN).register(&RICH);
    let facts = facts().with_forced(Some("plain"));
    assert_eq!(registry.preview(&facts).unwrap().id, PLAIN.id());
}

#[test]
fn the_highest_priority_available_provider_wins() {
    take_log();
    // Registered lowest first: the order of registration is not the order of
    // preference.
    let registry = UiRegistry::new().register(&PLAIN).register(&RICH);

    let selection = registry.select(&facts()).expect("a provider opens");

    assert_eq!(selection.id, UiProviderId::new("rich"));
    assert!(selection.fallback.is_none(), "{:?}", selection.fallback);
    assert_eq!(take_log(), ["probe rich", "open rich"]);
    assert_eq!(
        registry.ids(),
        [UiProviderId::new("rich"), UiProviderId::new("plain")]
    );
}

#[test]
fn an_unavailable_provider_hands_over_with_its_reason() {
    take_log();
    let registry = UiRegistry::new().register(&MISSING).register(&PLAIN);

    let selection = registry.select(&facts()).expect("plain opens");

    assert_eq!(selection.id, UiProviderId::new("plain"));
    let fallback = selection.fallback.expect("the hand-over is recorded");
    assert_eq!(fallback.forced, None);
    assert_eq!(
        fallback.reasons,
        [(
            UiProviderId::new("missing"),
            UiUnavailableReason::NotCompiled
        )]
    );
    assert_eq!(take_log(), ["probe missing", "probe plain", "open plain"]);
}

#[test]
fn a_provider_that_fails_to_open_hands_over_to_the_next() {
    take_log();
    let registry = UiRegistry::new().register(&BROKEN).register(&PLAIN);

    let selection = registry.select(&facts()).expect("plain opens");

    assert_eq!(selection.id, UiProviderId::new("plain"));
    assert_eq!(
        selection.fallback.expect("recorded").reasons,
        [(UiProviderId::new("broken"), UiUnavailableReason::NoDisplay)]
    );
    assert_eq!(
        take_log(),
        ["probe broken", "open broken", "probe plain", "open plain"]
    );
}

#[test]
fn a_provider_for_another_platform_is_never_probed() {
    take_log();
    let registry = UiRegistry::new().register(&ELSEWHERE).register(&PLAIN);

    let selection = registry.select(&facts()).expect("plain opens");

    assert_eq!(selection.id, UiProviderId::new("plain"));
    assert!(
        selection.fallback.is_none(),
        "another platform is no hand-over"
    );
    assert_eq!(take_log(), ["probe plain", "open plain"]);

    // Only a provider for another platform: nothing this session can use was
    // compiled in.
    let error = UiRegistry::new()
        .register(&ELSEWHERE)
        .select(&facts())
        .expect_err("nothing serves Linux");
    assert_eq!(error, UiError::NoProviderCompiled);
    assert_eq!(take_log(), Vec::<String>::new());
}

#[test]
fn no_compiled_provider_is_an_explicit_error() {
    take_log();
    let error = UiRegistry::new()
        .select(&facts())
        .expect_err("an empty registry selects nothing");
    assert_eq!(error, UiError::NoProviderCompiled);

    let error = UiRegistry::new()
        .register(&MISSING)
        .register(&BROKEN)
        .select(&facts())
        .expect_err("no provider opens");
    assert_eq!(
        error,
        UiError::NoAvailableProvider {
            reasons: vec![
                (
                    UiProviderId::new("missing"),
                    UiUnavailableReason::NotCompiled
                ),
                (UiProviderId::new("broken"), UiUnavailableReason::NoDisplay),
            ],
        }
    );
}

#[test]
fn a_forced_provider_goes_first() {
    take_log();
    let registry = UiRegistry::new().register(&RICH).register(&PLAIN);

    let selection = registry
        .select(&facts().with_forced(Some("plain")))
        .expect("plain opens");

    assert_eq!(selection.id, UiProviderId::new("plain"));
    assert!(selection.fallback.is_none(), "{:?}", selection.fallback);
    // The other provider's probe (for libadwaita, a `dlopen`) never runs.
    assert_eq!(take_log(), ["probe plain", "open plain"]);

    // The value is matched like a name, not byte for byte.
    let selection = registry
        .select(&facts().with_forced(Some(" Plain ")))
        .unwrap();
    assert_eq!(selection.id, UiProviderId::new("plain"));
    take_log();
}

#[test]
fn an_unknown_or_blank_forced_provider_does_not_prevent_selection() {
    take_log();
    let registry = UiRegistry::new().register(&RICH).register(&PLAIN);

    let selection = registry
        .select(&facts().with_forced(Some("qt")))
        .expect("the normal order still opens a provider");
    assert_eq!(selection.id, UiProviderId::new("rich"));
    let fallback = selection.fallback.expect("unknown force is recorded");
    assert_eq!(fallback.forced.as_deref(), Some("qt"));
    assert!(fallback.reasons.is_empty(), "{:?}", fallback.reasons);
    assert_eq!(take_log(), ["probe rich", "open rich"]);

    let registry = UiRegistry::new().register(&MISSING).register(&PLAIN);
    let selection = registry.select(&facts().with_forced(Some("  "))).unwrap();
    assert_eq!(selection.id, UiProviderId::new("plain"));
    assert_eq!(
        selection.fallback.map(|fallback| fallback.forced),
        Some(None)
    );
    take_log();
}

#[test]
fn a_forced_provider_that_cannot_serve_falls_back_and_records_the_force_and_the_reason() {
    take_log();
    let registry = UiRegistry::new().register(&MISSING).register(&PLAIN);

    let selection = registry
        .select(&facts().with_forced(Some("missing")))
        .unwrap();
    assert_eq!(selection.id, UiProviderId::new("plain"));
    let fallback = selection.fallback.expect("forced fallback is recorded");
    assert_eq!(fallback.forced.as_deref(), Some("missing"));
    assert_eq!(
        fallback.reasons,
        [(
            UiProviderId::new("missing"),
            UiUnavailableReason::NotCompiled
        )]
    );
    assert_eq!(take_log(), ["probe missing", "probe plain", "open plain"]);
}

#[test]
fn an_unforced_unavailable_provider_still_falls_back_with_its_reason() {
    take_log();
    let registry = UiRegistry::new().register(&MISSING).register(&PLAIN);

    let selection = registry.select(&facts()).unwrap();
    assert_eq!(selection.id, UiProviderId::new("plain"));
    let fallback = selection.fallback.expect("unforced fallback is recorded");
    assert_eq!(fallback.forced, None);
    assert_eq!(
        fallback.reasons,
        [(
            UiProviderId::new("missing"),
            UiUnavailableReason::NotCompiled
        )]
    );
    assert_eq!(take_log(), ["probe missing", "probe plain", "open plain"]);
}

#[test]
fn a_diagnostic_preview_reports_an_unavailable_forced_provider_without_failing() {
    take_log();
    let registry = UiRegistry::new().register(&MISSING).register(&PLAIN);

    let choice = registry
        .preview(&facts().with_forced(Some("missing")))
        .expect("diagnostic preview keeps fallback non-fatal");

    assert_eq!(choice.id, UiProviderId::new("plain"));
    let fallback = choice.fallback.expect("preview records fallback");
    assert_eq!(fallback.forced.as_deref(), Some("missing"));
    assert_eq!(
        fallback.reasons,
        [(
            UiProviderId::new("missing"),
            UiUnavailableReason::NotCompiled
        )]
    );
    assert_eq!(take_log(), ["probe missing", "probe plain"]);
}

/// The provider a headless diagnostic reports is the one `select` would open,
/// found without opening anything.
#[test]
fn the_preview_names_the_provider_without_opening_it() {
    take_log();
    let registry = UiRegistry::new().register(&MISSING).register(&PLAIN);

    let choice = registry.preview(&facts()).expect("plain is available");

    assert_eq!(choice.id, UiProviderId::new("plain"));
    assert_eq!(
        choice.fallback.expect("recorded").reasons,
        [(
            UiProviderId::new("missing"),
            UiUnavailableReason::NotCompiled
        )]
    );
    assert_eq!(take_log(), ["probe missing", "probe plain"]);
}

/// Records the `forced` its probe saw.
struct SeesForced;

thread_local! {
    static SEEN: RefCell<Vec<Option<String>>> = const { RefCell::new(Vec::new()) };
}

impl UiProviderFactory for SeesForced {
    fn id(&self) -> UiProviderId {
        UiProviderId::new("sees")
    }
    fn platforms(&self) -> &'static [Platform] {
        LINUX
    }
    fn priority(&self) -> u8 {
        10
    }
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        SEEN.with(|seen| seen.borrow_mut().push(facts.forced.map(str::to_owned)));
        UiProbe::Unavailable {
            reason: UiUnavailableReason::NotCompiled,
        }
    }
    fn open(&self, _facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        Err(UiUnavailableReason::NotCompiled)
    }
}

#[test]
fn the_probe_sees_the_forced_choice_trimmed_in_the_facts() {
    static SEES: SeesForced = SeesForced;
    let registry = UiRegistry::new().register(&SEES);
    let _ = registry.preview(&facts().with_forced(Some(" Qt ")));
    let _ = registry.preview(&facts().with_forced(Some("  ")));
    let _ = registry.preview(&facts());
    assert_eq!(
        SEEN.with(|seen| std::mem::take(&mut *seen.borrow_mut())),
        [Some("Qt".to_owned()), None, None]
    );
}
