// SPDX-License-Identifier: GPL-3.0-or-later
//! The panel follows the session: its monitors, its workspaces and the keys held now.
use crate::panel;
use tessera_i18n::Localizer;
use tessera_ui::PreferencesModel;
use tessera_ui::panel::{Controller, Held, Panel, PanelEvent, PanelSurface, Scene};
use tessera_ui_test_support::conformance::GuidePeer;

fn commands(panel: &Panel, prefix: &str) -> Vec<String> {
    let mut found: Vec<_> = panel
        .bands
        .iter()
        .flat_map(|b| b.columns.iter().flatten())
        .flat_map(|i| i.commands.clone())
        .filter(|c| {
            c.strip_prefix(prefix)
                .is_some_and(|n| n.parse::<usize>().is_ok())
        })
        .collect();
    found.sort();
    found
}

/// The default shortcuts reach five monitors and ten workspaces.
#[test]
fn only_the_monitors_and_workspaces_of_the_session_are_listed() {
    let l = Localizer::with_locale("en");
    let panel = Panel::build(&PreferencesModel::new(&l), &l, 2, 3, "tall", [10, 132, 255]);
    assert_eq!(
        commands(&panel, "focus-screen-"),
        ["focus-screen-1", "focus-screen-2"]
    );
    assert_eq!(
        commands(&panel, "throw-screen-"),
        ["throw-screen-1", "throw-screen-2"]
    );
    assert_eq!(
        commands(&panel, "throw-space-"),
        ["throw-space-1", "throw-space-2", "throw-space-3"]
    );
}

/// What the desktop reports as held reaches the scene the peer draws, and goes with the keys.
#[test]
fn the_keys_the_desktop_reports_as_held_light_their_band() {
    let idle = panel("en");
    let chord = idle.bands[0].chord;
    assert_ne!(chord, Held::default());
    let lit = {
        let mut lit = idle.clone();
        lit.held = chord;
        lit.scene(&[])
    };
    assert_ne!(lit, idle.scene(&[]));

    let peer = GuidePeer::default();
    let mut controller = Controller::default();
    let mut shown = |event: Option<PanelEvent>| -> Scene {
        peer.events.borrow_mut().extend(event);
        controller.update(
            true,
            || Some(Box::new(peer.clone()) as Box<dyn PanelSurface>),
            || idle.clone(),
        );
        peer.scenes.borrow().last().unwrap().clone()
    };
    assert_eq!(shown(None), idle.scene(&[]));
    assert_eq!(shown(Some(PanelEvent::Held(chord))), lit);
    assert_eq!(
        shown(Some(PanelEvent::Held(Held::default()))),
        idle.scene(&[])
    );
}
