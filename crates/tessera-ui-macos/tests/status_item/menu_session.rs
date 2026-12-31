// SPDX-License-Identifier: GPL-3.0-or-later
//! The status menu, the notices and the window of one session, pressed in the process of the test:
//! each press goes through the native control to the session, which works on fake windows and a
//! fake Accessibility grant (`MacSession`). Nothing asks the system for the permission.
//!
//! `harness = false`: AppKit objects live on the process main thread. The status item shows in the
//! menu bar, so every case needs a desktop nobody works on.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSEventModifierFlags, NSMenuItem, NSPanel, NSWindow};
use tessera_app_test_support::harness::Reply;
use tessera_app_test_support::harness::macos_session::MacSession;
use tessera_core::actions::ids::SHOW_SHORTCUTS;
use tessera_core::geometry::Rect;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::panel::{Controller, Panel};
use tessera_ui::preferences::OpenWindows;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::permission::PermissionProbe;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::tray::{TrayAction, TrayShortcut};
use tessera_ui::{
    ASK_PERMISSION_ACTION, ActionBus, HudHost, HudSurface, NativeTrayBackend, PERMISSIONS_ACTION,
    PreferencesHost,
};
use tessera_ui_macos::{AppKitHudSurface, AppKitRuntimeAdapter, shell_for_test};
use tessera_ui_platform_macos::tray::NativeStatusBarBackend;

use crate::common::{self, StatusProbe, TWO_READS};

fn words(id: &str) -> String {
    Localizer::with_locale("en").text(id)
}

fn main_thread() -> MainThreadMarker {
    MainThreadMarker::new().expect("the case owns the main thread")
}

/// The status item of `session`, and what its menu fires.
struct Tray {
    backend: NativeStatusBarBackend,
    fired: Receiver<TrayAction>,
    session: Rc<MacSession>,
}

impl Tray {
    fn over(session: &Rc<MacSession>) -> Self {
        let backend = NativeStatusBarBackend::new(DrawnValues::DEFAULT);
        let (actions, fired) = std::sync::mpsc::channel();
        backend.set_action_sink(Arc::new(move |action| {
            actions.send(action).expect("the case listens");
        }));
        let tray = Self {
            backend,
            fired,
            session: Rc::clone(session),
        };
        tray.publish();
        tray
    }

    /// Draws the menu of the session as it is now.
    fn publish(&self) {
        let (icon, tree) = self.session.menu();
        self.backend
            .publish(icon, &tree, &Localizer::with_locale("en"))
            .expect("the status item takes the menu");
    }

    fn item(&self, id: &str) -> Option<Retained<NSMenuItem>> {
        let menu = self.backend.attached_menu().expect("the menu is attached");
        let title = words(id);
        (0..menu.numberOfItems())
            .filter_map(|index| menu.itemAtIndex(index))
            .find(|item| item.title().to_string() == title)
    }

    /// Presses the entry `id` of the menu and hands what it fires to the session, as the loop of
    /// the controller does.
    fn press(&self, id: &str) -> Reply {
        let menu = self.backend.attached_menu().expect("the menu is attached");
        let item = self
            .item(id)
            .unwrap_or_else(|| panic!("the menu has no entry {id}"));
        assert!(item.isEnabled(), "the entry {id} is off");
        menu.performActionForItemAtIndex(menu.indexOfItem(&item));
        let action = self
            .fired
            .try_recv()
            .unwrap_or_else(|_| panic!("the entry {id} fired nothing"));
        self.session.press(action)
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        // A failed case leaves the item to the end of its process.
        let _ = NativeTrayBackend::remove(&self.backend);
    }
}

/// "Reorganize windows now" puts back windows that a person dragged, at once: no tick runs
/// between the press and the check.
pub fn reorganizes_now() {
    let session = Rc::new(MacSession::start(true));
    assert!(session.arranges(), "the session tiles its windows");
    let tiled = session.frames();
    session.scatter();
    assert_ne!(session.frames(), tiled, "the windows were dragged away");
    let before = session.orders();

    let tray = Tray::over(&session);
    assert_eq!(tray.press("ui-command-reevaluate-windows"), Reply::Applied);

    assert!(session.orders() > before, "no window was ordered to move");
    assert_eq!(session.frames(), tiled);
}

/// The adapter of a window over `session`, whose permission is the one of the session.
fn adapter_over(session: &Rc<MacSession>, person: &Rc<Person>) -> AppKitRuntimeAdapter {
    let adapter = AppKitRuntimeAdapter::new();
    adapter.set_accessibility_probe_for_test(person.clone());
    let snapshot = session.snapshot();
    adapter.configure_preferences(
        snapshot(),
        snapshot,
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        session.on_change(),
    );
    adapter
}

/// The person who gives the permission in System Settings: a request alone gives nothing.
#[derive(Default)]
struct Person {
    gave: Cell<bool>,
    asked: Cell<u32>,
}

impl Person {
    fn decides(&self, session: &MacSession, gave: bool) {
        self.gave.set(gave);
        session.set_trusted(gave);
    }
}

impl PermissionProbe for Person {
    fn is_trusted(&self) -> bool {
        self.gave.get()
    }
    fn is_trusted_prompting(&self) -> bool {
        self.asked.set(self.asked.get() + 1);
        self.gave.get()
    }
}

/// The panel on screen, by its title.
fn guide(mtm: MainThreadMarker) -> Option<Retained<NSWindow>> {
    let title = words("ui-panel-title");
    common::shown_windows(mtm).into_iter().find(|window| {
        window.downcast_ref::<NSPanel>().is_some() && window.title().to_string() == title
    })
}

/// The entry of the shortcut panel shows the key of the panel, opens it and closes it, also
/// without the permission, which nothing asks for.
pub fn shows_the_shortcuts() {
    let mtm = main_thread();
    let session = Rc::new(MacSession::start(false));
    let person = Rc::new(Person::default());
    let adapter = adapter_over(&session, &person);
    let tray = Tray::over(&session);

    let model = session.snapshot()();
    let bound = model
        .shortcuts
        .command_accelerators
        .get(SHOW_SHORTCUTS)
        .and_then(|keys| TrayShortcut::parse(keys))
        .expect("the panel has a key by default");
    let mut held = NSEventModifierFlags::empty();
    held.set(NSEventModifierFlags::Control, bound.control);
    held.set(NSEventModifierFlags::Option, bound.alt);
    held.set(NSEventModifierFlags::Shift, bound.shift);
    held.set(NSEventModifierFlags::Command, bound.super_key);
    let item = tray.item("ui-tray-shortcuts").expect("the entry");
    assert!(
        !item.keyEquivalent().is_empty(),
        "the entry shows no key beside its name"
    );
    assert_eq!(item.keyEquivalentModifierMask(), held);

    let mut panel = Controller::default();
    let mut follow = |requested: bool| {
        let event = panel.update(
            requested,
            || adapter.create_panel(),
            || {
                Panel::build(
                    &model,
                    &Localizer::with_locale("en"),
                    1,
                    0,
                    LayoutId::Tall.key(),
                    tessera_ui::toolkit::names::Color::Accent.srgb(true),
                )
            },
            |_| Box::new(|| {}),
        );
        assert!(event.is_none(), "the panel closed by itself");
    };
    assert_eq!(tray.press("ui-tray-shortcuts"), Reply::Applied);
    assert!(session.panel_requested(), "the session asks for the panel");
    follow(true);
    let shown = guide(mtm).expect("the panel is on the screen");
    common::make_invisible(&shown);
    let mut texts = Vec::new();
    common::collect::<objc2_app_kit::NSTextField>(
        &shown.contentView().expect("the panel has content"),
        &mut texts,
    );
    assert!(!texts.is_empty(), "the panel lists no shortcut");

    assert_eq!(tray.press("ui-tray-shortcuts"), Reply::Applied);
    assert!(!session.panel_requested(), "the entry closes the panel");
    follow(false);
    assert!(guide(mtm).is_none(), "the panel stays on the screen");
    assert_eq!(person.asked.get(), 0, "the panel asked for the permission");
}

/// The notice of a stopped session on a card; answers what its button fires.
fn press_notice(mtm: MainThreadMarker, notice: &HudNotice) -> TrayAction {
    let card = AppKitHudSurface::new(
        Duration::from_secs(8),
        Arc::new(Localizer::with_locale("en")),
        DrawnValues::DEFAULT,
    );
    let (actions, fired) = std::sync::mpsc::channel();
    card.input()
        .expect("the card takes a press")
        .bind(Arc::new(move |action| {
            actions.send(action).expect("the case listens");
        }));
    card.place_within(Rect::new(0, 0, 1200, 800).expect("an area"));
    card.show(&Hud::tree(notice));
    common::spin();
    let label = words("ui-tray-relaunch");
    let button = common::shown_cards(mtm)
        .iter()
        .find_map(|window| common::titled(&*window.contentView()?, &label))
        .expect("the notice has the button");
    // SAFETY: the button belongs to the card this function shows, on the main thread.
    unsafe { button.performClick(None) };
    let action = fired.try_recv().expect("the button fires its action");
    card.destroy();
    action
}

/// After the reads that fail one after the other, each of the three places offers to start Tessera
/// again, the press asks for it, and a stopped session gives the desktop no order.
pub fn stopped_session_restarts() {
    let mtm = main_thread();
    let stopped = || {
        let session = Rc::new(MacSession::start(true));
        assert!(session.arranges(), "the session tiles its windows");
        let orders = session.orders();
        let notice = session.fail_until_stopped();
        assert!(!session.relaunch_requested(), "nobody pressed yet");
        (session, notice, orders)
    };
    let restarts = |session: &MacSession, orders: usize, place: &str| {
        assert!(session.relaunch_requested(), "{place} restarts nothing");
        assert_eq!(session.orders(), orders, "{place} moved a window");
    };

    let (session, notice, orders) = stopped();
    session.press(press_notice(mtm, &notice));
    restarts(&session, orders, "the notice");

    let (session, _, orders) = stopped();
    let tray = Tray::over(&session);
    assert!(
        !tray
            .item("ui-command-reevaluate-windows")
            .expect("the entry")
            .isEnabled(),
        "a stopped session offers to reorganize"
    );
    tray.press("ui-tray-relaunch");
    restarts(&session, orders, "the tray");

    let (session, _, orders) = stopped();
    let person = Rc::new(Person::default());
    person.gave.set(true);
    let adapter = adapter_over(&session, &person);
    let window = common::present_invisibly(&adapter, mtm, SectionId::Spacing);
    let content = window.contentView().expect("the window has content");
    let button = common::titled(&content, &words("ui-tray-relaunch"))
        .expect("the band of the page has the button");
    // SAFETY: the button belongs to the window of this case, on the main thread.
    unsafe { button.performClick(None) };
    common::spin();
    restarts(&session, orders, "the band");
    window.close();
}

/// The permission as a person meets it: no window asks by itself, the tray says what is missing,
/// each button asks once, and the page and the tray follow what the person decides while Tessera
/// runs.
pub fn follows_the_permission() {
    let mtm = main_thread();
    let session = Rc::new(MacSession::start(false));
    let person = Rc::new(Person::default());
    let adapter = adapter_over(&session, &person);
    let tray = Tray::over(&session);
    let missing = |when: &str| {
        let entry = tray
            .item("ui-tray-give-permission")
            .unwrap_or_else(|| panic!("{when}: the tray offers no way to give the permission"));
        assert_eq!(
            [
                entry.toolTip().map(|tip| tip.to_string()),
                tray.backend.button_tooltip(),
            ],
            ["ui-tray-state-permission", "ui-tray-tooltip-permission"].map(|id| Some(words(id))),
            "{when}"
        );
        let again = tray
            .item("ui-command-reevaluate-windows")
            .expect("the entry");
        assert!(!again.isEnabled(), "{when}: the tray offers to reorganize");
    };
    missing("at the start");
    assert!(!session.arranges(), "windows moved without the permission");

    let window = common::present_invisibly(&adapter, mtm, SectionId::Spacing);
    adapter.activate_action(PERMISSIONS_ACTION);
    common::spin_for(TWO_READS);
    let shell = shell_for_test().expect("the window is open");
    assert!(shell.permission_open(), "the Permissions page is open");
    assert_eq!(person.asked.get(), 0, "a window asked by itself");

    let content = window.contentView().expect("the window has content");
    let request = common::titled(&content, &words("ui-permission-request")).expect("the button");
    // SAFETY: the button belongs to the window of this case, on the main thread.
    unsafe { request.performClick(None) };
    common::spin_for(TWO_READS);
    assert_eq!(person.asked.get(), 1, "one press of the page asks once");

    for press in ["first", "second"] {
        assert_eq!(tray.press("ui-tray-give-permission"), Reply::AskPermission);
        adapter.activate_action(ASK_PERMISSION_ACTION);
        assert_eq!(
            person.asked.get(),
            2,
            "the {press} press of the tray: only the first one asks"
        );
    }

    let granted = words("ui-permission-granted");
    person.decides(&session, true);
    common::wait_until("the page does not follow the permission", || {
        common::find_text(&content, &granted).is_some()
    });
    assert!(
        session.arranges(),
        "the session arranges without a new start"
    );
    let tiled = session.frames();
    tray.publish();
    assert!(
        tray.item("ui-tray-give-permission").is_none(),
        "the tray still asks for the permission"
    );
    session.scatter();
    assert_eq!(tray.press("ui-command-reevaluate-windows"), Reply::Applied);
    assert_eq!(session.frames(), tiled, "the tray reorganizes again");

    person.decides(&session, false);
    let _ = session.tick();
    tray.publish();
    missing("after the person took it away");
    common::wait_until("the page does not follow the withdrawal", || {
        common::find_text(&content, &granted).is_none()
    });
    assert_eq!(person.asked.get(), 2, "the withdrawal asked by itself");
    window.close();
}
