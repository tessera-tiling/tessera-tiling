// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::spawn_tray;
use crate::wiring::session_helpers::session_with_config;
#[cfg(target_os = "linux")]
use crate::wiring::{Input, tray::tray_visibility};
use crate::wiring::{preferences_model, tray_model};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use tessera_app_test_support::RecordingAdapter;
use tessera_i18n::Localizer;
use tessera_ui::ApplicationHandle;
use tessera_ui::toolkit::{component::Tree, tray::tray_menu};
use tessera_ui::tray::{TrayIcon, TrayMenuModel};

/// Fake `org.kde.StatusNotifierWatcher`: records registered items and reports a
/// registered host, the two answers `ksni` needs before it exports its item.
#[cfg(target_os = "linux")]
struct FakeWatcher {
    items: Arc<std::sync::Mutex<Vec<String>>>,
}

#[cfg(target_os = "linux")]
#[zbus::interface(name = "org.kde.StatusNotifierWatcher")]
impl FakeWatcher {
    fn register_status_notifier_item(&self, service: &str) {
        self.items.lock().unwrap().push(service.to_owned());
    }

    fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }
}

/// Waits (bounded) until `service` has, or has not, an owner on the bus: it blocks on the bus's
/// own `NameOwnerChanged` signal, subscribed before the first look so no change is lost.
#[cfg(target_os = "linux")]
fn wait_owned(bus: &zbus::fdo::DBusProxy<'_>, service: &str, owned: bool) -> bool {
    use futures_lite::StreamExt;
    let name = zbus::names::BusName::try_from(service.to_owned()).unwrap();
    tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap()
        .block_on(async {
            tokio::time::timeout(std::time::Duration::from_secs(5), async {
                let mut changes = bus.receive_name_owner_changed().await.unwrap();
                loop {
                    if bus.name_has_owner(name.clone()).await.unwrap() == owned {
                        return true;
                    }
                    if changes.next().await.is_none() {
                        return false;
                    }
                }
            })
            .await
            .unwrap_or(false)
        })
}

/// Serializes tests that claim `org.kde.StatusNotifierWatcher` on the session bus.
#[cfg(target_os = "linux")]
fn watcher_lock() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Hands the drawn values it was spawned with to the test.
struct DrawnProbe(Arc<std::sync::Mutex<Option<tessera_ui::toolkit::drawn::DrawnValues>>>);

impl tessera_ui::tray::TrayProvider for DrawnProbe {
    fn spawn(
        &self,
        _icon: TrayIcon,
        _tree: &Tree,
        drawn: &tessera_ui::toolkit::drawn::DrawnValues,
        _localizer: Arc<Localizer>,
        _on_action: tessera_ui::tray::TrayActionCallback,
    ) -> Result<Box<dyn tessera_ui::tray::TrayHandle>, tessera_ui::tray::TrayError> {
        *self.0.lock().unwrap() = Some(*drawn);
        Ok(Box::new(tessera_ui::tray::NoopTrayHandle))
    }
}

/// The tray provider is built with the drawn values of the design the UI was bound with,
/// never the shared block.
#[test]
fn the_tray_provider_receives_the_drawn_values_of_the_bound_design() {
    use tessera_ui::Design;
    use tessera_ui::toolkit::drawn::DrawnValues;

    for design in [Design::Kde, Design::Windows] {
        let (_dir, mut session) = session_with_config("");
        session.bind_ui(crate::wiring::UiBinding::new(design));
        let session = Rc::new(RefCell::new(session));
        let seen = Arc::new(std::sync::Mutex::new(None));
        let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter {
            ran: Rc::default(),
            registered: Vec::new(),
            clipboard: None,
            tray: Some(Box::new(DrawnProbe(Arc::clone(&seen)))),
        });
        let _handle = spawn_tray(&application, &session, "en", Arc::new(|_| {}));
        let drawn = seen.lock().unwrap().take().expect("the provider spawned");
        assert_eq!(drawn, DrawnValues::for_design(design));
        assert_ne!(drawn, DrawnValues::DEFAULT);
    }
}

/// The running tray follows the hide-menu-bar-icon preference: the SNI item
/// leaves the bus when hidden and a fresh one registers when shown again.
#[cfg(target_os = "linux")]
#[test]
#[ignore = "needs a private session bus: run via the dbus-no-watcher live session"]
fn the_tray_item_follows_the_hide_menu_bar_icon_preference() {
    if !tessera_backend_test_support::live_session::require_profile(
        "tray.rs",
        &["dbus-no-watcher", "dbus", "all"],
    ) {
        return;
    }
    let _watcher_lock = watcher_lock();
    let items = Arc::new(std::sync::Mutex::new(Vec::new()));
    let _watcher = futures_lite::future::block_on(
        zbus::connection::Builder::session()
            .name("org.kde.StatusNotifierWatcher")
            .serve_at(
                "/StatusNotifierWatcher",
                FakeWatcher {
                    items: Arc::clone(&items),
                },
            )
            .build(),
    )
    .expect("fake watcher");
    let client = futures_lite::future::block_on(zbus::Connection::session()).unwrap();
    let bus = futures_lite::future::block_on(zbus::fdo::DBusProxy::new(&client)).unwrap();
    let registered = |n: usize| items.lock().unwrap()[n - 1].clone();

    let (_dir, session) = session_with_config("");
    let session = Rc::new(RefCell::new(session));
    let on_action: tessera_ui::tray::TrayActionCallback = Arc::new(|_| {});
    let active_locale = Rc::new(std::cell::Cell::new("en"));
    let application = ApplicationHandle::from_runtime_with_clipboard(RecordingAdapter {
        ran: Rc::default(),
        registered: Vec::new(),
        clipboard: None,
        tray: Some(Box::new(
            tessera_ui_platform_freedesktop::sni_tray_provider(
                &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            ),
        )),
    });
    let handle = spawn_tray(&application, &session, "en", on_action.clone());
    let mut reconcile = tray_visibility(&application, &session, &handle, &active_locale, on_action);

    assert!(handle.borrow().is_some(), "visible by default");
    let first = registered(1);
    assert!(wait_owned(&bus, &first, true));

    session
        .borrow_mut()
        .handle(Input::Preferences(
            tessera_ui::PreferencesChange::SetHideMenuBarIcon(true),
        ))
        .result
        .unwrap();
    reconcile();
    assert!(handle.borrow().is_none(), "hidden drops the handle");
    assert!(wait_owned(&bus, &first, false), "the SNI item left the bus");

    session
        .borrow_mut()
        .handle(Input::Preferences(
            tessera_ui::PreferencesChange::SetHideMenuBarIcon(false),
        ))
        .result
        .unwrap();
    reconcile();
    assert!(handle.borrow().is_some(), "shown again respawns the tray");
    assert_eq!(items.lock().unwrap().len(), 2, "a second item registered");
    assert!(wait_owned(&bus, &registered(2), true));

    handle
        .borrow_mut()
        .take()
        .unwrap()
        .shutdown()
        .expect("the tray leaves the bus");
}

#[test]
fn the_tray_projects_direct_layout_and_reevaluate_shortcuts_not_the_cycle() {
    use tessera_core::actions::ids;
    use tessera_core::layout::LayoutId;
    use tessera_ui::toolkit::tray::tray_items;
    use tessera_ui::tray::TrayAction;

    let (_dir, session) = session_with_config("");
    let model = tray_model(&session);
    let pane = preferences_model(&session).shortcuts;
    let chord = |id: &str| {
        tessera_ui::tray::TrayShortcut::parse(pane.command_accelerators.get(id).expect(id))
            .unwrap_or_else(|| panic!("{id} is a shortcut"))
    };
    let tall = chord(ids::SELECT_TALL_LAYOUT);
    let cycle = chord(ids::CYCLE_LAYOUT);
    assert_eq!(
        model.reevaluate_shortcut,
        Some(chord(ids::REEVALUATE_WINDOWS))
    );
    assert_eq!(
        model
            .layout_shortcuts
            .iter()
            .map(|(layout, _)| *layout)
            .collect::<Vec<_>>(),
        vec![
            LayoutId::Tall,
            LayoutId::Wide,
            LayoutId::Maximized,
            LayoutId::Column,
        ]
    );
    assert_eq!(
        model
            .layout_shortcuts
            .iter()
            .find(|(layout, _)| *layout == LayoutId::Tall)
            .map(|(_, shortcut)| shortcut),
        Some(&tall)
    );
    assert!(
        model
            .layout_shortcuts
            .iter()
            .all(|(_, shortcut)| shortcut != &cycle)
    );

    let localizer = tessera_i18n::Localizer::with_locale("en");
    let layout_item = |model: &TrayMenuModel| {
        tray_items(&tray_menu(model), &localizer)
            .into_iter()
            .find(|item| item.is_exclusive())
            .expect("layout submenu")
    };
    let shown = layout_item(&model);
    assert_eq!(
        shown
            .children()
            .iter()
            .find(|item| item.action == Some(TrayAction::SelectLayout(LayoutId::Tall)))
            .expect("tall")
            .shortcut,
        Some(tall)
    );

    let (_dir, unbound) =
        session_with_config("reevaluate-windows: false\nselect-tall-layout: false\n");
    let model = tray_model(&unbound);
    assert_eq!(model.reevaluate_shortcut, None);
    assert!(
        model
            .layout_shortcuts
            .iter()
            .all(|(layout, _)| *layout != LayoutId::Tall)
    );
    assert!(
        layout_item(&model)
            .children()
            .iter()
            .all(|item| item.shortcut.is_none())
    );
}
