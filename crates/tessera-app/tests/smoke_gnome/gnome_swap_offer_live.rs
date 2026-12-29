// SPDX-License-Identifier: GPL-3.0-or-later
//! Swap offers on the real GNOME Shell and compositor.

use crate::common::test_env;
use crate::gnome_drag_retile_live::{assert_fixture_ready, scratch};
use crate::gnome_live::{Client, connect_observer, observed_frames, socket, window_titled};
use crate::live_harness::{Controller, tessera};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;
use tessera_core::geometry::Rect;

#[path = "../smoke_shared/swap_offer.rs"]
mod scenario;

struct GnomeDesktop<'a> {
    pointer: &'a mut Pointer,
}

impl scenario::Desktop for GnomeDesktop<'_> {
    fn press_button(&mut self, label: &str) {
        let code = format!(
            r#"JSON.stringify((() => {{ let found = null; function walk(o) {{ if (o.constructor?.name === 'NotificationMessage' && o.notification.body?.includes('do not fit')) {{ let b = o._buttonBox.get_children().find(b => b.label === {label:?}); if (b && b.mapped) {{ let [x,y]=b.get_transformed_position(); let [w,h]=b.get_transformed_size(); found=[Math.round(x+w/2),Math.round(y+h/2)]; }} }} for (const c of o.get_children?.() || []) walk(c); }} walk(Main.panel.statusArea.dateMenu.menu.actor); return found; }})())"#
        );
        let result = shell(&code);
        let raw = result.split('\'').nth(1).expect("button coordinates");
        let coordinates: Vec<i32> = serde_json::from_str(raw).expect("visible button coordinates");
        assert_eq!(coordinates.len(), 2, "the button {label} is not visible");
        self.pointer.press_at(coordinates[0], coordinates[1]);
        self.pointer.release_at(coordinates[0], coordinates[1]);
    }

    fn capture(&mut self, case: &str) {
        let opened = shell(
            "(() => { Main.panel.statusArea.dateMenu.menu.open(); let hit=false; function walk(o) { if(o.constructor?.name === 'NotificationMessageGroup' && o.source.notifications.some(n => n.body?.includes('do not fit'))) { o.expand(); hit=true; } for(const c of o.get_children?.() || []) walk(c); } walk(Main.panel.statusArea.dateMenu.menu.actor); return hit; })()",
        );
        assert!(
            opened.contains("'true'"),
            "the offer is not visible in the GNOME tray"
        );
        std::thread::sleep(Duration::from_millis(500));
        let path = format!("/tmp/tessera-swap-gnome-{case}.png");
        let result = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.gnome.Shell.Screenshot",
                "--object-path",
                "/org/gnome/Shell/Screenshot",
                "--method",
                "org.gnome.Shell.Screenshot.Screenshot",
                "false",
                "false",
                &path,
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("true"),
            "GNOME screenshot failed: {}",
            String::from_utf8_lossy(&result.stderr)
        );
        eprintln!("capture: {path}");
    }
}

const WINDOW: &str = r#"
import gi, sys
gi.require_version('Gtk', '4.0')
from gi.repository import Gtk, GLib
Gtk.init()
w = Gtk.Window(title=sys.argv[1])
w.set_default_size(500, 400)
w.set_size_request(int(sys.argv[2]), int(sys.argv[3]))
w.present()
GLib.MainLoop().run()
"#;

fn shell(code: &str) -> String {
    let out = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Shell",
            "--object-path",
            "/org/gnome/Shell",
            "--method",
            "org.gnome.Shell.Eval",
            code,
        ])
        .output()
        .expect("gdbus is installed");
    assert!(
        out.status.success(),
        "Shell Eval failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result = String::from_utf8(out.stdout).unwrap();
    assert!(result.starts_with("(true,"), "Shell refused Eval: {result}");
    result
}

fn ensure_clean_shell() {
    shell(
        "(() => { for (const item of Object.values(Main.panel.statusArea)) if (item?.menu?.isOpen) item.menu.close(); return true; })()",
    );
    let clean = shell("Main.modalCount === 0");
    assert!(
        clean.contains("'true'"),
        "GNOME retains a modal grab: {}",
        shell(
            "JSON.stringify({mode:Main.actionMode,actors:Main.modalActorFocusStack.map(e=>String(e.actor))})"
        )
    );
}

fn offer_exists() -> bool {
    shell("Main.messageTray.getSources().some(s => s.notifications.some(n => n.body?.includes('do not fit') && n._actions.some(a => a._label === 'Use this layout and swap')))").contains("'true'")
}

fn centre(frame: Rect) -> (i32, i32) {
    (
        frame.x() + frame.width() as i32 / 2,
        frame.y() + frame.height() as i32 / 2,
    )
}

fn run(apply: bool) {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    ensure_clean_shell();
    let (dir, config) = scratch();
    std::fs::write(config.join("tessera/tessera.yml"), "layouts: [tall, 3column-left]\nmouse-swaps-windows: true\nnotification-style: system\nfloat-small-windows: false\n").unwrap();
    assert_fixture_ready();
    let mut pointer = Pointer::start(&dir);
    pointer.move_to(2880, 540);
    let names = [
        "swap-evidence-main",
        "swap-evidence-side-a",
        "swap-evidence-side-b",
    ];
    let _main = Controller(
        Command::new("python3")
            .args(["-c", WINDOW, names[0], "400", "700"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let _side_a = Client::spawn(&[], &dir, names[1]);
    let _side_b = Client::spawn(&[], &dir, names[2]);
    let (mut observer, _) = connect_observer(&socket());
    let ids: Vec<_> = names
        .iter()
        .map(|name| window_titled(&mut observer, name).window.raw())
        .collect();
    drop(observer);
    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let mut controller = Controller(
        tessera(
            env!("CARGO_BIN_EXE_tessera"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .unwrap(),
    );
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let frames = observed_frames(&socket(), &ids);
        if frames.as_ref().is_some_and(|frames| {
            frames.len() == 3
                && frames.iter().all(|frame| frame.x() >= 1920)
                && frames[0].height() > 700
                && frames[1].height() < 700
        }) {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "fixture setup timeout: tessera alive={}, config={}, monitor/workspace/windows={}, observed ids={ids:?}, frames={frames:?}, tessera log={}",
            controller.alive(),
            std::fs::read_to_string(config.join("tessera/tessera.yml")).unwrap_or_default(),
            shell(
                "JSON.stringify({monitors:global.display.get_n_monitors(),workspaces:global.workspace_manager.n_workspaces,windows:global.get_window_actors().map(a=>({title:a.meta_window.get_title(),monitor:a.meta_window.get_monitor(),workspace:a.meta_window.get_workspace()?.index()}))})"
            ),
            std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default()
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    let before = observed_frames(&socket(), &ids).unwrap();
    eprintln!("before swap: {before:?}");
    let mut desktop = GnomeDesktop {
        pointer: &mut pointer,
    };
    scenario::exercise(
        &mut desktop,
        if apply { "apply" } else { "dismiss" },
        if apply {
            scenario::Decision::Apply
        } else {
            scenario::Decision::Dismiss
        },
        1920,
        || observed_frames(&socket(), &ids).expect("the Shell lists every fixture window"),
        |desktop| {
            desktop
                .pointer
                .drag((centre(before[0]).0, before[0].y() + 20), centre(before[1]));
            let deadline = Instant::now() + Duration::from_secs(12);
            while !offer_exists() {
                assert!(
                    Instant::now() < deadline,
                    "the real swap produced no actionable offer; log: {}",
                    std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default()
                );
                std::thread::sleep(Duration::from_millis(100));
            }
        },
    );
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn apply_moves_only_after_consent_on_the_second_monitor() {
    run(true);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn dismiss_keeps_all_windows_in_place() {
    run(false);
}
