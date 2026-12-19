// SPDX-License-Identifier: GPL-3.0-or-later
//! The StatusNotifierItem service, as a panel reads it: the properties the item
//! exports (`org.kde.StatusNotifierItem`) and the menu path it points panels at.
//!
//! `sni_tray_provider` publishes on the session bus, which
//! the `dbus-no-watcher` live session provides; a fake
//! `org.kde.StatusNotifierWatcher` lets the item register.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::fake_watcher::{FakeWatcher, model};
use crate::watcher_lock::WatcherLock;
use futures_lite::future::block_on;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayAction, TrayProvider};
use tessera_ui_platform_freedesktop::sni_tray_provider;
use zbus::{Connection, Proxy};

fn start_watcher() -> (Connection, Arc<Mutex<Vec<String>>>) {
    let items = Arc::new(Mutex::new(Vec::new()));
    let watcher = block_on(
        zbus::connection::Builder::session()
            .name("org.kde.StatusNotifierWatcher")
            .serve_at(
                "/StatusNotifierWatcher",
                FakeWatcher {
                    items: items.clone(),
                },
            )
            .build(),
    )
    .expect("connect fake StatusNotifierWatcher");
    (watcher, items)
}

fn registered_item(items: &Arc<Mutex<Vec<String>>>) -> String {
    items
        .lock()
        .expect("items lock")
        .first()
        .cloned()
        .expect("the item registered itself")
}

fn item_proxy(client: &Connection, service: String) -> Proxy<'_> {
    block_on(async {
        Proxy::new(
            client,
            service,
            "/StatusNotifierItem",
            "org.kde.StatusNotifierItem",
        )
        .await
    })
    .expect("the exported item answers")
}

/// The icon name a panel reads: it follows the model, which decides it. Read through
/// `Get` rather than the cache, which ksni does not refresh for `IconName`.
fn icon_name(proxy: &Proxy<'_>) -> String {
    let properties = block_on(Proxy::new(
        proxy.connection(),
        proxy.destination(),
        proxy.path(),
        "org.freedesktop.DBus.Properties",
    ))
    .expect("the properties interface answers");
    let value: zbus::OwnedVariant =
        block_on(properties.call("Get", &(proxy.interface(), "IconName"))).expect("IconName");
    value.try_into().expect("the property is a string")
}

/// The number of labelled nodes of the menu the `Menu` property points at, the same
/// read a panel makes through `GetLayout`.
/// `(id, properties, children)`: the `(ia{sv}av)` node `GetLayout` returns.
type Layout = (
    i32,
    HashMap<String, zbus::OwnedVariant>,
    Vec<zbus::OwnedVariant>,
);

fn menu_entries(proxy: &Proxy<'_>, menu_path: &str) -> usize {
    let menu = block_on(async {
        Proxy::new(
            proxy.connection(),
            proxy.destination(),
            menu_path,
            "com.canonical.dbusmenu",
        )
        .await
    })
    .expect("the menu node answers");
    fn collect(
        count: &mut usize,
        (id, props, kids): (
            i32,
            HashMap<String, zbus::OwnedVariant>,
            Vec<zbus::OwnedVariant>,
        ),
    ) {
        let _ = id;
        if props.contains_key("label") {
            *count += 1;
        }
        for kid in kids {
            let node: (
                i32,
                HashMap<String, zbus::OwnedVariant>,
                Vec<zbus::OwnedVariant>,
            ) = zbus::Variant::from(kid)
                .downcast()
                .expect("child is a layout node");
            collect(count, node);
        }
    }
    let (_revision, root): (u32, Layout) =
        block_on(menu.call("GetLayout", &(0i32, -1i32, Vec::<String>::new()))).expect("GetLayout");
    let mut count = 0;
    collect(&mut count, root);
    count
}

#[test]
#[ignore = "needs dbus-no-watcher: run via the live-session harness"]
fn the_item_publishes_the_properties_a_panel_reads() {
    let _lock = WatcherLock::acquire_for("tray_service");
    let (_watcher, items) = start_watcher();

    let handle = sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
        .spawn(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            Arc::new(Localizer::with_locale("en")),
            Arc::new(|_: TrayAction| {}),
        )
        .expect("spawn with a StatusNotifierWatcher");

    let client = block_on(Connection::session()).expect("client connection");
    let proxy = item_proxy(&client, registered_item(&items));

    let id: String = block_on(proxy.get_property("Id")).expect("Id");
    assert_eq!(id, tessera_ui::autostart::CONTROLLER_PROGRAM);
    let title: String = block_on(proxy.get_property("Title")).expect("Title");
    assert_eq!(title, tessera_ui::APP_NAME);

    let icon = icon_name(&proxy);
    assert!(!icon.is_empty(), "the item names its icon");

    let menu_path: zbus::OwnedObjectPath = block_on(proxy.get_property("Menu")).expect("Menu");
    let entries = menu_entries(&proxy, menu_path.as_str());
    // The tree's own count, flattened the way a panel reads it: every labelled node,
    // top-level entries and submenu children alike.
    fn count(items: &[tessera_ui::tray::TrayMenuItem]) -> usize {
        items
            .iter()
            .filter(|item| !item.is_separator())
            .map(|item| 1 + count(item.children()))
            .sum()
    }
    let expected = count(&tessera_ui::toolkit::tray::tray_items(
        &tessera_ui::toolkit::tray::tray_menu(&model()),
        &Localizer::with_locale("en"),
    ));
    assert_eq!(entries, expected, "the published menu is the model's tree");

    // The model decides the icon: a different state publishes a different name.
    let blocked = model().with_permission_missing(true);
    handle
        .update(
            blocked.icon(),
            &tray_menu(&blocked),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .expect("the live tray accepts the update");
    let other = icon_name(&proxy);
    assert_ne!(other, icon, "the icon follows the state the model applies");

    handle.shutdown().expect("the live tray leaves the bus");
}
