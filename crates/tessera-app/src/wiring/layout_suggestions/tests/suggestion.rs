// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::{LayoutSuggestions, NoSuggestion, OutputFacts, Suggestion};
use tessera_core::geometry::Rect;
use tessera_core::layout::{LayoutId, OutputClass};
use tessera_core::{PhysicalSize, PhysicalUnknown};

const UNKNOWN: PhysicalSize = PhysicalSize::Unknown(PhysicalUnknown::NotProvided);

fn facts(key: &str, width: u32, height: u32) -> OutputFacts {
    OutputFacts {
        key: key.to_owned(),
        frame: Rect::new(0, 0, width, height).expect("non-empty frame"),
        physical: UNKNOWN,
        current: LayoutId::Tall,
        remembered: false,
    }
}

fn portrait(key: &str) -> OutputFacts {
    facts(key, 1080, 1920)
}

/// On a GNOME Shell session the extension serves only listed executables: list this test binary.
#[cfg(target_os = "linux")]
fn admit_live_peer() {
    use tessera_backend_gnome::doubles::gnome_live;
    if gnome_live::shell_answers() {
        gnome_live::admit_once();
    }
}

#[cfg(not(target_os = "linux"))]
fn admit_live_peer() {}

const ROW: Suggestion = Suggestion {
    class: OutputClass::Portrait,
    layout: LayoutId::Row,
};

#[test]
fn layout_suggestions_first_sight_offers_one_pending_suggestion_and_applies_nothing() {
    let mut suggestions = LayoutSuggestions::default();
    let output = portrait("dp-1");
    suggestions.observe(std::slice::from_ref(&output), true);
    assert_eq!(suggestions.pending("dp-1"), Some(ROW));
    // Seeing the output again neither duplicates nor applies the suggestion.
    suggestions.observe(&[output], true);
    assert_eq!(suggestions.pending_count(), 1);
}

#[test]
fn layout_suggestions_standard_output_or_matching_layout_gets_none() {
    let mut suggestions = LayoutSuggestions::default();
    let mut already_row = portrait("dp-2");
    already_row.current = LayoutId::Row;
    suggestions.observe(&[facts("dp-1", 1920, 1080), already_row], true);
    assert_eq!(suggestions.pending_count(), 0);
}

#[test]
fn layout_suggestions_respect_the_preference_and_remembered_layouts() {
    let mut off = LayoutSuggestions::default();
    off.observe(&[portrait("dp-1")], false);
    assert_eq!(off.pending("dp-1"), None);

    let mut remembered = LayoutSuggestions::default();
    let mut output = portrait("dp-1");
    output.remembered = true;
    remembered.observe(&[output], true);
    assert_eq!(remembered.pending("dp-1"), None);
}

#[test]
fn layout_suggestions_an_explicit_choice_drops_and_blocks_the_suggestion() {
    let mut suggestions = LayoutSuggestions::default();
    suggestions.observe(&[portrait("dp-1")], true);
    suggestions.mark_explicit("dp-1");
    assert_eq!(suggestions.pending("dp-1"), None);
    // A later class change does not override the explicit choice either.
    suggestions.observe(&[facts("dp-1", 3440, 1440)], true);
    assert_eq!(suggestions.pending("dp-1"), None);
}

#[test]
fn layout_suggestions_class_change_replaces_the_pending_suggestion() {
    let mut suggestions = LayoutSuggestions::default();
    suggestions.observe(&[portrait("dp-1")], true);
    suggestions.observe(&[facts("dp-1", 5120, 1440)], true);
    assert_eq!(
        suggestions.pending("dp-1"),
        Some(Suggestion {
            class: OutputClass::SuperUltrawide,
            layout: LayoutId::AdaptiveColumns,
        })
    );
    assert_eq!(suggestions.pending_count(), 1);
}

#[test]
fn layout_suggestions_dismissal_is_per_output_and_class() {
    let mut suggestions = LayoutSuggestions::default();
    suggestions.observe(&[portrait("dp-1"), portrait("dp-2")], true);
    assert!(suggestions.dismiss("dp-1"));
    assert_eq!(suggestions.pending("dp-1"), None);
    assert_eq!(suggestions.pending("dp-2"), Some(ROW));
    assert!(!suggestions.dismiss("dp-1"), "nothing left to dismiss");

    // The dismissed pair survives a restart; another class still suggests.
    let mut restarted = LayoutSuggestions::with_dismissed(suggestions.dismissed().clone());
    restarted.observe(&[portrait("dp-1")], true);
    assert_eq!(restarted.pending("dp-1"), None);
    restarted.observe(&[facts("dp-1", 3440, 1440)], true);
    assert_eq!(
        restarted.pending("dp-1").map(|s| s.class),
        Some(OutputClass::Ultrawide)
    );
}

#[test]
fn layout_suggestions_accept_hands_out_the_layout_once_and_disconnect_drops_it() {
    let mut suggestions = LayoutSuggestions::default();
    suggestions.observe(&[portrait("dp-1"), portrait("dp-2")], true);
    assert_eq!(suggestions.accept("dp-1"), Some(ROW));
    assert_eq!(suggestions.accept("dp-1"), None);
    suggestions.observe(&[], true);
    assert_eq!(suggestions.pending("dp-2"), None);
}

#[test]
fn layout_suggestions_explain_names_why_an_output_has_none() {
    let mut suggestions = LayoutSuggestions::default();
    let standard = facts("dp-1", 1920, 1080);
    let shown = portrait("dp-2");
    let mut remembered = portrait("dp-3");
    remembered.remembered = true;
    let chosen = portrait("dp-4");
    let dismissed = portrait("dp-5");
    let all = [
        standard.clone(),
        shown.clone(),
        remembered.clone(),
        chosen.clone(),
        dismissed.clone(),
    ];
    suggestions.observe(&all, true);
    suggestions.mark_explicit("dp-4");
    suggestions.dismiss("dp-5");

    assert_eq!(
        suggestions.explain(&standard, true),
        Err(NoSuggestion::Fits)
    );
    assert_eq!(suggestions.explain(&shown, true), Ok(ROW));
    let mut off = LayoutSuggestions::default();
    off.observe(std::slice::from_ref(&shown), false);
    assert_eq!(off.explain(&shown, false), Err(NoSuggestion::Off));
    assert_eq!(
        suggestions.explain(&remembered, true),
        Err(NoSuggestion::Remembered)
    );
    assert_eq!(
        suggestions.explain(&chosen, true),
        Err(NoSuggestion::Chosen)
    );
    assert_eq!(
        suggestions.explain(&dismissed, true),
        Err(NoSuggestion::Dismissed)
    );

    // Turned on after the output was seen: offered again only on a shape change.
    let mut late = LayoutSuggestions::default();
    late.observe(std::slice::from_ref(&shown), false);
    late.observe(std::slice::from_ref(&shown), true);
    assert_eq!(late.explain(&shown, true), Err(NoSuggestion::Seen));
}

#[test]
fn layout_suggestions_hint_once_per_session_for_the_first_pending_output() {
    let mut suggestions = LayoutSuggestions::default();
    assert_eq!(suggestions.take_hint(), None, "nothing pending, no hint");
    suggestions.observe(&[facts("dp-1", 1920, 1080), portrait("dp-2")], true);
    assert_eq!(suggestions.take_hint(), Some(("dp-2".to_owned(), ROW)));
    suggestions.observe(&[portrait("dp-3")], true);
    assert_eq!(suggestions.take_hint(), None, "one hint per session");
}

/// The live session's backend reports each connected output's physical size, or the
/// reason it has none; only a backend with no physical size source answers Unsupported.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn output_facts_live_every_output_reports_its_physical_size_or_why_not() {
    admit_live_peer();
    crate::platform::use_session_folders();
    crate::platform::serve_integrations(&crate::ProcessLanguage::default())
        .expect("the session integrations");
    crate::platform::wait_for_integrations();
    let session = crate::platform::backend_registry()
        .expect("a backend for this session")
        .select(None)
        .expect("the session backend opens");
    let outputs = session.snapshot().expect("the session reads").outputs;
    assert!(!outputs.is_empty(), "the session has an output");
    let backend = session.id().as_str();
    for output in outputs {
        println!("{backend} {}: {:?}", output.name, output.physical_size);
        match output.physical_size {
            PhysicalSize::Reported {
                width_mm,
                height_mm,
            } => assert!(width_mm > 0 && height_mm > 0, "{}", output.name),
            PhysicalSize::Unknown(reason) => assert!(
                reason != PhysicalUnknown::Unsupported || backend == "kwin_wayland",
                "{backend} has a physical size source: {}",
                output.name
            ),
        }
    }
}

/// A portrait output of the live session gets `row` as a pending suggestion when the
/// session starts, and the session applies nothing by itself.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn layout_suggestions_live_offers_row_for_a_portrait_output_and_applies_nothing() {
    let dir = tempfile::tempdir().expect("temporary directory");
    admit_live_peer();
    crate::platform::use_session_folders();
    crate::platform::serve_integrations(&crate::ProcessLanguage::default())
        .expect("the session integrations");
    crate::platform::wait_for_integrations();
    let registry = crate::platform::backend_registry().expect("a backend for this session");
    let (app, _) =
        crate::wiring::App::load_with_registry(dir.path().join("tessera.yml"), "en", &registry)
            .expect("the session loads");
    let report = app.layout_suggestion_report();
    println!("{report:#}");
    let outputs = report.as_array().expect("one entry per output");
    let portrait: Vec<_> = outputs
        .iter()
        .filter(|output| output["class"] == "portrait")
        .collect();
    if portrait.is_empty() {
        tessera_backend_test_support::live_session::skip(
            "layout_suggestions_live_offers_row_for_a_portrait_output_and_applies_nothing",
            &format!("the session has no portrait output (rotate one first): {report}"),
        );
        return;
    }
    // The report offers a layout only while it differs from the current one, so a
    // pending `row` also shows the suggestion was not applied.
    for output in portrait {
        assert_eq!(output["suggestion"], "row", "{output}");
    }
}
