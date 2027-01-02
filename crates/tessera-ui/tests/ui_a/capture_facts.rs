// SPDX-License-Identifier: GPL-3.0-or-later
//! The facts of the session that the reference model of the previews holds.

use std::rc::Rc;

use rstest::rstest;
use tessera_i18n::Localizer;
use tessera_ui::preferences::pages::{about, integration};
use tessera_ui::preferences::{
    AboutState, DisplayServer, PreferencesModel, SessionKind, WindowManagerId, capture,
};
use tessera_ui::toolkit::component::{NodeState, Tree};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::assert_eq;

fn desktop(name: &str, display: DisplayServer) -> SessionKind {
    SessionKind::Desktop {
        desktop: Some(vec![name.to_owned()]),
        display: Some(display),
    }
}

#[rstest]
#[case::gnome(
    desktop("GNOME", DisplayServer::Wayland),
    WindowManagerId::GnomeShell,
    "~/.local/state/tessera/",
    Some("ui-integration-gnome-title")
)]
#[case::plasma(
    desktop("Plasma", DisplayServer::Wayland),
    WindowManagerId::KWin,
    "~/.local/state/tessera/",
    Some("ui-integration-script-title")
)]
#[case::xfce(
    desktop("XFCE", DisplayServer::X11),
    WindowManagerId::Named("xfwm4 (X11)".to_owned()),
    "~/.local/state/tessera/",
    None
)]
#[case::macos(
    SessionKind::MacosAqua { major: 27 },
    WindowManagerId::MacosWindowServer,
    "~/Library/Logs/Tessera/",
    None
)]
#[case::windows(
    SessionKind::Windows { major: 11 },
    WindowManagerId::Named("DWM".to_owned()),
    r"%LOCALAPPDATA%\Tessera\Logs\",
    None
)]
fn about_holds_the_log_folder_and_the_integration_of_the_session(
    #[case] session: SessionKind,
    #[case] window_manager: WindowManagerId,
    #[case] folder: &str,
    #[case] title: Option<&str>,
) {
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.about.session = session;
    model.about.window_manager = window_manager;
    capture::reference(&mut model);

    let state = AboutState::new(model.clone(), Rc::clone(&localizer));
    let tree = Tree::new(about::page(
        &NodeId::root(Surface::Preferences),
        &state,
        &model,
    ))
    .expect("about page builds");
    let shown = |wanted: &str| {
        tree.nodes().any(|node| {
            node.text
                .as_ref()
                .is_some_and(|text| text.resolve(&localizer) == wanted)
                || node.state == NodeState::Text(wanted.to_owned())
        })
    };
    assert!(shown("Tessera log"));
    assert!(shown(folder), "{folder}");
    let page = &tree.root().id;
    let group = tree.get(&integration::group_id(page));
    assert_eq!(group.is_some(), title.is_some());
    if let Some(title) = title {
        assert!(shown(&localizer.text(title)), "{title}");
        assert!(
            shown(&localizer.text("ui-integration-state-connected")),
            "connected"
        );
    }
}
