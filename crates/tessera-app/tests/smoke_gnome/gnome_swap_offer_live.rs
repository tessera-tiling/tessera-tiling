// SPDX-License-Identifier: GPL-3.0-or-later
//! Real GNOME swap-offer checks through the shipped extension and notification service.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

use crate::common::test_env;
use crate::gnome_drag_retile_live::{assert_fixture_ready, scratch};
use crate::gnome_live::{Client, connect_observer, observed_frames, socket, window_titled};
use crate::live_harness::{Controller, tessera};
use tessera_backend::FrameExtents;
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;
use tessera_core::geometry::Rect;

#[path = "../smoke_shared/swap_offer.rs"]
mod scenario;

const NAMES: [&str; 4] = ["swap-evidence-1", "swap-evidence-2", "swap-evidence-3", "swap-evidence-4"];
const CONFIG: &str = "layouts: [tall, wide]\nnew-windows-to-main: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nfloat-small-windows: false\n";

fn shell(code: &str) -> String {
    let out = Command::new("gdbus").args(["call", "--session", "--dest", "org.gnome.Shell", "--object-path", "/org/gnome/Shell", "--method", "org.gnome.Shell.Eval", code]).output().expect("gdbus is installed");
    assert!(out.status.success(), "Shell Eval failed: {}", String::from_utf8_lossy(&out.stderr));
    let result = String::from_utf8(out.stdout).unwrap();
    assert!(result.starts_with("(true,"), "Shell refused Eval: {result}");
    result
}

fn shell_value(code: &str) -> String {
    let output = shell(code);
    output.split('\'').nth(1).expect("Shell returned a string").to_owned()
}

fn ensure_clean_shell() {
    shell("(() => { for (const item of Object.values(Main.panel.statusArea)) if (item?.menu?.isOpen) item.menu.close(); return true; })()");
    assert!(shell("Main.modalCount === 0").contains("'true'"), "GNOME retains a modal grab: {}", shell("JSON.stringify({mode:Main.actionMode,actors:Main.modalActorFocusStack.map(e=>String(e.actor))})"));
}

fn numbers(code: &str) -> Vec<i32> {
    shell_value(code).split(',').map(|part| part.parse().expect("compositor rectangle coordinate")).collect()
}

fn work_area() -> Rect {
    let value = numbers("(() => { const r=global.workspace_manager.get_active_workspace().get_work_area_for_monitor(1); return [r.x,r.y,r.width,r.height].join(','); })()");
    Rect::new(value[0], value[1], value[2] as u32, value[3] as u32).expect("second monitor work area")
}

fn extents(title: &str) -> FrameExtents {
    let code = format!("(() => {{ const w=global.get_window_actors().map(a=>a.meta_window).find(w=>w.get_title()==={title:?}); if(!w || typeof w.get_client_content_rect !== 'function') return 'unknown'; const f=w.get_frame_rect(),c=w.get_client_content_rect(); if(!f || !c) return 'unknown'; return [f.x,f.y,f.width,f.height,c.x,c.y,c.width,c.height].join(','); }})()");
    let value = shell_value(&code);
    if value == "unknown" {
        tessera_backend_test_support::live_session::exit_unrun("gnome_swap_offer", "frame extents", "the compositor cannot report client content geometry");
    }
    let values: Vec<i32> = value.split(',').map(|part| part.parse().expect("window rectangle coordinate")).collect();
    let frame = Rect::new(values[0], values[1], values[2] as u32, values[3] as u32).unwrap();
    let client = Rect::new(values[4], values[5], values[6] as u32, values[7] as u32).unwrap();
    FrameExtents::between(frame, client).expect("client rectangle must lie inside its frame")
}

struct GnomeDesktop {
    dir: PathBuf,
    config: PathBuf,
    pointer: Pointer,
    windows: Vec<Client>,
    ids: Vec<u64>,
    controller: Option<Controller>,
}

impl GnomeDesktop {
    fn new() -> Self {
        ensure_clean_shell();
        assert_fixture_ready();
        let (dir, config) = scratch();
        let mut pointer = Pointer::start(&dir);
        pointer.move_to(2880, 540);
        Self { dir, config, pointer, windows: Vec::new(), ids: Vec::new(), controller: None }
    }
}

impl scenario::Desktop for GnomeDesktop {
    fn start(&mut self, config: &str) {
        std::fs::write(self.config.join("tessera/tessera.yml"), config).unwrap();
        let log = std::fs::File::create(self.dir.join("tessera.log")).unwrap();
        self.controller = Some(Controller(tessera(env!("CARGO_BIN_EXE_tessera"), env!("CARGO_TARGET_TMPDIR"), &self.config).args(["--autostart", "--tiling-enabled", "--log"]).stdout(Stdio::from(log.try_clone().unwrap())).stderr(Stdio::from(log)).spawn().expect("the real application starts")));
    }

    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<FrameExtents> {
        assert_eq!(minimum_sizes.len(), NAMES.len());
        for (name, &minimum) in NAMES.iter().zip(minimum_sizes) {
            self.windows.push(Client::spawn_sized(&[], &self.dir, name, minimum));
            let (mut observer, _) = connect_observer(&socket());
            self.ids.push(window_titled(&mut observer, name).window.raw());
        }
        NAMES.iter().map(|name| extents(name)).collect()
    }

    fn frames(&mut self) -> Vec<Rect> { observed_frames(&socket(), &self.ids).unwrap_or_default() }

    fn focus_window(&mut self, index: usize) {
        let frame = self.frames()[index];
        let x = frame.x() + frame.width() as i32 / 2;
        let y = frame.y() + frame.height() as i32 / 2;
        self.pointer.press_at(x, y);
        self.pointer.release_at(x, y);
    }

    fn focused_window(&mut self) -> Option<usize> {
        let name = shell_value("global.display.focus_window?.get_title() || ''");
        NAMES.iter().position(|candidate| *candidate == name)
    }

    fn press_shortcut(&mut self, name: &str) {
        assert_eq!(name, "swap-main");
        crate::gnome_multi_output_live::press_swap_main(&self.dir);
    }

    fn press_button(&mut self, label: &str) {
        let code = format!("(() => {{ let found=''; function walk(o) {{ if(o.constructor?.name==='NotificationMessage') {{ let b=o._buttonBox.get_children().find(b=>b.label==={label:?}); if(b && b.mapped) {{ let [x,y]=b.get_transformed_position(); let [w,h]=b.get_transformed_size(); found=[Math.round(x+w/2),Math.round(y+h/2)].join(','); }} }} for(const c of o.get_children?.() || []) walk(c); }} walk(Main.panel.statusArea.dateMenu.menu.actor); return found; }})()");
        let coords = numbers(&code);
        assert_eq!(coords.len(), 2, "the named action must be visible");
        self.pointer.press_at(coords[0], coords[1]);
        self.pointer.release_at(coords[0], coords[1]);
    }

    fn capture(&mut self, case: &str) {
        let opened = shell("(() => { Main.panel.statusArea.dateMenu.menu.open(); let hit=false; function walk(o) { if(o.constructor?.name === 'NotificationMessageGroup' && o.source.notifications.some(n => n.body?.includes('do not fit'))) { o.expand(); hit=true; } for(const c of o.get_children?.() || []) walk(c); } walk(Main.panel.statusArea.dateMenu.menu.actor); return hit; })()");
        assert!(opened.contains("'true'"), "the offer is not visible in the GNOME tray");
        std::thread::sleep(Duration::from_millis(500));
        let path = format!("/tmp/tessera-swap-gnome-{case}.png");
        let result = Command::new("gdbus").args(["call", "--session", "--dest", "org.gnome.Shell.Screenshot", "--object-path", "/org/gnome/Shell/Screenshot", "--method", "org.gnome.Shell.Screenshot.Screenshot", "false", "false", &path]).output().unwrap();
        assert!(result.status.success() && String::from_utf8_lossy(&result.stdout).contains("true"), "GNOME screenshot failed: {}", String::from_utf8_lossy(&result.stderr));
        eprintln!("capture: {path}");
    }

    fn notice_text(&mut self) -> String {
        shell_value("(() => { let n=Main.messageTray.getSources().flatMap(s=>s.notifications).findLast(n=>n.body?.includes('do not fit')); return n ? n.body.replaceAll(\"'\",'') : ''; })()")
    }

    fn stop(&mut self) {
        self.controller.take();
        self.windows.clear();
        self.ids.clear();
    }
}

impl Drop for GnomeDesktop {
    fn drop(&mut self) { scenario::Desktop::stop(self); }
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_shortcut_control() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) { return; }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let _ = scenario::setup(&mut desktop, CONFIG, &[(0, 0); 4], work);
    scenario::shortcut_control(&mut desktop, work.x());
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_apply_and_undo() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) { return; }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [tessera_core::layout::LayoutId::Tall, tessera_core::layout::LayoutId::Wide];
    let minimum_sizes = scenario::scaled_offer_minima(work, &cycle);
    let setup = scenario::setup(&mut desktop, CONFIG, &minimum_sizes, work);
    let expected = scenario::prove_offer(work, &setup.frame_minima, &cycle);
    let before = scenario::exercise(&mut desktop, "apply", scenario::Decision::Apply, work.x(), &expected, &tessera_i18n::Localizer::with_locale("en"));
    scenario::undo(&mut desktop, &before);
}
