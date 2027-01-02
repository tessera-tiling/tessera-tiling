// SPDX-License-Identifier: GPL-3.0-or-later
//! `hide-tiled`: tiled windows lose their title bar and border, floating
//! windows keep theirs, and turning the preference off gives them back.

use crate::window_decorations::common::{self, apply_change, count};
use crate::window_decorations::fake::{EXTENTS, id, inside};
use crate::window_decorations::fixture::{
    HIDE_TILED, KEEP, fixture, fixture_with, hides, restores,
};
use tessera_app::wiring::{Input, preferences_model};
use tessera_backend::{DecorationRefusal, FrameExtents};
use tessera_core::Command;
use tessera_core::conciliation::Correction;
use tessera_settings::WindowDecorations;
use tessera_ui::PreferencesChange;
use tessera_ui::preferences::DecorationsSupport;

#[test]
fn hide_tiled_hides_only_tiled_windows() {
    let mut fx = fixture(HIDE_TILED);

    fx.tick();
    fx.tick();

    let calls = fx.decor.calls();
    assert_eq!(
        hides(&calls),
        vec![1, 2],
        "only the tiled windows: {calls:?}"
    );
    assert!(fx.decor.is_hidden(id(1)) && fx.decor.is_hidden(id(2)));
    assert!(
        !fx.decor.is_hidden(id(3)),
        "the floating window keeps its bar"
    );
    assert_eq!(
        restores(&calls),
        vec![3],
        "the floating window is only asked to keep (recover) its decorations"
    );
}

#[test]
fn a_window_that_starts_floating_gets_its_decorations_back() {
    let mut fx = fixture(HIDE_TILED);
    fx.tick();
    fx.tick();
    assert!(fx.decor.is_hidden(id(1)));
    fx.decor.take();

    // Window 1 is the active one: the user floats it.
    fx.session
        .handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .result
        .map(drop)
        .unwrap();
    fx.tick();

    let calls = fx.decor.calls();
    assert_eq!(restores(&calls), vec![1], "{calls:?}");
    assert!(hides(&calls).is_empty(), "{calls:?}");
    assert!(!fx.decor.is_hidden(id(1)));
    assert_eq!(fx.window(id(1)).extents, Some(EXTENTS));
    assert!(fx.decor.is_hidden(id(2)), "the tiled window stays bare");

    // Tiled again, it loses them again.
    fx.decor.take();
    fx.session
        .handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .result
        .map(drop)
        .unwrap();
    fx.tick();
    assert_eq!(hides(&fx.decor.calls()), vec![1]);
}

#[test]
fn a_bare_window_that_leaves_tiling_keeps_its_frame_inside_the_tile() {
    let mut fx = fixture(HIDE_TILED);
    for _ in 0..4 {
        fx.tick();
    }
    // Hidden, the client fills the whole tile and the frame is the client.
    let tile = fx.window(id(1)).frame;
    assert_eq!(fx.window(id(1)).extents, Some(FrameExtents::default()));
    assert_eq!(fx.window(id(1)).client, tile);
    fx.decor.take();

    // Window 1 is the active one: the user floats it.
    fx.session
        .handle(tessera_app::wiring::Input::Command(Command::ToggleFloat))
        .result
        .map(drop)
        .unwrap();
    fx.tick();
    fx.tick();

    let window = fx.window(id(1));
    assert_eq!(window.extents, Some(EXTENTS), "the decorations are back");
    assert_eq!(
        window.frame, tile,
        "the frame stays on the tile, the client shrinks inside it"
    );
    assert_eq!(window.client, inside(tile, EXTENTS));
}

#[test]
fn turning_tiling_off_keeps_every_bare_window_inside_its_tile() {
    let mut fx = fixture(HIDE_TILED);
    for _ in 0..4 {
        fx.tick();
    }
    let tiles = [fx.window(id(1)).frame, fx.window(id(2)).frame];
    fx.decor.take();

    fx.session
        .handle(tessera_app::wiring::Input::Command(Command::ToggleTiling))
        .result
        .map(drop)
        .unwrap();
    fx.tick();
    fx.tick();

    for (window, tile) in [1, 2].into_iter().zip(tiles) {
        let info = fx.window(id(window));
        assert_eq!(info.extents, Some(EXTENTS), "window {window} is decorated");
        assert_eq!(info.frame, tile, "window {window} stays inside its tile");
    }
}

#[test]
fn turning_the_preference_off_restores_every_window() {
    let mut fx = fixture_with(HIDE_TILED, |shared, _| {
        // No floating rule matches: all three windows are tiled.
        shared.metadata.lock().unwrap().clear();
    });
    fx.tick();
    fx.tick();
    assert_eq!(hides(&fx.decor.take()), vec![1, 2, 3]);

    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowDecorations(WindowDecorations::Keep),
    )
    .unwrap();

    let calls = fx.decor.take();
    assert_eq!(calls, vec!["restore:1,2,3".to_owned()], "one batch");
    for window in [1, 2, 3] {
        assert!(!fx.decor.is_hidden(id(window)));
        assert_eq!(fx.window(id(window)).extents, Some(EXTENTS));
    }
    assert_eq!(
        fx.session
            .config()
            .preferences()
            .unwrap()
            .window_decorations,
        WindowDecorations::Keep
    );
    // Nothing is asked again afterwards.
    for _ in 0..10 {
        fx.tick();
    }
    assert!(fx.decor.calls().is_empty(), "{:?}", fx.decor.calls());
}

#[test]
fn zero_extents_replan_the_tile_through_the_conciliator() {
    let mut fx = fixture(KEEP);
    fx.tick();
    fx.tick();
    // The tiled windows sit in their tiles, decorated.
    let tile = fx.window(id(1)).frame;
    let decorated_client = fx.window(id(1)).client;
    assert_eq!(decorated_client, inside(tile, EXTENTS));
    fx.shared.take();

    apply_change(
        &mut fx.session,
        PreferencesChange::SetWindowDecorations(WindowDecorations::HideTiled),
    )
    .unwrap();
    // Hidden, the frame shrinks to the client: the tile is no longer filled.
    assert_eq!(fx.window(id(1)).frame, decorated_client);
    assert_eq!(fx.window(id(1)).extents, Some(FrameExtents::default()));

    fx.tick();

    assert!(
        fx.session
            .last_reconciliation()
            .corrections
            .contains(&Correction::RequestFrame {
                window: id(1),
                frame: tile,
                movement: None,
            }),
        "the conciliator asks for the tile again: {:?}",
        fx.session.last_reconciliation()
    );
    let log = fx.shared.take();
    assert_eq!(
        count(
            &log,
            &format!(
                "geometry:1:{},{},{}x{}",
                tile.x(),
                tile.y(),
                tile.width(),
                tile.height()
            )
        ),
        1,
        "{log:?}"
    );
    // The client area grows into the whole tile.
    assert_eq!(fx.window(id(1)).frame, tile);
    assert_eq!(fx.window(id(1)).client, tile);
}

#[test]
fn the_preferences_report_why_tiled_windows_keep_their_decorations() {
    let mut fx = fixture_with(HIDE_TILED, |_, decor| {
        decor
            .refuse
            .lock()
            .unwrap()
            .insert(id(1), DecorationRefusal::ClientSide);
    });
    fx.tick();

    for locale in tessera_i18n::shipped_locales() {
        fx.session
            .handle(Input::Language(locale.into()))
            .result
            .unwrap();
        let model = preferences_model(&fx.session);
        assert_eq!(
            model.general.window_decorations,
            WindowDecorations::HideTiled
        );
        let DecorationsSupport::Supported { refusals } = model.general.decorations_support else {
            panic!("{locale}: the adapter has the facet");
        };
        assert_eq!(refusals.len(), 1, "{locale}: {refusals:?}");
        let localizer = tessera_i18n::Localizer::with_locale(locale);
        let mut args = tessera_i18n::FluentArgs::new();
        args.set("count", 1.0);
        assert!(
            refusals[0]
                .contains(&localizer.text_with("ui-decorations-refused-client-side", &args,)),
            "{locale}: {:?}",
            refusals[0]
        );
    }
}
#[test]
fn a_backend_without_the_facet_offers_no_choice() {
    let mut fx = common::fixture(HIDE_TILED);
    fx.session.handle(Input::Tick).result.unwrap();
    assert_eq!(
        preferences_model(&fx.session).general.decorations_support,
        DecorationsSupport::Unsupported
    );
    // And shutting down has nothing to restore.
    fx.session.handle(Input::Shutdown).result.unwrap();
}
