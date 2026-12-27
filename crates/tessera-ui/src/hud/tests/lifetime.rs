// SPDX-License-Identifier: GPL-3.0-or-later
use std::time::Duration;

use tessera_core::geometry::Rect;

use crate::hud::{HudGeneration, HudLoad, expiry_after, screen_holds_work_area, session_placement};
use crate::provider::{Platform, UiSessionFacts};

#[test]
fn only_the_newest_announcement_can_expire_the_card() {
    let generation = HudGeneration::default();
    let timer = generation.clone();
    let first = generation.restart();
    let second = generation.restart();
    assert!(!timer.is_current(first));
    assert!(timer.is_current(second));
}

#[test]
fn empty_input_expires_and_an_infinite_notice_does_not() {
    assert_eq!(expiry_after(None), Some(Duration::from_millis(1)));
    assert_eq!(expiry_after(Some(Duration::MAX)), None);
    assert_eq!(expiry_after(Some(Duration::ZERO)), Some(Duration::ZERO));
}

#[test]
fn a_failed_surface_never_loads_again() {
    let load = HudLoad::default();
    assert_eq!(load.attempt(|| None::<u32>), None);
    assert_eq!(load.attempt(|| Some(2)), None);
    let fresh = HudLoad::default();
    assert_eq!(fresh.attempt(|| Some(2)), Some(2));
}

#[test]
fn an_overlapping_screen_does_not_hold_a_midpoint_in_the_gap() {
    let work = Rect::new(90, 10, 60, 80).unwrap();
    let left = Rect::new(0, 0, 100, 100).unwrap();
    let right = Rect::new(140, 0, 100, 100).unwrap();
    assert!(!screen_holds_work_area(left, work));
    assert!(!screen_holds_work_area(right, work));
    assert!(screen_holds_work_area(
        right,
        Rect::new(110, 10, 60, 80).unwrap()
    ));
}

#[test]
fn a_gnome_alias_in_a_desktop_list_has_no_layer_surface() {
    use crate::hud::HudPlacement;
    let facts = UiSessionFacts::new(Platform::Linux).with_session_type(Some("WAYLAND"));
    assert_eq!(
        session_placement(&facts.with_desktop(Some("ubuntu: GnoME "))),
        HudPlacement::Unsupported
    );
    assert_eq!(
        session_placement(&facts.with_desktop(Some("Plasma"))),
        HudPlacement::Surface
    );
}

#[test]
fn hud_placement_per_session() {
    use crate::hud::{HudPlacement, UNOPENED_WINDOW};
    let placement = |os, desktop, session| {
        session_placement(
            &UiSessionFacts::new(os)
                .with_desktop(desktop)
                .with_session_type(session),
        )
    };
    let windowed = HudPlacement::WindowManager(UNOPENED_WINDOW);
    for desktop in [None, Some("GNOME"), Some("KDE"), Some("ubuntu:GNOME")] {
        assert_eq!(
            placement(Platform::Linux, desktop, Some("x11")),
            windowed,
            "X11: {desktop:?}"
        );
    }
    for desktop in ["KDE", "Hyprland", "Sway", "labwc", "niri"] {
        assert_eq!(
            placement(Platform::Linux, Some(desktop), Some("wayland")),
            HudPlacement::Surface,
            "Wayland: {desktop}"
        );
    }
    for desktop in [None, Some("GNOME"), Some("ubuntu:GNOME")] {
        assert_eq!(
            placement(Platform::Linux, desktop, Some("wayland")),
            HudPlacement::Unsupported,
            "Wayland: {desktop:?}"
        );
    }
    for session in [None, Some("tty")] {
        assert_eq!(
            placement(Platform::Linux, Some("KDE"), session),
            HudPlacement::Unsupported,
            "Session: {session:?}"
        );
    }
    for os in [Platform::MacOs, Platform::Windows] {
        assert_eq!(placement(os, None, None), windowed, "OS: {os:?}");
    }
}
