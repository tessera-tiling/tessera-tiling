// SPDX-License-Identifier: GPL-3.0-or-later
//! Compiled only by recovery_desktop.py inside its disposable source copy.

use crate::wiring::{App, preferences_model, tray_model};
use std::cell::{Cell, RefCell};
use std::io::Write;
use tessera_ui::hud::HudNotice;
use tessera_ui::preferences::PreferencesChange;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::notices::state::{NoticesRequest, NoticesState};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::tray::TrayAction;

thread_local! {
    static REMAINING: Cell<Option<u8>> = const { Cell::new(None) };
    static TRAY: RefCell<Option<Tree>> = const { RefCell::new(None) };
    static POSTED: RefCell<Vec<HudNotice>> = const { RefCell::new(Vec::new()) };
}

pub fn arm() {
    REMAINING.set(Some(10));
}

pub fn fail_tick() -> bool {
    let Some(left) = REMAINING.get() else {
        return false;
    };
    REMAINING.set(Some(
        left.checked_sub(1).expect("backend polled after loss"),
    ));
    true
}

pub fn shown(tree: &Tree) {
    TRAY.with_borrow_mut(|slot| *slot = Some(tree.clone()));
}

pub fn delivered(message: &HudNotice) {
    POSTED.with_borrow_mut(|messages| messages.push(message.clone()));
}

pub fn record(event: &str) {
    let path = std::env::var_os("TESSERA_TEST_RESULT").unwrap();
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(path)
        .unwrap();
    writeln!(file, "{event}").unwrap();
}

pub enum Press {
    Tray(TrayAction),
    Band(PreferencesChange),
    Quit,
}

pub fn check(app: &App, case: &str) -> Press {
    let model = tray_model(app);
    let tree = TRAY
        .with_borrow(|slot| slot.clone())
        .expect("no tray tree delivered");
    assert!(tree.root().attention.is_some());
    let messages = POSTED.with_borrow(|messages| messages.clone());
    if case == "login" {
        assert!(!app.state().policy.tiling_enabled);
        let status = model.configuration_broken.as_ref().unwrap();
        let items = tessera_ui::toolkit::tray::tray_items(&tree, app.localizer());
        assert_eq!(&items[0].label, status);
        assert!(status.contains("14"));
        assert_eq!(messages.len(), 1);
        assert!(messages[0].text.contains("14"));
        let (first, second) = messages[0].actions.as_ref().unwrap();
        assert_eq!(first.action, TrayAction::OpenPreferences);
        assert_eq!(second.as_ref().unwrap().action, TrayAction::OpenConfigFile);
        return Press::Quit;
    }

    assert_eq!(REMAINING.get(), Some(0));
    assert!(app.stopped() && model.stopped);
    let items = tessera_ui::toolkit::tray::tray_items(&tree, app.localizer());
    assert_eq!(
        items[0].label,
        app.localizer().text("ui-config-tray-stopped")
    );
    let tray = tree
        .nodes()
        .find(|n| n.enabled && n.action == Some(TrayAction::Relaunch))
        .unwrap();
    let mut restarts = messages
        .iter()
        .filter_map(|m| m.actions.as_ref())
        .filter(|(primary, _)| primary.action == TrayAction::Relaunch);
    let notice = &restarts.next().unwrap().0;
    assert!(restarts.next().is_none());

    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let mut state = NoticesState::new(window, content.clone(), true, true);
    state.follow_configuration(&preferences_model(app));
    let band_id = content.keyed("banner", "stopped");
    let bands = state.bands_under(&content);
    let band = bands.iter().find(|n| n.id == band_id).unwrap();
    let button = band
        .children
        .iter()
        .find(|n| n.id == band_id.child("action") && n.enabled)
        .unwrap();
    match case {
        "notice" => Press::Tray(notice.action.clone()),
        "tray" => Press::Tray(tray.action.clone().unwrap()),
        "band" => {
            let Some(NoticesRequest::Resend(mut changes)) = state.on_event(&button.id, Edit::Press)
            else {
                panic!("the stopped band has no action");
            };
            assert_eq!(changes.len(), 1);
            let change = changes.pop().unwrap();
            assert!(matches!(change, PreferencesChange::Relaunch));
            Press::Band(change)
        }
        _ => panic!("unknown case"),
    }
}
