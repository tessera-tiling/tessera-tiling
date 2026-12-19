// SPDX-License-Identifier: GPL-3.0-or-later
use std::collections::HashSet;
use tessera_core::observed::{Observed, Unobserved};

use tessera_core::layout::WindowId;
use tessera_core::natural_size::{DEPARTED_LIMIT, NaturalSizes, Want, decoration_want};
use tessera_core::{OutputId, Window, WorkspaceId};

const SPLASH: (u32, u32) = (300, 200);
const OWN: (u32, u32) = (900, 600);
const CLAMPED: (u32, u32) = (496, 489);

fn wid(id: u64) -> WindowId {
    WindowId::new(id)
}

/// The inventory shows none of the windows.
fn nothing() -> HashSet<WindowId> {
    HashSet::new()
}

#[test]
fn a_window_is_judged_by_the_size_it_shows_when_first_seen() {
    let mut sizes = NaturalSizes::default();

    assert_eq!(sizes.observe(wid(4), SPLASH), SPLASH);
}

#[test]
fn a_window_no_plan_reached_follows_the_size_it_grows_to() {
    let mut sizes = NaturalSizes::default();
    sizes.observe(wid(4), SPLASH);

    assert_eq!(sizes.observe(wid(4), OWN), OWN);
}

#[test]
fn a_planned_window_keeps_the_size_it_had_when_the_plan_reached_it() {
    let mut sizes = NaturalSizes::default();
    sizes.observe(wid(4), OWN);
    sizes.freeze(wid(4));

    assert_eq!(sizes.observe(wid(4), CLAMPED), OWN);
    assert_eq!(sizes.observe(wid(4), SPLASH), OWN);
}

#[test]
fn a_window_the_inventory_never_showed_has_nothing_to_freeze() {
    let mut sizes = NaturalSizes::default();
    sizes.freeze(wid(4));

    assert_eq!(sizes.observe(wid(4), CLAMPED), CLAMPED);
    assert_eq!(sizes.observe(wid(4), OWN), OWN);
}

#[test]
fn a_frozen_size_survives_the_window_leaving_the_inventory() {
    let mut sizes = NaturalSizes::default();
    sizes.observe(wid(4), OWN);
    sizes.freeze(wid(4));
    sizes.retain_alive(&nothing());

    assert_eq!(sizes.observe(wid(4), CLAMPED), OWN);
}

#[test]
fn an_unfrozen_size_is_forgotten_when_the_window_leaves() {
    let mut sizes = NaturalSizes::default();
    sizes.observe(wid(4), SPLASH);
    sizes.retain_alive(&nothing());

    assert_eq!(sizes.observe(wid(4), OWN), OWN);
}

#[test]
fn a_window_that_returned_stays_frozen_and_may_leave_again() {
    let mut sizes = NaturalSizes::default();
    sizes.observe(wid(4), OWN);
    sizes.freeze(wid(4));
    sizes.retain_alive(&nothing());
    assert_eq!(sizes.observe(wid(4), CLAMPED), OWN);

    sizes.retain_alive(&nothing());
    assert_eq!(sizes.observe(wid(4), CLAMPED), OWN);
    assert_eq!(sizes.observe(wid(4), SPLASH), OWN);
}

#[test]
fn a_window_that_stays_in_the_inventory_keeps_its_size() {
    let mut sizes = NaturalSizes::default();
    sizes.observe(wid(4), OWN);
    sizes.freeze(wid(4));
    sizes.observe(wid(5), SPLASH);
    sizes.retain_alive(&HashSet::from([wid(4), wid(5)]));

    assert_eq!(sizes.observe(wid(4), CLAMPED), OWN);
    assert_eq!(sizes.observe(wid(5), OWN), OWN);
}

#[test]
fn the_oldest_departed_size_is_forgotten_beyond_the_limit() {
    let mut sizes = NaturalSizes::default();
    for id in 0..=DEPARTED_LIMIT as u64 {
        sizes.observe(wid(id), OWN);
        sizes.freeze(wid(id));
        sizes.retain_alive(&nothing());
    }

    // The first window to leave is the one forgotten; the next one is kept.
    assert_eq!(sizes.observe(wid(0), CLAMPED), CLAMPED);
    assert_eq!(sizes.observe(wid(1), CLAMPED), OWN);
}

fn snapshot() -> Window {
    Window::new(wid(1), OutputId::new(1), WorkspaceId::new(1))
}

#[test]
fn a_tiled_window_is_hidden_only_with_hide_tiled() {
    let tiled = [OutputId::new(1)];

    assert_eq!(decoration_want(&snapshot(), true, true, &tiled), Want::Hide);
    assert_eq!(
        decoration_want(&snapshot(), false, true, &tiled),
        Want::Restore
    );
}

#[test]
fn an_untiled_window_is_restored() {
    let tiled = [OutputId::new(1)];
    let mut floating = snapshot();
    floating.model.floating_by_user = Some(true);

    assert_eq!(
        decoration_want(&floating, true, true, &tiled),
        Want::Restore
    );
    assert_eq!(
        decoration_want(&snapshot(), true, false, &tiled),
        Want::Restore
    );
    assert_eq!(
        decoration_want(&snapshot(), true, true, &[OutputId::new(2)]),
        Want::Restore
    );
}

#[test]
fn a_window_that_is_away_is_kept() {
    let tiled = [OutputId::new(1)];
    let mut fullscreen = snapshot();
    fullscreen.observed.fullscreen = Observed::Known(true);
    let mut minimized = snapshot();
    minimized.observed.minimized = Observed::Known(true);
    let mut off_space = snapshot();
    off_space.observed.off_space = Observed::Known(true);
    for away in [fullscreen, minimized, off_space] {
        assert_eq!(decoration_want(&away, true, true, &tiled), Want::Keep);
    }
}

#[test]
fn an_unread_fullscreen_minimized_or_off_space_counts_as_away() {
    let tiled = [OutputId::new(1)];
    let unread = Observed::Unknown(Unobserved::Unread);
    let mut fullscreen = snapshot();
    fullscreen.observed.fullscreen = unread;
    let mut minimized = snapshot();
    minimized.observed.minimized = unread;
    let mut off_space = snapshot();
    off_space.observed.off_space = unread;
    for away in [fullscreen, minimized, off_space] {
        assert_eq!(decoration_want(&away, true, true, &tiled), Want::Keep);
    }
}
