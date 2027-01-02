// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;
#[test]
fn card_motion_tracks_each_show() {
    let mut state = State::default();
    crate::runtime::check_card_motion(tessera_ui::hud::HudPlacement::Surface, |shared| {
        for queued in shared.take_queue() {
            if let Queued::Cmd(command) = queued {
                let _ = apply(&mut state, command);
            }
        }
        let slot = state.slots.values().next().expect("one card");
        (slot.view.clone(), slot.deadline.expect("the card expires"))
    });
}

/// The card never takes the keyboard or a click: the focused window keeps both.
#[test]
fn overlay_is_click_through_and_never_takes_the_keyboard() {
    let settings = overlay_settings();
    assert!(
        settings.events_transparent,
        "a click reaches the window below"
    );
    assert!(
        matches!(settings.keyboard_interactivity, KeyboardInteractivity::None),
        "the focused window keeps the keyboard"
    );
    assert!(
        matches!(settings.layer, Layer::Overlay),
        "the card floats above the windows it announces"
    );
}

#[test]
fn a_button_takes_pointer_input_without_the_keyboard() {
    let input = tessera_ui::hud::HudInput::default();
    input.bind(Arc::new(|_| {}));
    let card = tessera_ui::working_set::Card {
        title: "Work".into(),
        placed: 1,
        total: 2,
        lines: vec![],
        action: Some("Cancel".into()),
        close: None,
        speak: true,
    };
    let press = input.arm(&card.tree());
    let view = HudView {
        labels: press.labels(&tessera_i18n::Localizer::with_locale("en")),
        press,
        ..plain_card()
    };
    let mut state = State::default();
    let Message::NewLayerShell { settings, id } = open_card(&mut state, 7, view, Instant::now())
    else {
        panic!("a card opens a layer surface");
    };
    assert_eq!(state.windows[&id], 7);
    let slot = state.slots.get_mut(&7).unwrap();
    slot.size = Some(iced::Size::new(1024.0, 768.0));
    assert!(pointer_rect(slot).is_some());
    assert!(matches!(
        settings.keyboard_interactivity,
        KeyboardInteractivity::None
    ));
}

fn plain_card() -> HudView {
    HudView {
        labels: vec![],
        speak: true,
        reduced_motion: false,
        press: Default::default(),
        said: "Tessera: Layout one".to_string(),
        title: "Layout one".to_string(),
        sign: None,
        sign_picture: None,
        scale: 1.0,
        direction: tessera_i18n::TextDirection::Ltr,
        detail: None,
        thumbnail: None,
        comparison: None,
        card: tessera_ui::hud::HUD_CARD,
    }
}

#[test]
fn show_opens_one_surface_per_card_and_destroy_closes_it() {
    let view = plain_card();
    let mut state = State::default();
    assert!(apply(&mut state, HudCommand::Show(7, Box::new(view.clone()))).is_some());
    assert!(
        apply(&mut state, HudCommand::Show(7, Box::new(view))).is_none(),
        "the second show draws on the surface already open"
    );
    assert_eq!(state.slots.len(), 1);
    assert!(apply(&mut state, HudCommand::Destroy(7)).is_some());
    assert!(state.slots.is_empty() && state.windows.is_empty());
}

/// The timer of this host takes a card away and stands still between its fade and its end.
#[test]
fn a_card_arms_the_timer_that_takes_it_away() {
    let shared = Shared::new();
    let mut state = State::default();
    assert_eq!(due(&state, &shared), None, "nothing is on the screen");
    let _ = apply(&mut state, HudCommand::Show(7, Box::new(plain_card())));
    let _ = apply(
        &mut state,
        HudCommand::SetTimeout(7, Duration::from_secs(8)),
    );
    let slot = state.slots.get_mut(&7).expect("the card");
    let end = slot.deadline;
    let fades = due(&state, &shared).expect("the fade needs frames").at;
    assert!(Some(fades) < end);
    let slot = state.slots.get_mut(&7).expect("the card");
    slot.shown = Instant::now()
        .checked_sub(Duration::from_secs(5))
        .expect("past the fade");
    assert_eq!(due(&state, &shared).map(|timer| timer.at), end);
}

/// A window command is reported, never dropped without a word.
#[test]
fn a_window_command_is_reported_as_refused() {
    let message = refused_pane(&crate::shell::PaneCommand::Show {
        key: 1,
        parent: None,
        size: (1, 1),
        dark: false,
        items: Vec::new(),
    });
    assert!(message.contains("cannot show a window"), "{message}");
}

#[test]
fn a_closed_card_cannot_activate_the_guide() {
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let model = tessera_ui::PreferencesModel::new(&localizer);
    let panel = tessera_ui::panel::Panel::build(&model, &localizer, 2, 3, "tall", [10, 132, 255]);
    let canvas = panel.scene(&[]);
    let button = crate::a11y::guide(&panel.title, &canvas, true).focus;
    let guide = window::Id::unique();
    let mut state = State {
        guide: Some(crate::shell::guide::GuideWindow::new(
            guide,
            panel.title,
            canvas,
            tessera_ui::hud::HUD_CARD,
        )),
        ..State::default()
    };
    let shared = Shared::new();
    for (window, actions) in [(window::Id::unique(), 0), (guide, 1)] {
        shared.send_action(
            window,
            accesskit::ActionRequest {
                action: accesskit::Action::Click,
                target_tree: accesskit::TreeId::ROOT,
                target_node: button,
                data: None,
            },
        );
        let tick = Message::Tick;
        assert_eq!(update(&mut state, tick, &shared).units(), actions);
    }
}
