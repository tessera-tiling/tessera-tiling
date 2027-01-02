// SPDX-License-Identifier: GPL-3.0-or-later
//! Exercise the tray of the test process on the session's real watcher.
use futures_lite::future::block_on;
use std::collections::HashMap;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tessera_i18n::Localizer;
use zbus::{Connection, OwnedVariant, Proxy, Variant};

const WATCHER: &str = "org.kde.StatusNotifierWatcher";
type Layout = (i32, HashMap<String, OwnedVariant>, Vec<OwnedVariant>);

fn owner(bus: &Connection, name: &str) -> bool {
    block_on(bus.call_method(
        Some("org.freedesktop.DBus"),
        "/org/freedesktop/DBus",
        Some("org.freedesktop.DBus"),
        "NameHasOwner",
        &(name,),
    ))
    .ok()
    .and_then(|reply| reply.body().deserialize::<bool>().ok())
    .unwrap_or(false)
}

fn label_id((id, props, children): Layout, wanted: &str) -> Option<i32> {
    if props
        .get("label")
        .and_then(|v| v.downcast_ref::<&str>().ok())
        .is_some_and(|s| s.replace(['\u{2068}', '\u{2069}'], "") == wanted)
    {
        return Some(id);
    }
    children
        .into_iter()
        .filter_map(|child| Variant::from(child).downcast::<Layout>().ok())
        .find_map(|child| label_id(child, wanted))
}

fn click_install(bus: &Connection, pid: u32) {
    let watcher: Proxy<'_> = block_on(
        zbus::proxy::Builder::new(bus)
            .destination(WATCHER)
            .path("/StatusNotifierWatcher")
            .interface(WATCHER)
            .cache_properties(zbus::proxy::CacheProperties::No)
            .build(),
    )
    .expect("real watcher");
    let deadline = Instant::now() + Duration::from_secs(30);
    let wanted = Localizer::with_locale("en").text("ui-integration-tray-install");
    let mut saw_menu = false;
    let mut owners = HashMap::new();
    loop {
        let items: Vec<String> = block_on(watcher.get_property("RegisteredStatusNotifierItems"))
            .expect("registered items");
        for item in items {
            let (service, item_path) = item.split_at(item.find('/').unwrap_or(item.len()));
            let owner_pid = block_on(bus.call_method(
                Some("org.freedesktop.DBus"),
                "/org/freedesktop/DBus",
                Some("org.freedesktop.DBus"),
                "GetConnectionUnixProcessID",
                &(service,),
            ))
            .map_err(|error| error.to_string())
            .and_then(|reply| {
                reply
                    .body()
                    .deserialize::<u32>()
                    .map_err(|error| error.to_string())
            });
            let ours = matches!(owner_pid, Ok(owner) if owner == pid);
            if owners.get(&item) != Some(&owner_pid) {
                eprintln!(
                    "StatusNotifierWatcher item {item}: GetConnectionUnixProcessID={owner_pid:?}; test controller PID={pid}"
                );
                owners.insert(item.clone(), owner_pid);
            }
            if !ours {
                continue;
            }
            let item_path = if item_path.is_empty() {
                "/StatusNotifierItem"
            } else {
                item_path
            };
            let notifier = block_on(Proxy::new(
                bus,
                service,
                item_path,
                "org.kde.StatusNotifierItem",
            ))
            .expect("watcher's registered StatusNotifierItem");
            let path: zbus::OwnedObjectPath = block_on(notifier.get_property("Menu"))
                .expect("StatusNotifierItem's advertised Menu");
            let menu = block_on(Proxy::new(
                bus,
                service,
                path.as_str(),
                "com.canonical.dbusmenu",
            ))
            .expect("advertised dbusmenu");
            let (_, root) = block_on(
                menu.call::<_, _, (u32, Layout)>("GetLayout", &(0i32, -1i32, Vec::<String>::new())),
            )
            .unwrap_or_else(|error| panic!("GetLayout for {service}{path} failed: {error}"));
            if !saw_menu {
                eprintln!("GetLayout for {service}{path} returned a menu for PID {pid}");
                saw_menu = true;
            }
            if let Some(id) = label_id(root, &wanted) {
                block_on(
                    menu.call::<_, _, ()>("Event", &(id, "clicked", Variant::from(0i32), 0u32)),
                )
                .expect("tray click");
                return;
            }
        }
        assert!(
            Instant::now() < deadline,
            "install tray entry was not found for PID {pid}; read its advertised menu: {saw_menu}"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn cancel_question(pid: u32, title: &str, page: &str) {
    let status = Command::new("timeout").args(["30", "python3", "-c", r#"
import sys, time
from pathlib import Path
import gi
gi.require_version('Atspi', '2.0')
from gi.repository import Atspi, GLib
pid, title, page = int(sys.argv[1]), sys.argv[2], sys.argv[3]
Atspi.init()
def descendants(node):
    yield node
    for i in range(node.get_child_count()):
        child = node.get_child_at_index(i)
        if child:
            yield from descendants(child)
def belongs(n):
    if n == pid: return True
    try: return any(line.split() == ['PPid:', str(pid)] for line in (Path('/proc') / str(n) / 'status').read_text().splitlines())
    except OSError: return False
end = time.monotonic() + 25
clicked = False
while time.monotonic() < end:
    try:
        root = Atspi.get_desktop(0)
        nodes = [n for i in range(root.get_child_count()) if (app := root.get_child_at_index(i)) and belongs(app.get_process_id()) for n in descendants(app) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
        names = [n.get_name() for n in nodes]
        if not clicked and title in names:
            buttons = [n for n in nodes if n.get_name() == 'Cancel' and n.get_role() != Atspi.Role.LABEL]
            for button in buttons:
                action = button.get_action_iface()
                if action and action.get_n_actions() and action.do_action(0):
                    clicked = True
                    break
        elif clicked and title not in names and page in names:
            sys.exit(0)
    except GLib.Error:
        pass
    time.sleep(.1)
raise SystemExit('consent did not open and leave Preferences visible after Cancel')
"#, &pid.to_string(), title, page]).status().expect("AT-SPI probe");
    assert!(status.success(), "the consent did not open and close");
}

/// Removes the integration of the test instance on every exit, a panic included.
struct IntegrationGuard {
    home: std::path::PathBuf,
    config: std::path::PathBuf,
    data: std::path::PathBuf,
    desktop: String,
}

impl Drop for IntegrationGuard {
    fn drop(&mut self) {
        let action: [&str; 3] = if self.desktop == "GNOME" {
            ["gnome-extension", "remove", "--yes"]
        } else {
            ["kwin-script", "remove", "--yes"]
        };
        let _ = Command::new(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
        )
        .args(action)
        .env("HOME", &self.home)
        .env("XDG_CONFIG_HOME", &self.config)
        .env("XDG_DATA_HOME", &self.data)
        .env("XDG_STATE_HOME", self.home.join("state"))
        .env("XDG_CACHE_HOME", self.home.join("cache"))
        .env("XDG_CURRENT_DESKTOP", &self.desktop)
        .env("XDG_SESSION_TYPE", "wayland")
        .env("TESSERA_LANG", "en")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
        if self.desktop == "KDE" {
            let _ = Command::new("gdbus")
                .args([
                    "call",
                    "--session",
                    "--dest",
                    "org.kde.KWin",
                    "--object-path",
                    "/Scripting",
                    "--method",
                    "org.kde.kwin.Scripting.unloadScript",
                    "tessera-kwin-wayland",
                ])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

pub fn run(profile: &str, desktop: &str) {
    let test = "tray_integration_install_live";
    if !crate::common::test_env::require_profile(test, &[profile]) {
        return;
    }
    if std::env::var("TESSERA_FIRST_START_MISSING").as_deref()
        != Ok(if desktop == "GNOME" { "gnome" } else { "kwin" })
    {
        crate::common::test_env::unrun(
            test,
            "TESSERA_FIRST_START_MISSING",
            "requires a private compositor with the integration absent",
        );
        return;
    }
    // The session guard is the one of the first-start consent tests: a profile prepared without
    // the integration, in a throwaway container or a dedicated VM.
    let bus = block_on(Connection::session()).expect("private session bus");
    if !owner(&bus, WATCHER) {
        crate::common::test_env::unrun(
            test,
            "StatusNotifierWatcher",
            "GNOME requires the AppIndicator extension; KDE requires its tray watcher",
        );
        return;
    }
    if owner(&bus, tessera_ui::APPLICATION_ID) {
        crate::common::test_env::unrun(
            test,
            "private application session",
            "another Tessera instance owns the session bus name",
        );
        return;
    }
    let home = tempfile::tempdir().unwrap();
    let config = home.path().join("config");
    let data = home.path().join("data");
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(
        config.join("tessera/tessera.yml"),
        "tiling-enabled: false\n",
    )
    .unwrap();
    let (variable, library) = if desktop == "KDE" {
        ("TESSERA_UI_QT_PLUGIN_DIR", "libtessera_ui_plugin_qt.so")
    } else {
        ("TESSERA_UI_PLUGIN_PREBUILT", "libtessera_ui_plugin_gtk.so")
    };
    let Some(dir) = std::env::var_os(variable) else {
        crate::common::test_env::unrun(test, variable, "the prebuilt UI provider is required");
        return;
    };
    if !std::path::Path::new(&dir).join(library).is_file() {
        crate::common::test_env::unrun(test, variable, "the prebuilt UI provider is missing");
        return;
    }
    let mut cmd = Command::new(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
    );
    cmd.arg("--autostart")
        .env("HOME", home.path())
        .env("XDG_CONFIG_HOME", &config)
        .env("XDG_DATA_HOME", &data)
        .env("XDG_STATE_HOME", home.path().join("state"))
        .env("XDG_CACHE_HOME", home.path().join("cache"))
        .env("XDG_CURRENT_DESKTOP", desktop)
        .env("XDG_SESSION_TYPE", "wayland")
        .env("TESSERA_LANG", "en")
        .env("TESSERA_UI_PLUGIN_DIR", dir)
        .env(
            "TESSERA_UI",
            if desktop == "KDE" { "qt" } else { "adwaita" },
        )
        .env("QT_LINUX_ACCESSIBILITY_ALWAYS_ON", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::inherit());
    let _integration = IntegrationGuard {
        home: home.path().to_path_buf(),
        config: config.clone(),
        data: data.clone(),
        desktop: desktop.to_owned(),
    };
    let mut process = crate::live_harness::Controller(cmd.spawn().expect("start test controller"));
    let installed = if desktop == "GNOME" {
        data.join("gnome-shell/extensions/tessera-integration@tesseratiling.app")
    } else {
        data.join("kwin/scripts/tessera-kwin-wayland")
    };
    assert!(!installed.exists());
    let localizer = Localizer::with_locale("en");
    let title = localizer.text(if desktop == "GNOME" {
        "ui-integration-shell-question-install"
    } else {
        "ui-integration-script-question-install"
    });
    let page = localizer.text("ui-tab-session");
    for window in ["closed", "already open"] {
        click_install(&bus, process.0.id());
        cancel_question(process.0.id(), &title, &page);
        assert!(
            !installed.exists(),
            "Cancel must not install the integration when Preferences was {window}"
        );
    }
    assert!(process.alive(), "the controller must remain running");
}
