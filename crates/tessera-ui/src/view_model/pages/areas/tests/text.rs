// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::*;
use crate::preferences::*;
use tessera_i18n::Localizer;

fn window(title: Option<&str>) -> AreaWindow {
    AreaWindow {
        window: tessera_core::layout::WindowId::new(1),
        app: "term".into(),
        app_name: "term".into(),
        title: title.map(str::to_owned),
        area: 0,
        state: crate::preferences::PlacementState::Tiled,
        main_pane: false,
        sticky: false,
        scratchpad: false,
        zoomed: false,
        output: None,
    }
}

#[test]
fn texts_interpolate_their_arguments_in_every_locale() {
    let moved = AreaMoveOutcome {
        moved: 2,
        failed: 0,
        destination: 1,
        app: None,
    };
    let card = AreaCard {
        area: 0,
        name: "One".into(),
        here: false,
        layout: tessera_core::layout::LayoutId::Floating,
        tiled: 1,
        floating: 2,
    };
    for locale in ["en", "pt-BR"] {
        let l = Localizer::with_locale(locale);
        let label = window(Some("vim")).label("Two", &l);
        assert!(
            label.contains("vim") && label.contains("Two"),
            "{locale}: {label}"
        );
        let title = group_title("Two", 7, &l);
        assert!(
            title.contains("Two") && title.contains('7'),
            "{locale}: {title}"
        );
        let selected = selection_text(5, 3, &l);
        assert!(
            selected.contains('5') && selected.contains('3'),
            "{locale}: {selected}"
        );
        let message = moved.message("Two", &l);
        assert!(
            message.contains("Two") && message.contains('2'),
            "{locale}: {message}"
        );
        let counts = card.counts(&l);
        assert!(counts.contains('3'), "{locale}: {counts}");
    }
}

#[test]
fn row_state_names_floating_and_organized() {
    let l = Localizer::with_locale("en");
    let mut row = window(None);
    assert_eq!(row.state_text(&l), "Arranged");
    row.state = crate::preferences::PlacementState::Floating;
    assert_eq!(row.state_text(&l), "Floating");
}

#[test]
fn empty_list_says_search_or_area_with_its_own_hint() {
    let l = Localizer::with_locale("en");
    assert_eq!(empty_list_text(true, &l), "No window matches the filter");
    assert_eq!(
        empty_list_hint(true, &l),
        "Clear the filter to see all windows."
    );
    assert_eq!(empty_list_text(false, &l), "No windows here");
    assert_eq!(
        empty_list_hint(false, &l),
        l.text(super::super::text::EMPTY_HINT.as_str())
    );
}

#[test]
fn card_marks_only_the_area_the_session_is_on() {
    let l = Localizer::with_locale("en");
    let mut card = AreaCard {
        area: 0,
        name: "One".into(),
        here: false,
        layout: tessera_core::layout::LayoutId::Floating,
        tiled: 0,
        floating: 0,
    };
    assert_eq!(card.here_text(&l), None);
    card.here = true;
    assert_eq!(card.here_text(&l).as_deref(), Some("You are here"));
}

#[test]
fn listed_windows_says_why_there_are_none() {
    let l = Localizer::with_locale("en");
    let (rows, why) = listed_windows(OpenWindows::Listed(Vec::new()), &l);
    assert!(rows.is_empty() && why.is_none());
    let (_, why) = listed_windows(OpenWindows::Unsupported, &l);
    assert_eq!(
        why.as_deref(),
        Some(l.text("ui-areas-unsupported").as_str())
    );
    let (_, why) = listed_windows(OpenWindows::Failed("boom".into()), &l);
    assert!(why.is_some_and(|text| text.contains("boom")));
}

#[test]
fn unnamed_destinations_get_the_numbered_name() {
    let l = Localizer::with_locale("en");
    let state = AreasState::new(vec![(0, "One".into())], &[], 0);
    assert_eq!(state.destination_label(0, &l), "One");
    let numbered = tessera_i18n::workspace_name(&l, 5);
    assert_eq!(state.area_label(4, &l), numbered);
    assert_eq!(state.destination_label(4, &l), numbered);
}
