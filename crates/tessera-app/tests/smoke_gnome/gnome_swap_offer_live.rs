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
use scenario as swap_offer;
#[path = "../smoke_shared/swap_offer_acceptance.rs"]
mod acceptance;

const NAMES: [&str; 4] = [
    "swap-evidence-1",
    "swap-evidence-2",
    "swap-evidence-3",
    "swap-evidence-4",
];
const CONFIG: &str = "layouts: [tall, wide]\nnew-windows-to-main: false\nwindow-margins: true\nwindow-margin-size: 5\nnotification-style: system\nfloat-small-windows: false\n";

pub(crate) fn shell(code: &str) -> String {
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

fn decode_shell_value(output: &str) -> String {
    let encoded = output
        .split('\'')
        .nth(1)
        .unwrap_or_else(|| panic!("Shell reply has no quoted value: {output:?}"));
    serde_json::from_str(encoded)
        .unwrap_or_else(|error| panic!("Shell reply is not a JSON string: {output:?}: {error}"))
}

pub(crate) fn shell_value(code: &str) -> String {
    decode_shell_value(&shell(code))
}

#[test]
fn shell_reply_decodes_json_quoted_work_area() {
    assert_eq!(
        decode_shell_value("(true, '\"1920,0,1920,1080\"')"),
        "1920,0,1920,1080"
    );
}

pub(crate) fn ensure_clean_shell() {
    shell(
        "(() => { for (const item of Object.values(Main.panel.statusArea)) if (item?.menu?.isOpen) item.menu.close(); return true; })()",
    );
    assert!(
        shell("Main.modalCount === 0").contains("'true'"),
        "GNOME retains a modal grab: {}",
        shell(
            "JSON.stringify({mode:Main.actionMode,actors:Main.modalActorFocusStack.map(e=>String(e.actor))})"
        )
    );
}

fn numbers(code: &str) -> Vec<i32> {
    let raw = shell(code);
    let decoded = decode_shell_value(&raw);
    decoded
        .split(',')
        .map(|part| {
            part.parse().unwrap_or_else(|error| {
                panic!("invalid compositor coordinate in raw Shell reply {raw:?}: {error}")
            })
        })
        .collect()
}

fn work_area() -> Rect {
    let value = numbers(
        "(() => { const r=global.workspace_manager.get_active_workspace().get_work_area_for_monitor(1); return [r.x,r.y,r.width,r.height].join(','); })()",
    );
    Rect::new(value[0], value[1], value[2] as u32, value[3] as u32)
        .expect("second monitor work area")
}

fn extents(title: &str) -> FrameExtents {
    let code = format!(
        "(() => {{ const w=global.get_window_actors().map(a=>a.meta_window).find(w=>w.get_title()==={title:?}); if(!w || typeof w.get_client_content_rect !== 'function') return 'unknown'; const f=w.get_frame_rect(),c=w.get_client_content_rect(); if(!f || !c) return 'unknown'; return [f.x,f.y,f.width,f.height,c.x,c.y,c.width,c.height].join(','); }})()"
    );
    let value = shell_value(&code);
    if value == "unknown" {
        tessera_backend_test_support::live_session::exit_unrun(
            "gnome_swap_offer",
            "frame extents",
            "the compositor cannot report client content geometry",
        );
    }
    let values: Vec<i32> = value
        .split(',')
        .map(|part| part.parse().expect("window rectangle coordinate"))
        .collect();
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
        Self {
            dir,
            config,
            pointer,
            windows: Vec::new(),
            ids: Vec::new(),
            controller: None,
        }
    }

    /// Presses the middle of the actor that the expression `pick` finds in the current swap
    /// message `o`.
    fn press_in_notice(&mut self, pick: &str) {
        shell("Main.panel.statusArea.dateMenu.menu.open(); true");
        let code = format!(
            "(() => {{ let found=''; function walk(o) {{ const n=o.notification; if(o.constructor?.name==='NotificationMessage' && !global.__tesseraSwapBefore.includes(n) && n?.title==='Tessera' && (n.body?.includes('This swap does not fit here') || n.body?.includes('swapped places'))) {{ if(!o.expanded) o.expand(); let b={pick}; if(b && b.mapped) {{ let [x,y]=b.get_transformed_position(); let [w,h]=b.get_transformed_size(); if([x,y,w,h].every(Number.isFinite) && w>0 && h>0) found=[Math.round(x+w/2),Math.round(y+h/2)].join(','); }} }} for(const c of o.get_children?.() || []) walk(c); }} walk(Main.panel.statusArea.dateMenu.menu.actor); return found; }})()"
        );
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let coords = loop {
            let value = shell_value(&code);
            if !value.is_empty() {
                break value
                    .split(',')
                    .map(|part| {
                        part.parse::<i32>().unwrap_or_else(|error| {
                            panic!("coordinate in Shell reply {value:?}: {error}")
                        })
                    })
                    .collect::<Vec<_>>();
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the notification never showed {pick}"
            );
            std::thread::sleep(Duration::from_millis(100));
        };
        assert_eq!(coords.len(), 2, "the actor must be visible");
        self.pointer.press_at(coords[0], coords[1]);
        self.pointer.release_at(coords[0], coords[1]);
    }
}

impl scenario::Desktop for GnomeDesktop {
    fn start(&mut self, config: &str) {
        std::fs::write(self.config.join("tessera/tessera.yml"), config).unwrap();
        let log = std::fs::File::create(self.dir.join("tessera.log")).unwrap();
        let binary = tessera_app_test_support::harness::cli::cli_test_binary();
        self.controller = Some(Controller(
            tessera(
                binary.to_str().expect("UTF-8 executable path"),
                env!("CARGO_TARGET_TMPDIR"),
                &self.config,
            )
            .args(["--autostart", "--tiling-enabled", "--log"])
            .stdout(Stdio::from(log.try_clone().unwrap()))
            .stderr(Stdio::from(log))
            .spawn()
            .expect("the real application starts"),
        ));
    }

    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<FrameExtents> {
        assert!(!minimum_sizes.is_empty() && minimum_sizes.len() <= NAMES.len());
        for (name, &minimum) in NAMES.iter().zip(minimum_sizes) {
            self.windows
                .push(Client::spawn_sized(&[], &self.dir, name, minimum));
            let (mut observer, _) = connect_observer(&socket());
            self.ids
                .push(window_titled(&mut observer, name).window.raw());
        }
        NAMES
            .iter()
            .take(minimum_sizes.len())
            .map(|name| extents(name))
            .collect()
    }

    fn frames(&mut self) -> Vec<Rect> {
        observed_frames(&socket(), &self.ids).unwrap_or_default()
    }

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
        shell(
            "global.__tesseraSwapBefore = Main.messageTray.getSources().flatMap(s => s.notifications); true",
        );
        crate::gnome_multi_output_live::press_swap_main(&self.dir);
    }

    fn press_button(&mut self, label: &str) {
        self.press_in_notice(&format!(
            "o._buttonBox?.get_children().find(b=>b.label==={label:?})"
        ));
    }

    fn press_body(&mut self) {
        self.press_in_notice(
            "(function text(n) { if(n.text?.includes?.('This swap does not fit here')) return n; for(const c of n.get_children?.() || []) { const hit=text(c); if(hit) return hit; } return null; })(o)",
        );
    }

    fn capture(&mut self, case: &str) {
        let opened = shell(
            "(() => { Main.panel.statusArea.dateMenu.menu.open(); let hit=false; function walk(o) { if(o.constructor?.name === 'NotificationMessageGroup' && o.source.notifications.some(n => !global.__tesseraSwapBefore.includes(n) && n.title==='Tessera' && n.body?.includes('This swap does not fit here'))) { o.expand(); hit=true; } for(const c of o.get_children?.() || []) walk(c); } walk(Main.panel.statusArea.dateMenu.menu.actor); return hit; })()",
        );
        assert!(
            opened.contains("'true'"),
            "the offer is not visible in the GNOME tray"
        );
        std::thread::sleep(Duration::from_millis(500));
        let expanded = shell(
            "(() => { let hit=false; function walk(o) { if(o.constructor?.name==='NotificationMessage' && !global.__tesseraSwapBefore.includes(o.notification) && o.notification?.title==='Tessera' && o.notification.body?.includes('This swap does not fit here')) { o.expand(); hit=true; } for(const c of o.get_children?.() || []) walk(c); } walk(Main.panel.statusArea.dateMenu.menu.actor); return hit; })()",
        );
        assert!(
            expanded.contains("'true'"),
            "the current Tessera notice could not be expanded"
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

    fn notice_text(&mut self) -> String {
        shell_value(
            "(() => { let n=Main.messageTray.getSources().flatMap(s=>s.notifications).findLast(n=>!global.__tesseraSwapBefore.includes(n) && n.title==='Tessera' && n.body?.includes('This swap does not fit here')); return n ? n.body.replaceAll(\"'\",'') : ''; })()",
        )
    }

    fn button_visible(&mut self, label: &str) -> bool {
        let code = format!(
            "(() => {{ let found=false; function walk(o) {{ if(o.constructor?.name==='NotificationMessage' && !global.__tesseraSwapBefore.includes(o.notification) && o.notification?.title==='Tessera' && o.notification.body?.includes('This swap does not fit here')) found ||= o._buttonBox?.get_children().some(b=>b.label==={label:?} && b.mapped) ?? false; for(const c of o.get_children?.() || []) walk(c); }} walk(Main.panel.statusArea.dateMenu.menu.actor); return found; }})()"
        );
        shell(&code).contains("'true'")
    }

    fn stop(&mut self) {
        shell("delete global.__tesseraSwapBefore; true");
        shell("Main.panel.statusArea.dateMenu.menu.close(); true");
        self.controller.take();
        self.windows.clear();
        self.ids.clear();
    }
}

impl Drop for GnomeDesktop {
    fn drop(&mut self) {
        scenario::Desktop::stop(self);
    }
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_uses_adwaita_hud() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = scenario::scaled_offer_minima(work, &cycle);
    let config = CONFIG.replace("notification-style: system", "notification-style: hud");
    let setup = scenario::setup(&mut desktop, &config, &sizes, work);
    let expected = scenario::prove_offer(work, &setup.frame_minima, &cycle);
    let log = std::fs::read_to_string(desktop.dir.join("tessera.log")).unwrap();
    assert!(
        log.contains("the user interface uses the adwaita provider"),
        "Adwaita was not selected: {log}"
    );
    let pid = desktop.controller.as_ref().unwrap().0.id();
    scenario::hud_offer(&mut desktop, pid, &expected, || {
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
                "/tmp/tessera-swap-gnome-adwaita-hud.png",
            ])
            .output()
            .unwrap();
        assert!(
            result.status.success() && String::from_utf8_lossy(&result.stdout).contains("true"),
            "GNOME HUD screenshot failed"
        );
    });
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_shortcut_control() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let _ = scenario::setup(&mut desktop, CONFIG, &[(0, 0); 4], work);
    scenario::shortcut_control(&mut desktop, work.x());
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_apply_and_undo() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimum_sizes = scenario::scaled_offer_minima(work, &cycle);
    let setup = scenario::setup(&mut desktop, CONFIG, &minimum_sizes, work);
    let expected = scenario::prove_offer(work, &setup.frame_minima, &cycle);
    let before = scenario::exercise(
        &mut desktop,
        "apply",
        scenario::Decision::Apply,
        work.x(),
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    scenario::undo(&mut desktop, &before);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_dismiss_keeps_frames() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minima = scenario::scaled_offer_minima(work, &cycle);
    let setup = scenario::setup(&mut desktop, CONFIG, &minima, work);
    let expected = scenario::prove_offer(work, &setup.frame_minima, &cycle);
    scenario::exercise(
        &mut desktop,
        "dismiss",
        scenario::Decision::Dismiss,
        work.x(),
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_body_press_keeps_frames() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minima = scenario::scaled_offer_minima(work, &cycle);
    scenario::theme(&mut desktop, "body", CONFIG, &minima, work, &cycle);
    scenario::body_press(&mut desktop);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_expiry_keeps_frames() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minima = scenario::scaled_offer_minima(work, &cycle);
    scenario::theme(&mut desktop, "expiry", CONFIG, &minima, work, &cycle);
    assert!(
        scenario::Desktop::button_visible(&mut desktop, "Use this layout and swap"),
        "expiry check requires an initially visible action"
    );
    let lifetime = Duration::from_millis(
        u64::from(
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT
                .notice
                .action_timeout_ms,
        ) + 1000,
    );
    let observed = scenario::expiry(&mut desktop, lifetime);
    assert!(
        matches!(
            observed,
            scenario::ExpiryObservation::NoVisibleButton
                | scenario::ExpiryObservation::StaleButtonRejected
        ),
        "the initially visible action gave an unexpected expiry observation: {observed:?}"
    );
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_no_fit_has_no_suggestion() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minima = scenario::scaled_no_fit_minima(work, &cycle);
    let setup = scenario::setup(&mut desktop, CONFIG, &minima, work);
    scenario::prove_no_fit(work, &setup.frame_minima, &cycle, 3);
    scenario::no_fit(&mut desktop, "no-fit", 3, "No other layout has room");
}

struct ColorScheme(String);
impl ColorScheme {
    fn get() -> Self {
        let result = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "color-scheme"])
            .output()
            .expect("gsettings");
        assert!(result.status.success(), "cannot read GNOME color scheme");
        Self(
            String::from_utf8(result.stdout)
                .unwrap()
                .trim()
                .trim_matches('\'')
                .to_owned(),
        )
    }
    fn set(value: &str) {
        let result = Command::new("gsettings")
            .args(["set", "org.gnome.desktop.interface", "color-scheme", value])
            .status()
            .expect("gsettings");
        assert!(result.success(), "cannot set GNOME color scheme to {value}");
    }
}
impl Drop for ColorScheme {
    fn drop(&mut self) {
        let _ = Command::new("gsettings")
            .args([
                "set",
                "org.gnome.desktop.interface",
                "color-scheme",
                &self.0,
            ])
            .status();
    }
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_picture_in_light_and_dark() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let _restore = ColorScheme::get();
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minima = scenario::scaled_offer_minima(work, &cycle);
    for (case, scheme) in [("light", "prefer-light"), ("dark", "prefer-dark")] {
        ColorScheme::set(scheme);
        scenario::theme(&mut desktop, case, CONFIG, &minima, work, &cycle);
    }
}

/// The frames of the windows of `pid`, as the Shell tells them; empty without a window.
fn window_rects(pid: u32) -> String {
    shell_value(&format!(
        "global.get_window_actors().map(a => a.meta_window).filter(w => w.get_pid() === {pid}).map(w => {{ const r = w.get_frame_rect(); return [r.x, r.y, r.width, r.height].join(' '); }}).join(';')"
    ))
}

impl acceptance::Application for GnomeDesktop {
    fn pid(&self) -> u32 {
        self.controller
            .as_ref()
            .expect("a running application")
            .0
            .id()
    }

    fn has_window(&mut self) -> bool {
        !window_rects(acceptance::Application::pid(self)).is_empty()
    }

    fn open_layouts(&mut self) {
        // The opened tray holds the input of the session.
        shell("Main.panel.statusArea.dateMenu.menu.close(); true");
        acceptance::open_layouts();
    }
}

/// The pixels of the one window of `pid`, which is the HUD, as a digest; `None` without a window.
fn hud_pixels(pid: u32) -> Option<Vec<u8>> {
    let rect = window_rects(pid);
    if rect.is_empty() {
        return None;
    }
    let sides: Vec<&str> = rect.split_whitespace().collect();
    assert!(
        sides.len() == 4 && !rect.contains(';'),
        "one HUD window: {rect:?}"
    );
    let path = format!("/tmp/tessera-swap-gnome-motion-{pid}.png");
    let shot = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.gnome.Shell.Screenshot",
            "--object-path",
            "/org/gnome/Shell/Screenshot",
            "--method",
            "org.gnome.Shell.Screenshot.ScreenshotArea",
        ])
        .args(&sides)
        .args(["false", &path])
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&shot.stdout).contains("true"));
    // The file carries its time of creation: only the pixels are compared.
    let digest = Command::new("/usr/bin/python3")
        .args([
            "-c",
            "import gi,sys,hashlib; gi.require_version('GdkPixbuf','2.0'); from gi.repository import GdkPixbuf; print(hashlib.sha256(GdkPixbuf.Pixbuf.new_from_file(sys.argv[1]).get_pixels()).hexdigest())",
            &path,
        ])
        .output()
        .unwrap();
    assert!(digest.status.success() && !digest.stdout.is_empty());
    Some(digest.stdout)
}

/// The animation switch of the session, put back when the guard drops. The Shell also turns
/// animations off by itself without hardware rendering or during remote access, whatever the
/// switch says: it is told not to while the guard lives.
struct Animations {
    switch: String,
    forced: String,
}

impl Animations {
    fn set(enabled: bool) -> Self {
        let read = Command::new("gsettings")
            .args(["get", "org.gnome.desktop.interface", "enable-animations"])
            .output()
            .expect("gsettings");
        let switch = String::from_utf8(read.stdout).unwrap().trim().to_owned();
        assert!(
            switch == "true" || switch == "false",
            "animation switch: {switch:?}"
        );
        let forced = shell_value("String(global.force_animations)");
        assert!(
            forced == "true" || forced == "false",
            "forced animations: {forced:?}"
        );
        let guard = Self { switch, forced };
        shell("global.force_animations = true; true");
        Self::write(if enabled { "true" } else { "false" });
        // What a new application reads.
        let deadline = std::time::Instant::now() + Duration::from_secs(5);
        loop {
            let portal = Command::new("gdbus")
                .args([
                    "call",
                    "--session",
                    "--dest",
                    "org.freedesktop.portal.Desktop",
                    "--object-path",
                    "/org/freedesktop/portal/desktop",
                    "--method",
                    "org.freedesktop.portal.Settings.ReadOne",
                    "org.gnome.desktop.interface",
                    "enable-animations",
                ])
                .output()
                .expect("gdbus is installed");
            let answer = String::from_utf8_lossy(&portal.stdout).into_owned();
            if answer.contains(if enabled { "<true>" } else { "<false>" }) {
                return guard;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "the session never reported animations {enabled}: {answer:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn write(value: &str) {
        assert!(
            Command::new("gsettings")
                .args([
                    "set",
                    "org.gnome.desktop.interface",
                    "enable-animations",
                    value
                ])
                .status()
                .expect("gsettings")
                .success()
        );
    }
}

impl Drop for Animations {
    fn drop(&mut self) {
        Self::write(&self.switch);
        shell(&format!("global.force_animations = {}; true", self.forced));
    }
}

fn hud_motion_case(reduced: bool) {
    let _animations = Animations::set(!reduced);
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = scenario::scaled_offer_minima(work, &cycle);
    let config = CONFIG.replace("notification-style: system", "notification-style: hud");
    scenario::setup(&mut desktop, &config, &sizes, work);
    let pid = desktop.controller.as_ref().unwrap().0.id();
    acceptance::hud_motion(&mut desktop, pid, reduced, || hud_pixels(pid));
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_hud_moves_with_motion_enabled() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    hud_motion_case(false);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_hud_stands_still_under_reduce_motion() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    hud_motion_case(true);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_outside_the_cycle() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [tessera_core::layout::LayoutId::Tall];
    let sizes = scenario::scaled_offer_minima(work, &cycle);
    let config = CONFIG.replace("layouts: [tall, wide]", "layouts: [tall]");
    assert_ne!(config, CONFIG, "the cycle was not narrowed");
    let setup = scenario::setup(&mut desktop, &config, &sizes, work);
    let expected = scenario::prove_offer(work, &setup.frame_minima, &cycle);
    assert!(expected.outside_cycle);
    let before = scenario::exercise(
        &mut desktop,
        "outside",
        scenario::Decision::Apply,
        work.x(),
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    scenario::undo(&mut desktop, &before);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_stale_offer_is_refused_before_expiry() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = scenario::scaled_offer_minima(work, &cycle);
    scenario::setup(&mut desktop, CONFIG, &sizes, work);
    acceptance::stale(&mut desktop, Duration::from_secs(8), |desktop| {
        drop(desktop.windows.remove(1));
        desktop.ids.remove(1);
    });
}

const LIFETIME: Duration = Duration::from_secs(8);

/// Starts the application on the `style` channel with an offer from `cycle` ready to be asked for.
fn ready(
    style: &str,
    cycle: &[tessera_core::layout::LayoutId],
) -> (GnomeDesktop, scenario::ExpectedOffer) {
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let sizes = scenario::scaled_offer_minima(work, cycle);
    let keys: Vec<_> = cycle.iter().map(|layout| layout.key()).collect();
    let config = CONFIG
        .replace(
            "notification-style: system",
            &format!("notification-style: {style}"),
        )
        .replace(
            "layouts: [tall, wide]",
            &format!("layouts: [{}]", keys.join(", ")),
        );
    let setup = scenario::setup(&mut desktop, &config, &sizes, work);
    let expected = scenario::prove_offer(work, &setup.frame_minima, cycle);
    (desktop, expected)
}

const CYCLE: [tessera_core::layout::LayoutId; 2] = [
    tessera_core::layout::LayoutId::Tall,
    tessera_core::layout::LayoutId::Wide,
];

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_hud_dismiss_keeps_frames() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let (mut desktop, expected) = ready("hud", &CYCLE);
    acceptance::hud_dismiss(&mut desktop, LIFETIME, &expected);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_hud_without_a_fitting_layout_only_explains() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let mut desktop = GnomeDesktop::new();
    let work = work_area();
    let minima = scenario::scaled_no_fit_minima(work, &CYCLE);
    let config = CONFIG.replace("notification-style: system", "notification-style: hud");
    let setup = scenario::setup(&mut desktop, &config, &minima, work);
    scenario::prove_no_fit(work, &setup.frame_minima, &CYCLE, 3);
    acceptance::hud_no_fit(&mut desktop);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_hud_offer_outside_the_cycle() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let (mut desktop, expected) = ready("hud", &CYCLE[..1]);
    acceptance::hud_outside(&mut desktop, &expected);
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_hud_refuses_a_stale_offer() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let (mut desktop, _) = ready("hud", &CYCLE);
    acceptance::hud_stale(&mut desktop, LIFETIME, |desktop| {
        drop(desktop.windows.remove(1));
        desktop.ids.remove(1);
    });
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_system_notice_shows_no_hud() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let (mut desktop, _) = ready("system", &CYCLE);
    acceptance::system_channel_alone(&mut desktop);
}

/// The Layouts band shows the exchange on monitors that have no shape hint of their own.
fn require_standard_monitors() {
    let runtime = std::env::var_os("XDG_RUNTIME_DIR").expect("XDG_RUNTIME_DIR");
    let rows = crate::common::preferences_control::snapshot(
        &PathBuf::from(runtime).join("tessera-control.sock"),
    )
    .layout_suggestions;
    if rows.is_empty()
        || rows.iter().any(|row| {
            row.class != tessera_core::layout::OutputClass::Standard || row.layout.is_some()
        })
    {
        tessera_backend_test_support::live_session::exit_unrun(
            "gnome_swap_offer",
            "monitors",
            &format!("not all Standard without a hint: {rows:?}"),
        );
    }
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_accepted_from_layouts_after_a_body_press() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let (mut desktop, expected) = ready("system", &CYCLE);
    require_standard_monitors();
    acceptance::press_the_text(&mut desktop);
    acceptance::accept_from_layouts(&mut desktop, &expected);
}

/// The notification service of the Shell without its `actions` capability, given back on drop.
struct Buttonless;

impl Buttonless {
    fn set() -> Self {
        let guard = Self;
        shell(
            "Main.notificationDaemon._fdoNotificationDaemon.GetCapabilities = () => ['body', 'body-markup', 'icon-static', 'persistence']; true",
        );
        let answer = Command::new("gdbus")
            .args([
                "call",
                "--session",
                "--dest",
                "org.freedesktop.Notifications",
                "--object-path",
                "/org/freedesktop/Notifications",
                "--method",
                "org.freedesktop.Notifications.GetCapabilities",
            ])
            .output()
            .expect("gdbus is installed");
        let capabilities = String::from_utf8_lossy(&answer.stdout).into_owned();
        if !capabilities.contains("'body'") || capabilities.contains("'actions'") {
            // The process ends here without a drop.
            drop(guard);
            tessera_backend_test_support::live_session::exit_unrun(
                "gnome_swap_offer",
                "notification service",
                &format!("it still offers buttons: {capabilities:?}"),
            );
        }
        guard
    }
}

impl Drop for Buttonless {
    fn drop(&mut self) {
        shell("delete Main.notificationDaemon._fdoNotificationDaemon.GetCapabilities; true");
    }
}

#[test]
#[ignore = "requires a private GNOME Wayland session"]
fn real_swap_offer_without_buttons_is_accepted_from_layouts() {
    if !test_env::require_profile("gnome_swap_offer_live", &["gnome-wayland"]) {
        return;
    }
    let _service = Buttonless::set();
    let (mut desktop, expected) = ready("system", &CYCLE);
    let before = scenario::Desktop::frames(&mut desktop);
    scenario::focus_fourth(&mut desktop);
    let watch = scenario::Desktop::watch_notices(&mut desktop, "swap_buttonless");
    scenario::Desktop::press_shortcut(&mut desktop, "swap-main");
    let sent = scenario::NoticeWatch::wait_for(&*watch, "Open Layouts to respond.");
    assert!(
        sent.actions.is_empty(),
        "buttons were sent: {:?}",
        sent.actions
    );
    assert!(
        !acceptance::Application::has_window(&mut desktop),
        "the notice also came as a card"
    );
    assert_eq!(
        scenario::Desktop::frames(&mut desktop),
        before,
        "the offer moved a window"
    );
    acceptance::accept_from_layouts(&mut desktop, &expected);
}
