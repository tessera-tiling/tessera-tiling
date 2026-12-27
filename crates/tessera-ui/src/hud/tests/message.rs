// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::BTreeSet;

use tessera_i18n::{FluentArgs, FluentBundle, FluentResource};

use tessera_core::layout::LayoutId;
use tessera_core::overflow::OverflowPolicy;
use tessera_i18n::Localizer;

use super::super::*;
use crate::preferences::layout_label;
use crate::toolkit::component::{Level, TextArg};
use crate::toolkit::tray::message_text;

/// A catalog whose counts pick a plural form by category, as a translator may write them.
const PLURAL_CATALOG: &str = "\
hud-window-count = { $count ->
    [one] one window
   *[other] { $count } windows
}
hud-mcp-agent-changed = { $count ->
    [one] one agent
   *[other] { $count } agents
}
";

/// The Fluent arguments the tree gives `message`'s catalog text.
fn args_of<'a>(message: HudMessage<'a>, localizer: &Localizer) -> FluentArgs<'a> {
    let mut args = FluentArgs::new();
    for (name, arg) in message_text(message).args {
        match arg {
            TextArg::Count(count) => args.set(name, count),
            TextArg::Text(nested) => args.set(name, nested.resolve(localizer)),
            TextArg::Data(data) => args.set(name, data),
            TextArg::Shortcut(data) => args.set(name, data),
            TextArg::Lines(lines) => args.set(
                name,
                lines
                    .iter()
                    .map(|line| line.resolve(localizer))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
        }
    }
    args
}

/// `message` rendered by `catalog` instead of a shipped one.
fn render_in(catalog: &str, message: HudMessage<'_>) -> String {
    let localizer = Localizer::with_locale("en");
    let mut bundle = FluentBundle::new(vec!["en".parse().expect("a language id")]);
    bundle.set_use_isolating(false);
    bundle
        .add_resource(FluentResource::try_new(catalog.to_owned()).expect("the fixture parses"))
        .expect("no duplicate ids");
    let pattern = bundle
        .get_message(message.message().as_str())
        .and_then(|message| message.value())
        .expect("the fixture holds the message");
    let mut errors = Vec::new();
    let text = bundle
        .format_pattern(pattern, Some(&args_of(message, &localizer)), &mut errors)
        .into_owned();
    assert!(errors.is_empty(), "{errors:?}");

    text
}

#[test]
fn a_count_selects_the_plural_form_of_its_catalog() {
    assert_eq!(
        render_in(PLURAL_CATALOG, HudMessage::WindowCount(1)),
        "one window"
    );
    assert_eq!(
        render_in(PLURAL_CATALOG, HudMessage::WindowCount(3)),
        "3 windows"
    );
    assert_eq!(
        render_in(PLURAL_CATALOG, HudMessage::McpAgentsChanged(1)),
        "one agent"
    );
    assert_eq!(
        render_in(PLURAL_CATALOG, HudMessage::McpAgentsChanged(2)),
        "2 agents"
    );
}

/// Samples for the message catalog and severity contract.
fn one_of_each() -> Vec<HudMessage<'static>> {
    vec![
        HudMessage::TilingLeftOff,
        HudMessage::LayoutChanged(LayoutId::Tall),
        HudMessage::LayoutChangedIn {
            layout: LayoutId::Tall,
            detail: "Work · 2 windows",
        },
        HudMessage::CardDetail {
            place: "Work",
            windows: "2 windows",
        },
        HudMessage::SizesUnsaved,
        HudMessage::WriteRefused,
        HudMessage::ShortcutKeysHeld,
        HudMessage::FirstArrangementFailed,
        HudMessage::SeeDiagnostics,
        HudMessage::RefusedShortcuts(3),
        HudMessage::IgnoredSettings(3),
        HudMessage::StartupProblems(3),
        HudMessage::PresentationProblems(3),
        HudMessage::Problems(3),
        HudMessage::CardLayout,
        HudMessage::ScopeChanged("Global"),
        HudMessage::ArrangementChanged("Shared"),
        HudMessage::GeometryAdjusted {
            requested: "100x100",
            effective: "98x100",
        },
        HudMessage::GeometryRejected {
            layout: LayoutId::Grid,
        },
        HudMessage::WindowCount(2),
        HudMessage::WindowNotPlaced { app: "xterm" },
        HudMessage::McpAgentsChanged(1),
        HudMessage::OverflowApplied {
            policy: OverflowPolicy::Float,
            window: "Editor",
        },
        HudMessage::ShortcutNeedsAccessibility {
            path: "System Settings",
        },
        HudMessage::SizeLimitFloated { window: "Settings" },
        HudMessage::WindowsDoNotFit { output: "DP-1" },
        HudMessage::MinimumSizeDoesNotFit { output: "DP-1" },
        HudMessage::ResizeClamped { window: "Settings" },
        HudMessage::Reorganized(3),
        HudMessage::ReorganizedNothing,
        HudMessage::ArrangeTray,
        HudMessage::WindowsUnavailable,
        HudMessage::WindowsEmpty,
        HudMessage::WindowsAlready,
        HudMessage::WindowsRestored,
        HudMessage::ReorganizedReturned { windows: "Editor" },
        HudMessage::ReorganizedWaiting { windows: "Editor" },
        HudMessage::ReorganizedBlocked {
            output: "DP-1",
            reason: "too small",
        },
        HudMessage::PermissionRevoked,
        HudMessage::PermissionGranted,
        HudMessage::FirstArrangement { key: "Alt+Shift+/" },
        HudMessage::FocusFollowsMouseChanged(true),
        HudMessage::FocusFollowsMouseChanged(false),
        HudMessage::TilingSwitched(true),
        HudMessage::TilingSwitched(false),
        HudMessage::NewWindowsToMainChanged(true),
        HudMessage::NewWindowsToMainChanged(false),
        HudMessage::PresentationModeChanged(true),
        HudMessage::PresentationModeChanged(false),
        HudMessage::RuleSaved { app: "Editor" },
        HudMessage::RuleNotSaved,
        HudMessage::MonitorOutsideScope,
        HudMessage::ScratchpadEmpty,
        HudMessage::WindowMaximumChanged(3),
        HudMessage::ScratchpadAssigned { app: "Editor" },
        HudMessage::ZoomToggled(true),
        HudMessage::ZoomToggled(false),
        HudMessage::NewVersion {
            version: "2.0.0",
            running: "1.0.0",
        },
        HudMessage::LayoutSuggestion {
            output: "DP-1",
            layout: LayoutId::Centered,
        },
        HudMessage::ProfileSwitched(Some("evening")),
        HudMessage::ProfileSwitched(None),
    ]
}

/// An exhaustive oracle: a new variant needs both a severity and a sample below.
fn expected_level(message: HudMessage<'_>) -> Level {
    match message {
        HudMessage::SizesUnsaved
        | HudMessage::WriteRefused
        | HudMessage::ShortcutKeysHeld
        | HudMessage::FirstArrangementFailed
        | HudMessage::RefusedShortcuts(_)
        | HudMessage::StartupProblems(_)
        | HudMessage::PresentationProblems(_)
        | HudMessage::Problems(_)
        | HudMessage::GeometryRejected { .. }
        | HudMessage::WindowsUnavailable
        | HudMessage::PermissionRevoked
        | HudMessage::ShortcutNeedsAccessibility { .. } => Level::Failure,
        HudMessage::IgnoredSettings(_)
        | HudMessage::WindowNotPlaced { .. }
        | HudMessage::SizeLimitFloated { .. }
        | HudMessage::WindowsDoNotFit { .. }
        | HudMessage::MinimumSizeDoesNotFit { .. }
        | HudMessage::ReorganizedWaiting { .. }
        | HudMessage::ReorganizedBlocked { .. }
        | HudMessage::RuleNotSaved => Level::Warning,
        HudMessage::TilingLeftOff
        | HudMessage::FirstArrangement { .. }
        | HudMessage::LayoutChanged(_)
        | HudMessage::LayoutChangedIn { .. }
        | HudMessage::CardDetail { .. }
        | HudMessage::SeeDiagnostics
        | HudMessage::CardLayout
        | HudMessage::ScopeChanged(_)
        | HudMessage::ArrangementChanged(_)
        | HudMessage::GeometryAdjusted { .. }
        | HudMessage::WindowCount(_)
        | HudMessage::McpAgentsChanged(_)
        | HudMessage::OverflowApplied { .. }
        | HudMessage::ResizeClamped { .. }
        | HudMessage::Reorganized(_)
        | HudMessage::ReorganizedNothing
        | HudMessage::ArrangeTray
        | HudMessage::WindowsEmpty
        | HudMessage::WindowsAlready
        | HudMessage::WindowsRestored
        | HudMessage::ReorganizedReturned { .. }
        | HudMessage::PermissionGranted
        | HudMessage::FocusFollowsMouseChanged(_)
        | HudMessage::TilingSwitched(_)
        | HudMessage::NewWindowsToMainChanged(_)
        | HudMessage::PresentationModeChanged(_)
        | HudMessage::RuleSaved { .. }
        | HudMessage::MonitorOutsideScope
        | HudMessage::ScratchpadEmpty
        | HudMessage::WindowMaximumChanged(_)
        | HudMessage::ScratchpadAssigned { .. }
        | HudMessage::ZoomToggled(_)
        | HudMessage::NewVersion { .. }
        | HudMessage::LayoutSuggestion { .. }
        | HudMessage::ProfileSwitched(_) => Level::Info,
    }
}

#[test]
fn every_hud_message_draws_the_sign_of_its_severity() {
    let en = Localizer::with_locale("en");
    for message in one_of_each() {
        let expected = expected_level(message);
        let notice = HudNotice::new(message, &en);
        let tree = Hud::tree(&notice);
        let parts = crate::toolkit::hud::HudParts::of(&tree).expect("notice card");
        assert_eq!(notice.level, expected, "{message:?}");
        assert_eq!(
            parts.sign(),
            (expected != Level::Info).then_some(expected),
            "{message:?}"
        );
    }
}

/// [`HUD_IDS`] is what the variants render plus the window title and the frames that say who
/// speaks and how bad it is, and the catalog
/// holds no other `hud-*` id: a message that bypasses [`HudMessage`], as
/// `hud-overflow-applied` did, fails here.
#[test]
fn hud_ids_are_what_the_variants_render_and_the_catalog_holds() {
    let rendered: BTreeSet<&str> = one_of_each()
        .iter()
        .map(|message| message.message().as_str())
        .chain([
            "hud-window-title",
            "hud-spoken",
            "hud-spoken-warning",
            "hud-spoken-error",
            "hud-notified-error",
        ])
        .collect();
    let listed: BTreeSet<&str> = HUD_IDS.iter().copied().collect();
    let catalog: BTreeSet<&str> = tessera_i18n::manifest::catalog_ids_with_prefix("hud-")
        .into_iter()
        .collect();

    assert_eq!(HUD_IDS.len(), listed.len(), "HUD_IDS repeats an id");
    assert_eq!(listed, rendered, "HUD_IDS and the variants disagree");
    assert_eq!(listed, catalog, "HUD_IDS and the catalog disagree");
}

/// Every variant puts the values it carries in the text, in each shipped
/// locale: an argument bound to the wrong or an empty value is missing here.
#[test]
fn every_message_formats_its_arguments_in_both_locales() {
    let cases: [(HudMessage<'_>, &[&str]); 20] = [
        (HudMessage::Reorganized(7), &["7"]),
        (
            HudMessage::ReorganizedReturned { windows: "Editor" },
            &["Editor"],
        ),
        (
            HudMessage::ReorganizedWaiting { windows: "Editor" },
            &["Editor"],
        ),
        (HudMessage::WindowsDoNotFit { output: "DP-1" }, &["DP-1"]),
        (
            HudMessage::MinimumSizeDoesNotFit { output: "DP-1" },
            &["DP-1"],
        ),
        (
            HudMessage::ReorganizedBlocked {
                output: "DP-1",
                reason: "too small",
            },
            &["DP-1", "too small"],
        ),
        (
            HudMessage::LayoutChangedIn {
                layout: LayoutId::Tall,
                detail: "Work-detail",
            },
            &["Work-detail"],
        ),
        (
            HudMessage::CardDetail {
                place: "Work-place",
                windows: "Work-windows",
            },
            &["Work-place", "Work-windows"],
        ),
        (HudMessage::ScopeChanged("Scope-name"), &["Scope-name"]),
        (
            HudMessage::ArrangementChanged("Arrangement-name"),
            &["Arrangement-name"],
        ),
        (
            HudMessage::GeometryAdjusted {
                requested: "100x100",
                effective: "98x100",
            },
            &["100x100", "98x100"],
        ),
        (HudMessage::WindowCount(7), &["7"]),
        (HudMessage::WindowNotPlaced { app: "xterm" }, &["xterm"]),
        (HudMessage::McpAgentsChanged(3), &["3"]),
        (HudMessage::WindowMaximumChanged(3), &["3"]),
        (
            HudMessage::ScratchpadAssigned { app: "Editor" },
            &["Editor"],
        ),
        (
            HudMessage::OverflowApplied {
                policy: OverflowPolicy::Float,
                window: "Editor",
            },
            &["Editor"],
        ),
        (
            HudMessage::SizeLimitFloated { window: "Settings" },
            &["Settings"],
        ),
        (
            HudMessage::ResizeClamped { window: "Settings" },
            &["Settings"],
        ),
        (
            HudMessage::ProfileSwitched(Some("Evening-profile")),
            &["Evening-profile"],
        ),
    ];
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        for (message, values) in &cases {
            // Fluent isolates each argument in direction marks; the values stay in order.
            let text = hud_text(*message, &localizer).replace(['\u{2068}', '\u{2069}'], "");
            for value in *values {
                assert!(
                    text.contains(value),
                    "{locale}: {message:?} lost {value:?} in {text:?}"
                );
            }
        }
    }
}

/// The layout a message names appears in the text under its translated name,
/// in each shipped locale. An empty or wrong binding fails here.
#[test]
fn a_named_layout_is_in_the_text_in_both_locales() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        for layout in LayoutId::ALL {
            let label = layout_label(layout, &localizer);
            assert!(!label.is_empty(), "{locale}: {layout:?} has no label");
            for message in [
                HudMessage::LayoutChanged(layout),
                HudMessage::LayoutChangedIn {
                    layout,
                    detail: "Work-detail",
                },
                HudMessage::GeometryRejected { layout },
            ] {
                // Fluent isolates each argument in direction marks; the values stay in order.
                let text = hud_text(message, &localizer).replace(['\u{2068}', '\u{2069}'], "");
                assert!(
                    text.contains(&label),
                    "{locale}: {message:?} lost {label:?} in {text:?}"
                );
            }
        }
    }
}

/// The state of the shortcut reaches the text. Each state reads as its own
/// message.
#[test]
fn the_focus_follows_mouse_state_reads_as_its_own_message() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        assert_eq!(
            hud_text(HudMessage::FocusFollowsMouseChanged(true), &localizer),
            localizer.text("hud-focus-follows-mouse-on")
        );
        assert_eq!(
            hud_text(HudMessage::FocusFollowsMouseChanged(false), &localizer),
            localizer.text("hud-focus-follows-mouse-off")
        );
    }
}
