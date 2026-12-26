// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "linux")]
//! Against the shipped `main.js` in a real headless `kwin_wayland --virtual`, the compositor
//! is killed and restarted, and the daemon must reconnect under a new epoch.
//! the `kwin-wayland` live session runs `<compiled smoke_kwin_restart test binary>`. It is its own test
//! binary, hence its own container run, because it replaces the profile's compositor: tests that
//! share the first compositor must not run after it. Outside that profile, or outside a disposable
//! container (a VM's real Plasma session), it reports UNRUN: it kills every `kwin_wayland` it sees.
//! The global shortcuts with Shift and a sign are proven here too: that test changes the keyboard
//! layouts of its compositor, so it needs a private one (nextest gives each test its own).

use std::fs;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};
use tessera_backend_bridge::submit_focus;
use tessera_backend_kwin::fake_script::transport;

use tessera_backend::facets::{
    HotkeyRegisterOutcome, KeyBinding, KeyChord, Modifiers, ShortcutAction,
};
use tessera_backend::operation::{OperationId, OperationResult};
use tessera_backend::registry::{BackendEvent, BackendFactory, SessionDriver};
use tessera_backend_kwin::protocol::LIVENESS_MS;
use tessera_backend_kwin::{KWinIpcClient, KWinWaylandAdapter, Timeouts};
use tessera_backend_test_support::pointer::Keyboard;
use tessera_core::layout::WindowId;

const TEST_LIVENESS: Duration = Duration::from_millis(LIVENESS_MS * 2 / 15);

#[path = "smoke_kwin/kwin_live.rs"]
mod kwin_live;
#[path = "support/test_env.rs"]
mod test_env;

use kwin_live::{Client, Kind, Start, await_hello, serving, wait_for};

/// Starts a replacement `kwin_wayland`, the way `entrypoint-wayland.sh` started the first one;
/// the environment (bus, runtime dir, data home, socket name) is inherited from the container.
/// Never killed: the container ends with its processes. A thread reaps it if it exits earlier.
fn start_replacement_kwin() {
    let socket = std::env::var("WAYLAND_DISPLAY").expect("the profile sets WAYLAND_DISPLAY");
    let mut child = Command::new("kwin_wayland")
        .args(["--virtual", "--xwayland", "--no-lockscreen", "--socket"])
        .arg(socket)
        .args(["--width", "1920", "--height", "1080", "--output-count", "2"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("kwin_wayland is part of the kwin-session image");
    thread::spawn(move || child.wait());
}

/// The pids of the live `kwin_wayland` processes. A killed one stays a zombie (its parent, the
/// entrypoint's shell, became this test binary by `exec`), so state `Z` does not count.
fn kwin_pids() -> Vec<String> {
    let mut pids = Vec::new();
    for entry in fs::read_dir("/proc").expect("/proc is readable") {
        let path = entry.expect("a /proc entry").path();
        let Ok(stat) = fs::read_to_string(path.join("stat")) else {
            continue;
        };
        // `pid (comm) state ...`: comm may hold spaces and parentheses, so cut at the last `)`.
        let Some((head, tail)) = stat.rsplit_once(')') else {
            continue;
        };
        let alive = tail
            .trim_start()
            .chars()
            .next()
            .is_some_and(|state| state != 'Z');
        if alive && head.ends_with("(kwin_wayland") {
            pids.push(path.file_name().unwrap().to_string_lossy().into_owned());
        }
    }
    pids
}

/// After `kwin_wayland` restarts, the new compositor's script says `Hello` again; the daemon
/// admits it once the former session went silent, under a new epoch, and the old epoch is dead.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_restarted_compositor_reconnects_under_a_new_epoch() {
    if !test_env::require_profile("wayland_restart", &["kwin-wayland"])
        || !test_env::throwaway_shell("wayland_restart")
    {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    // Short test window derives from the shared `LIVENESS_MS` production value.
    let timeouts = Timeouts {
        liveness: TEST_LIVENESS,
        ..Timeouts::default()
    };
    let (client, _service) = serving(timeouts);
    let mut clients = vec![Client::spawn_kind(
        dir.path(),
        Kind::QtWayland,
        Start::Normal,
        "tessera-restart-a",
    )];
    await_hello(&client, dir.path(), &mut clients);
    let former = client.epoch();
    assert_ne!(former, 0);

    // The restart as a crash: SIGKILL (a SIGTERM shutdown of the virtual compositor hung past the
    // deadline), so nothing is cleaned up and the former session just goes silent.
    drop(clients);
    let victims = kwin_pids();
    assert!(!victims.is_empty(), "no kwin_wayland to restart");
    let status = Command::new("kill")
        .arg("-KILL")
        .args(&victims)
        .status()
        .expect("kill is part of the kwin-session image");
    assert!(status.success());
    wait_for("the former kwin_wayland to exit", || {
        kwin_pids().is_empty().then_some(())
    });
    start_replacement_kwin();
    wait_for("the new compositor on the bus", || {
        Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.KWin",
                "--object-path",
                "/KWin",
                "--method",
                "org.freedesktop.DBus.Peer.Ping",
            ])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .ok()
            .filter(|status| status.success())
    });

    // The new script's load-time `Hello` is refused while the former session is live; a window
    // event retries it after the backoff, so windows are opened until the session is replaced.
    let mut clients = Vec::new();
    wait_for("the restarted compositor's Hello", || {
        if client.is_connected() && client.epoch() > former {
            return Some(());
        }
        clients.push(Client::spawn_kind(
            dir.path(),
            Kind::QtWayland,
            Start::Normal,
            &format!("tessera-restart-{}", clients.len()),
        ));
        thread::sleep(Duration::from_secs(2));
        (client.is_connected() && client.epoch() > former).then_some(())
    });
    let epoch = client.epoch();
    assert!(epoch > former, "reconnect must open a new epoch");

    // The old epoch is dead: nothing stamped with it is applied, and the new one works.
    let stale = submit_focus(
        &mut transport(&client),
        former,
        OperationId::FIRST,
        WindowId::new(1),
    );
    assert!(
        !matches!(&stale, Ok(result) if result.is_applied()),
        "an operation of the former epoch must not apply: {stale:?}"
    );
    client
        .fetch_snapshot()
        .expect("a snapshot from the restarted compositor");
    assert_eq!(client.epoch(), epoch);
}

// evdev key codes.
const LEFT_CTRL: u16 = 29;
const LEFT_SHIFT: u16 = 42;
const LEFT_ALT: u16 = 56;
/// The key of an ABNT2 keyboard that types `/`.
const KEY_RO: u16 = 89;

/// The 13 default shortcuts with Shift and a sign, then one the person recorded: the configured
/// key, whether Ctrl is held with Alt and Shift, and the key that types it in the US layout.
const SIGN_SHORTCUTS: [(&str, bool, u16); 14] = [
    ("/", false, 53),
    (",", false, 51),
    (".", false, 52),
    ("1", true, 2),
    ("2", true, 3),
    ("3", true, 4),
    ("4", true, 5),
    ("5", true, 6),
    ("6", true, 7),
    ("7", true, 8),
    ("8", true, 9),
    ("9", true, 10),
    ("0", true, 11),
    ("minus", false, 12),
];

/// Every one of [`SIGN_SHORTCUTS`] fires from real key codes in the US and in the ABNT2 layout,
/// and the entry an earlier release left under the configured form goes away.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shortcuts_with_shift_and_a_sign_fire_in_us_and_abnt2() {
    sign_shortcuts_fire(&[("us", ""), ("br", "abnt2")]);
}

/// With no second layout to read it from, KDE looks for the dead key of ABNT2 itself.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn shortcuts_with_shift_and_a_sign_fire_with_abnt2_alone() {
    sign_shortcuts_fire(&[("br", "abnt2")]);
}

/// Gives the private KWin `layouts` (each with its variant) and presses [`SIGN_SHORTCUTS`] in
/// each of them.
fn sign_shortcuts_fire(layouts: &[(&str, &str)]) {
    if !test_env::require_profile("sign_shortcuts", &["kwin-wayland"])
        || !test_env::throwaway_shell("sign_shortcuts")
    {
        return;
    }
    use_layouts(layouts);
    let dir = tempfile::tempdir().unwrap();
    let (client, service) = serving(Timeouts::default());
    let mut clients = Vec::new();
    await_hello(&client, dir.path(), &mut clients);
    let adapter = KWinWaylandAdapter::with_client(Arc::clone(&client));
    let driver = adapter.open(&adapter.probe()).expect("the session");
    let bindings: Vec<KeyBinding> = SIGN_SHORTCUTS
        .iter()
        .zip(1..)
        .map(|(&(key, control, _), number)| KeyBinding {
            chord: KeyChord {
                key: key.to_owned(),
                modifiers: Modifiers {
                    control,
                    alt: true,
                    shift: true,
                    super_key: false,
                },
            },
            action: ShortcutAction::ThrowToWorkspace(number),
        })
        .collect();

    // An earlier release registered the configured form, as the daemon still does before it has
    // read the layout.
    register(&client, driver.as_ref(), &bindings);
    let earlier = "'tessera:Alt+Shift+/'";
    assert!(shortcut_list().contains(earlier), "{}", shortcut_list());

    client.follow_layout(service.clone());
    let mut keyboard = Keyboard::start();
    let mut missed = Vec::new();
    for (index, &(layout, _)) in layouts.iter().enumerate() {
        if index > 0 {
            keyboard_layouts("setLayout", &[&index.to_string()]);
        }
        wait_for("the daemon to read the layout", || {
            let events = driver.events().expect("events");
            events
                .contains(&BackendEvent::KeyboardLayoutChanged)
                .then_some(())
        });
        register(&client, driver.as_ref(), &bindings);
        wait_for("the entry of the earlier release to go", || {
            (!shortcut_list().contains(earlier)).then_some(())
        });
        for (binding, &(key, control, code)) in bindings.iter().zip(&SIGN_SHORTCUTS) {
            let code = if layout == "br" && key == "/" {
                KEY_RO
            } else {
                code
            };
            let fired = press(&mut keyboard, driver.as_ref(), control, code);
            if fired != [binding.action] {
                missed.push(format!("{layout}: {key} fired {fired:?}"));
            }
        }
    }
    assert!(missed.is_empty(), "{missed:#?}\n{}", shortcut_list());
}

/// Gives the private KWin `layouts`, the first one in use. KWin reads `kxkbrc` again when
/// `KConfig` announces a change, as `kwriteconfig6 --notify` does. One announcement follows the
/// whole file: KWin does not always read a second change that comes right after the first.
fn use_layouts(layouts: &[(&str, &str)]) {
    let names: Vec<&str> = layouts.iter().map(|&(name, _)| name).collect();
    let variants: Vec<&str> = layouts.iter().map(|&(_, variant)| variant).collect();
    let config = std::env::var("XDG_CONFIG_HOME").expect("the profile sets XDG_CONFIG_HOME");
    fs::write(
        Path::new(&config).join("kxkbrc"),
        format!("[Layout]\nUse=true\nVariantList={}\n", variants.join(",")),
    )
    .expect("the config home of the profile is private");
    let status = Command::new("kwriteconfig6")
        .args(["--notify", "--file", "kxkbrc", "--group", "Layout"])
        .args(["--key", "LayoutList", &names.join(",")])
        .status()
        .expect("kwriteconfig6 is part of a Plasma system");
    assert!(status.success());
    wait_for("the layouts of KWin", || {
        let listed = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.kde.keyboard",
                "--object-path",
                "/Layouts",
                "--method",
                "org.kde.KeyboardLayouts.getLayoutsList",
            ])
            .output()
            .expect("gdbus is part of the kwin-session image");
        String::from_utf8_lossy(&listed.stdout)
            .contains(&format!("'{}'", names[names.len() - 1]))
            .then_some(())
    });
}

fn keyboard_layouts(method: &str, arguments: &[&str]) {
    let method = format!("org.kde.KeyboardLayouts.{method}");
    let mut call = vec![
        "call",
        "--session",
        "--dest",
        "org.kde.keyboard",
        "--object-path",
        "/Layouts",
        "--method",
        &method,
    ];
    call.extend_from_slice(arguments);
    gdbus(&call);
}

/// The entries of KWin in the shortcut list of KDE, as `gdbus` prints them.
fn shortcut_list() -> String {
    gdbus(&[
        "call",
        "--session",
        "--dest",
        "org.kde.kglobalaccel",
        "--object-path",
        "/component/kwin",
        "--method",
        "org.kde.kglobalaccel.Component.allShortcutInfos",
    ])
}

fn gdbus(arguments: &[&str]) -> String {
    let output = Command::new("gdbus")
        .args(arguments)
        .output()
        .expect("gdbus is part of the kwin-session image");
    assert!(
        output.status.success(),
        "gdbus {arguments:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Registers `bindings` as the app does: a session takes no change before it has read a snapshot.
fn register(client: &KWinIpcClient, driver: &dyn SessionDriver, bindings: &[KeyBinding]) {
    client.fetch_snapshot().expect("a snapshot of the session");
    let answer = driver
        .hotkey_register()
        .expect("the script registers shortcuts")
        .register(bindings)
        .expect("the script answers");
    assert!(
        matches!(
            &answer,
            OperationResult::Applied {
                observed: HotkeyRegisterOutcome::Executed { collisions },
                ..
            } if collisions.is_empty()
        ),
        "{answer:?}"
    );
}

/// Presses `code` with Alt and Shift, and Ctrl when `control`, and gives the actions the daemon
/// triggered. KDE takes the keys of a new entry on its own time, so an unanswered press is
/// repeated for a few seconds.
fn press(
    keyboard: &mut Keyboard,
    driver: &dyn SessionDriver,
    control: bool,
    code: u16,
) -> Vec<ShortcutAction> {
    let triggered = || -> Vec<ShortcutAction> {
        let events = driver.events().expect("events").into_iter();
        events
            .filter_map(|event| match event {
                BackendEvent::ShortcutTriggered(action) => Some(action),
                _ => None,
            })
            .collect()
    };
    let chord = [LEFT_CTRL, LEFT_ALT, LEFT_SHIFT, code];
    let chord = &chord[usize::from(!control)..];
    triggered(); // a late answer to the press before
    let end = Instant::now() + Duration::from_secs(3);
    loop {
        keyboard.chord(chord);
        thread::sleep(Duration::from_millis(300));
        let mut fired = triggered();
        if !fired.is_empty() || Instant::now() >= end {
            fired.dedup();
            return fired;
        }
    }
}
