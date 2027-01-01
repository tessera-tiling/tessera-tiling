// SPDX-License-Identifier: GPL-3.0-or-later
//! `sni_tray_provider` against a private session bus: no StatusNotifierWatcher
//! makes `spawn` fail, and a fake `org.kde.StatusNotifierWatcher` lets the
//! item register, publish its menu over `com.canonical.dbusmenu` (labels in
//! `en` and `pt-BR`, a `clicked` event reaching the app callback) and shut down.
//!
//! One test: `ksni` reads the bus address from `DBUS_SESSION_BUS_ADDRESS`, which
//! is set once per process by the live-session harness.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::fake_watcher::{FakeWatcher, model};
use crate::watcher_lock::WatcherLock;
use futures_lite::future::block_on;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::tray::{tray_items, tray_menu};
use tessera_ui::tray::{ICON_SIZES, TrayIcon, icon_rgba};
use tessera_ui::tray::{
    TrayAction, TrayActionCallback, TrayError, TrayMenuItem, TrayMenuModel, TrayProvider,
    UnsupportedTrayProvider, spawn_offered_or,
};
use tessera_ui_platform_freedesktop::sni_tray_provider;
use tessera_ui_test_support::assert_eq;
use zbus::{Connection, Proxy};
use zbus::{OwnedVariant, Variant};

/// `(id, properties, children)`: the `(ia{sv}av)` node `GetLayout` returns.
type Layout = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);

/// `(id, label)` of every labelled node of the dbusmenu tree, read over D-Bus.
fn menu_items(menu: &Proxy<'_>) -> Vec<(i32, String)> {
    fn collect((id, props, kids): Layout, out: &mut Vec<(i32, String)>) {
        if let Some(label) = props.get("label") {
            out.push((
                id,
                label
                    .downcast_ref::<&str>()
                    .expect("string label")
                    .to_owned(),
            ));
        }
        for kid in kids {
            let node: Layout = Variant::from(kid)
                .downcast::<Layout>()
                .expect("child is a layout node");
            collect(node, out);
        }
    }
    let (_revision, root): (u32, Layout) =
        block_on(menu.call("GetLayout", &(0i32, -1i32, Vec::<String>::new()))).expect("GetLayout");
    let mut out = Vec::new();
    collect(root, &mut out);
    out
}

/// Labels the menu must publish for `model` in `locale`, taken from the same
/// model the item is built from.
fn ordered_labels(model: &TrayMenuModel, locale: &str) -> Vec<String> {
    fn flatten(items: &[TrayMenuItem], out: &mut Vec<String>) {
        for item in items.iter().filter(|item| !item.is_separator()) {
            out.push(item.label.clone());
            flatten(item.children(), out);
        }
    }
    let mut out = Vec::new();
    flatten(
        &tray_items(&tray_menu(model), &Localizer::with_locale(locale)),
        &mut out,
    );
    out
}

fn expected_labels(model: &TrayMenuModel, locale: &str) -> Vec<String> {
    let mut out = ordered_labels(model, locale);
    out.sort();
    out
}

/// One line per node of the dbusmenu tree, indented by depth: the properties a panel reads.
fn layout_dump(menu: &Proxy<'_>) -> String {
    fn text(props: &HashMap<String, OwnedVariant>, key: &str) -> Option<String> {
        props
            .get(key)
            .and_then(|value| value.downcast_ref::<&str>().ok())
            .map(str::to_owned)
    }
    fn walk((_, props, kids): Layout, depth: usize, out: &mut String) {
        if depth > 0 {
            let kind = text(&props, "type").unwrap_or_else(|| "standard".into());
            let enabled = props
                .get("enabled")
                .and_then(|value| value.downcast_ref::<bool>().ok())
                .unwrap_or(true);
            let shortcut: Vec<Vec<String>> = props
                .get("shortcut")
                .and_then(|value| Variant::from(value.try_clone().ok()?).downcast().ok())
                .unwrap_or_default();
            let shortcut = shortcut
                .iter()
                .map(|press| press.join("+"))
                .collect::<Vec<_>>()
                .join(", ");
            let toggle = text(&props, "toggle-type").map_or(String::new(), |kind| {
                let state = props
                    .get("toggle-state")
                    .and_then(|value| value.downcast_ref::<i32>().ok())
                    .unwrap_or(-1);
                format!(" toggle={kind}:{state}")
            });
            let label = text(&props, "label")
                .unwrap_or_default()
                .replace(['\u{2068}', '\u{2069}'], "");
            let children = text(&props, "children-display")
                .map_or(String::new(), |display| format!(" children={display}"));
            let hint = if shortcut.is_empty() {
                String::new()
            } else {
                format!(" shortcut={shortcut}")
            };
            out.push_str(&format!(
                "{}{kind} \"{label}\"{}{toggle}{children}{hint}\n",
                "  ".repeat(depth - 1),
                if enabled { "" } else { " (disabled)" },
            ));
        }
        for kid in kids {
            let node: Layout = Variant::from(kid)
                .downcast::<Layout>()
                .expect("child is a layout node");
            walk(node, depth + 1, out);
        }
    }
    let (_revision, root): (u32, Layout) =
        block_on(menu.call("GetLayout", &(0i32, -1i32, Vec::<String>::new()))).expect("GetLayout");
    let mut out = String::new();
    walk(root, 0, &mut out);
    out
}

/// The tray tree for the hinted `model()`, with labels read from the same localized tree.
/// Each line follows the core item: a separator stays a separator, a submenu opens its
/// children, a choice member publishes its radio mark, a checkable its check mark, and a
/// hinted entry its shortcut. This asserts the protocol shape the adapter publishes.
fn expected_dump() -> String {
    let shortcut = tessera_ui::tray::TrayShortcut::parse("<Control><Alt><Shift>slash");
    let hinted = model().with_toggle_shortcut(shortcut);
    let localizer = Localizer::with_locale("en");
    let items = tray_items(&tray_menu(&hinted), &localizer);
    let mut out = String::new();
    render_dump(&items, None, 0, &mut out);
    out
}

/// One dump line per core item, in the order the bus publishes them.
fn render_dump(
    items: &[TrayMenuItem],
    parent: Option<&TrayMenuItem>,
    depth: usize,
    out: &mut String,
) {
    for (index, item) in items.iter().enumerate() {
        if item.is_separator() {
            out.push_str(&format!("{}separator \"\"\n", "  ".repeat(depth)));
            continue;
        }
        let label = item.label.replace(['\u{2068}', '\u{2069}'], "");
        let pad = "  ".repeat(depth);
        if !item.submenu.is_empty() {
            out.push_str(&format!("{pad}standard \"{label}\" children=submenu\n"));
            render_dump(&item.submenu, Some(item), depth + 1, out);
            continue;
        }
        let mut line = format!("{pad}standard \"{label}\"");
        if !item.enabled {
            line.push_str(" (disabled)");
        }
        if parent.is_some_and(|parent| parent.choices.contains(&index)) {
            let marked = parent.is_some_and(|parent| parent.chosen() == Some(index));
            line.push_str(&format!(" toggle=radio:{}", u8::from(marked)));
        } else if item.action.as_ref().is_some_and(TrayAction::is_checkable) {
            line.push_str(&format!(" toggle=checkmark:{}", u8::from(item.checked)));
        }
        if let Some(shortcut) = &item.shortcut {
            line.push_str(&format!(" shortcut={}", shortcut.dbusmenu_keys().join("+")));
        }
        line.push('\n');
        out.push_str(&line);
    }
}

/// Whether a published label is the state line, which starts with the localized state.
fn has_state_line(published: &[String], localizer: &Localizer, state_id: &str) -> bool {
    let state = localizer.text(state_id);
    published.iter().any(|label| {
        label
            .replace(['\u{2068}', '\u{2069}'], "")
            .starts_with(&state)
    })
}

/// The labels the bus publishes, sorted like [`expected_labels`].
fn published_labels(menu: &Proxy<'_>) -> Vec<String> {
    let mut labels: Vec<String> = menu_items(menu)
        .into_iter()
        .map(|(_, label)| label)
        .collect();
    labels.sort();
    labels
}

fn assert_published_icon(properties: &Proxy<'_>, icon: TrayIcon) {
    let get = |name| -> OwnedVariant {
        block_on(properties.call("Get", &("org.kde.StatusNotifierItem", name)))
            .expect("the live icon property")
    };
    let name: String = get("IconName").try_into().expect("the icon name");
    assert_eq!(
        name,
        match icon {
            TrayIcon::Enabled => "tessera-tray",
            TrayIcon::Disabled => "tessera-tray-disabled",
        }
    );
    let actual: Vec<(i32, i32, Vec<u8>)> = get("IconPixmap").try_into().expect("ARGB pixmaps");
    let expected: Vec<_> = ICON_SIZES
        .into_iter()
        .zip(icon_rgba(icon))
        .map(|(side, rgba)| {
            let argb = rgba
                .as_chunks::<4>()
                .0
                .iter()
                .flat_map(|&[r, g, b, a]| [a, r, g, b])
                .collect();
            (side as i32, side as i32, argb)
        })
        .collect();
    assert_eq!(
        actual, expected,
        "the live SNI publishes {icon:?} at every size"
    );
}

#[test]
#[ignore = "needs dbus-no-watcher: run via the live-session harness"]
fn spawn_fails_without_a_watcher_and_registers_with_one() {
    let _lock = WatcherLock::acquire_for("tray_sni_live");

    let localizer = Arc::new(Localizer::with_locale("en"));
    let activations = Arc::new(Mutex::new(Vec::new()));
    let callback: TrayActionCallback = {
        let activations = activations.clone();
        Arc::new(move |action| activations.lock().expect("activations lock").push(action))
    };

    // No watcher on the bus: the item cannot register, and says so, typed.
    let error = tessera_ui_test_support::conformance::tray_refuses(&sni_tray_provider(
        &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
    ));
    assert!(
        matches!(error, TrayError::SpawnFailed(_)),
        "unexpected error: {error:?}"
    );

    // With a watcher, the item registers and shuts down cleanly.
    let items = Arc::new(Mutex::new(Vec::new()));
    let _watcher = block_on(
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
    .expect("connect fake watcher");

    let drawn = &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT;
    let handle = spawn_offered_or(
        Some(&UnsupportedTrayProvider::new("gnome-indicator")),
        &sni_tray_provider(drawn),
        model().icon(),
        &tray_menu(&model()),
        drawn,
        localizer,
        callback,
    )
    .expect("the declined panel falls back to the registered SNI item");
    let service = {
        let items = items.lock().expect("items lock");
        assert_eq!(items.len(), 1);
        items[0].clone()
    };

    // The menu a panel would read: `en` labels, then a click, then `pt-BR`.
    let client = block_on(Connection::session()).expect("client connection");
    let properties = block_on(Proxy::new(
        &client,
        service.clone(),
        "/StatusNotifierItem",
        "org.freedesktop.DBus.Properties",
    ))
    .expect("the SNI properties proxy");
    assert_published_icon(&properties, model().icon());
    let menu = block_on(Proxy::new(
        &client,
        service,
        "/MenuBar",
        "com.canonical.dbusmenu",
    ))
    .expect("dbusmenu proxy");
    let toggle = Localizer::with_locale("en").text("ui-tray-organize");
    let published = published_labels(&menu);
    assert_eq!(published, expected_labels(&model(), "en"));
    assert!(published.contains(&toggle), "{published:?}");

    let (toggle_id, _) = menu_items(&menu)
        .into_iter()
        .find(|(_, label)| *label == toggle)
        .expect("the tiling toggle is published");
    block_on(menu.call::<_, _, ()>("Event", &(toggle_id, "clicked", Variant::from(0i32), 0u32)))
        .expect("Event clicked");
    assert_eq!(
        *activations.lock().expect("activations lock"),
        [TrayAction::ToggleTiling],
        "the click reaches the app callback"
    );
    // The click only forwards the request: the menu relabels once the composition
    // root confirms the applied state through `Handle::update`.
    assert_eq!(
        published_labels(&menu),
        expected_labels(&model(), "en"),
        "a delivered request does not relabel the menu"
    );

    let mut disabled = model();
    disabled.tiling_enabled = false;
    handle
        .update(
            disabled.icon(),
            &tray_menu(&disabled),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .expect("the live tray accepts the update");
    assert_published_icon(&properties, disabled.icon());
    let published = published_labels(&menu);
    assert_eq!(published, expected_labels(&disabled, "en"));
    let en = Localizer::with_locale("en");
    assert!(
        has_state_line(&published, &en, "ui-tray-state-off"),
        "the state line follows the applied state: {published:?}"
    );

    handle
        .set_localizer(Arc::new(Localizer::with_locale("pt-BR")))
        .expect("the live tray accepts the new labels");
    let published = published_labels(&menu);
    assert_eq!(published, expected_labels(&disabled, "pt-BR"));
    let pt = Localizer::with_locale("pt-BR");
    assert!(
        has_state_line(&published, &pt, "ui-tray-state-off"),
        "{published:?}"
    );
    assert!(
        published.contains(&pt.text("ui-tray-quit")),
        "{published:?}"
    );

    // The whole tree a panel draws, item by item: order, labels, disabled state line,
    // check mark, radio group, submenus and the shortcut hint. `TRAY_DUMP_DIR` keeps the
    // dump as evidence of the run. The words are `tessera-ui`'s, asserted in its own tests.
    handle
        .set_localizer(Arc::new(Localizer::with_locale("en")))
        .expect("the live tray accepts the labels");
    let shortcut = tessera_ui::tray::TrayShortcut::parse("<Control><Alt><Shift>slash");
    let hinted = model().with_toggle_shortcut(shortcut);
    handle
        .update(
            hinted.icon(),
            &tray_menu(&hinted),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        )
        .expect("the live tray accepts the menu with a shortcut hint");
    assert_published_icon(&properties, hinted.icon());
    let dump = layout_dump(&menu);
    if let Some(dir) = std::env::var_os("TRAY_DUMP_DIR") {
        std::fs::write(std::path::Path::new(&dir).join("en.txt"), &dump).expect("write the dump");
    }
    assert_eq!(dump, expected_dump(), "en:\n{dump}");

    handle.shutdown().expect("the live tray leaves the bus");

    // A second service registers once the first left the bus.
    let ignore: TrayActionCallback = Arc::new(|_| {});
    let second = sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT)
        .spawn(
            model().icon(),
            &tray_menu(&model()),
            &tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
            Arc::new(Localizer::with_locale("en")),
            ignore,
        )
        .expect("a second item registers once the first left");
    second.shutdown().expect("the second tray leaves the bus");

    // The shared contract on the same bus. Action delivery over dbusmenu is
    // the click asserted above, so no host `fire` here.
    tessera_ui_test_support::conformance::tray_lifecycle(
        &sni_tray_provider(&tessera_ui::toolkit::drawn::DrawnValues::DEFAULT),
        None,
    );
}
