// SPDX-License-Identifier: GPL-3.0-or-later
//! Real Xfce application and notification actions.
use crate::{common, swap_offer, ui_plugin};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

#[path = "../smoke_shared/swap_offer_acceptance.rs"]
mod acceptance;

fn swap_notice_count() -> usize {
    let script = r#"import gi
gi.require_version('Atspi','2.0')
from gi.repository import Atspi
Atspi.init()
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
root=Atspi.get_desktop(0)
apps=[root.get_child_at_index(i) for i in range(root.get_child_count())]
apps=[a for a in apps if a and a.get_name()=='xfce4-notifyd']
if not apps: raise SystemExit('xfce4-notifyd accessibility tree not found')
count=0
for a in apps:
 for i in range(a.get_child_count()):
  frame=a.get_child_at_index(i)
  if not frame: continue
  names=[n.get_name() or '' for n in walk(frame) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
  if 'Tessera' in names and any(('This swap does not fit here' in s and ('Suggested layout:' in s or 'No other layout has room' in s)) or 'swapped places' in s for s in names): count+=1
print(count)"#;
    let output = Command::new("/usr/bin/python3")
        .args(["-c", script])
        .output()
        .expect("Xfce notice count");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .unwrap()
        .trim()
        .parse()
        .expect("Xfce notice count")
}

/// Whether no swap notice is left. The one an earlier case sent stays for its time after that
/// application ended.
fn no_notice_left() -> bool {
    let until = Instant::now() + Duration::from_secs(12);
    while swap_notice_count() > 0 {
        if Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    true
}

fn require_unambiguous_notice(before: bool) {
    let clear = if before {
        no_notice_left()
    } else {
        swap_notice_count() <= 1
    };
    if !clear {
        tessera_backend_test_support::live_session::exit_unrun(
            "xfce_swap_offer",
            "notification",
            "aviso igual já presente",
        );
    }
}

struct Xfce {
    display: String,
    conn: RustConnection,
    root: u32,
    windows: Vec<common::x11_session::TitledWindow>,
    dir: tempfile::TempDir,
    config: String,
    app: Option<Child>,
    app_generation: usize,
}
impl Xfce {
    fn new() -> Self {
        let display = std::env::var("DISPLAY").unwrap();
        let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[screen].root;
        common::x11::require_monitor(&conn, root, "xfce_swap_offer", xfce_work());
        tessera_ui_linux_test_support::gtk::x11::require_free_keyboard(
            "xfce_swap_offer",
            Some(&display),
        );
        Self {
            display,
            conn,
            root,
            windows: Vec::new(),
            dir: tempfile::tempdir().unwrap(),
            config: String::new(),
            app: None,
            app_generation: 0,
        }
    }

    /// Raises the fixture windows in their order. The application fills the layout from the
    /// lowest window up, and xfwm4 can open a window below an earlier one.
    fn stack_in_order(&self) {
        let ids: Vec<u32> = self.windows.iter().map(|window| window.id()).collect();
        for id in &ids {
            assert!(
                Command::new("xdotool")
                    .args(["windowactivate", "--sync", &id.to_string()])
                    .status()
                    .unwrap()
                    .success()
            );
        }
        let stacking = self
            .conn
            .intern_atom(false, b"_NET_CLIENT_LIST_STACKING")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let reply = self
                .conn
                .get_property(
                    false,
                    self.root,
                    stacking,
                    x11rb::protocol::xproto::AtomEnum::WINDOW,
                    0,
                    u32::MAX,
                )
                .unwrap()
                .reply()
                .unwrap();
            let stacked: Vec<u32> = reply
                .value32()
                .expect("a list of windows")
                .filter(|id| ids.contains(id))
                .collect();
            if stacked == ids {
                return;
            }
            assert!(
                Instant::now() < deadline,
                "the fixture windows {ids:?} are stacked as {stacked:?}"
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Presses the button `named` (`button`) or the text that contains it (`body`).
    fn press_in_notice(&mut self, named: &str, mode: &str) {
        require_unambiguous_notice(false);
        let script = r#"import gi,sys,time
gi.require_version('Atspi','2.0')
from gi.repository import Atspi
Atspi.init()
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
def wanted(n):
 name,role=n.get_name() or '',n.get_role_name()
 if sys.argv[2]=='body': return sys.argv[1] in name and role=='label'
 return name==sys.argv[1] and role in ('push button','button')
for _ in range(100):
 d=Atspi.get_desktop(0)
 matches=[]
 for i in range(d.get_child_count()):
  a=d.get_child_at_index(i)
  if a and a.get_name()=='xfce4-notifyd':
   for j in range(a.get_child_count()):
    frame=a.get_child_at_index(j)
    if not frame: continue
    nodes=[n for n in walk(frame) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
    names=[n.get_name() or '' for n in nodes]
    if 'Tessera' in names and any(('This swap does not fit here' in s and ('Suggested layout:' in s or 'No other layout has room' in s)) or 'swapped places' in s for s in names): matches.append(nodes)
 if len(matches)>1: sys.exit(4)
 if len(matches)==1:
  for n in matches[0]:
   if wanted(n):
    r=n.get_component_iface().get_extents(Atspi.CoordType.SCREEN)
    if r.width > 0 and r.height > 0:
     print(r.x+r.width//2, r.y+r.height//2); sys.exit(0)
 time.sleep(.1)
sys.exit('visible part of the notification not found: '+sys.argv[1])"#;
        let output = Command::new("/usr/bin/python3")
            .args(["-c", script, named, mode])
            .output()
            .unwrap();
        if output.status.code() == Some(4) {
            tessera_backend_test_support::live_session::exit_unrun(
                "xfce_swap_offer",
                "notification",
                "aviso igual já presente",
            );
        }
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let coordinates = String::from_utf8(output.stdout).unwrap();
        let mut coordinates = coordinates.split_whitespace();
        let x = coordinates.next().expect("x coordinate");
        let y = coordinates.next().expect("y coordinate");
        assert!(
            Command::new("xdotool")
                .args(["mousemove", x, y, "click", "1"])
                .status()
                .unwrap()
                .success()
        );
    }
}
impl Drop for Xfce {
    fn drop(&mut self) {
        swap_offer::Desktop::stop(self);
    }
}
impl swap_offer::Desktop for Xfce {
    fn start(&mut self, config: &str) {
        self.config = config.to_owned();
    }
    fn open_windows(&mut self, minimum_sizes: &[(u32, u32)]) -> Vec<tessera_backend::FrameExtents> {
        for (i, &minimum) in minimum_sizes.iter().enumerate() {
            let title = format!("tessera-xfce-swap-{i}");
            let window =
                common::x11_session::map_window_with_minimum_size(&self.display, &title, minimum)
                    .expect("X11 fixture window");
            assert!(
                Command::new("xdotool")
                    .args(["windowmove", &window.id().to_string(), "2500", "100"])
                    .status()
                    .unwrap()
                    .success()
            );
            self.windows.push(window);
        }
        self.stack_in_order();
        let cfg = self.dir.path().join("config/tessera");
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::write(cfg.join("tessera.yml"), &self.config).unwrap();
        self.app_generation += 1;
        let log_path = format!(
            "/tmp/tessera-xfce-swap-app-{}-{}.log",
            std::process::id(),
            self.app_generation
        );
        eprintln!("application log: {log_path}");
        let log = std::fs::File::create(log_path).unwrap();
        self.app = Some(
            // `UNRUN` ends this process with no drop: the application ends with it, or it would
            // manage the windows of the next case.
            Command::new("setpriv")
                .args(["--pdeathsig", "KILL"])
                .arg(common::cli::cli_test_binary())
                .args(["--autostart", "--tiling-enabled", "--log"])
                .env(
                    "TESSERA_UI_PLUGIN_DIR",
                    ui_plugin::dir(env!("CARGO_TARGET_TMPDIR")),
                )
                .env("TESSERA_LANG", "en")
                .env("XDG_CURRENT_DESKTOP", "XFCE")
                .env("XDG_SESSION_TYPE", "x11")
                .env("HOME", self.dir.path())
                .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
                .env("XDG_DATA_HOME", self.dir.path().join("data"))
                .env("XDG_STATE_HOME", self.dir.path().join("state"))
                .env("XDG_CACHE_HOME", self.dir.path().join("cache"))
                .env("WAYLAND_DISPLAY", "")
                .stdout(Stdio::from(log.try_clone().unwrap()))
                .stderr(Stdio::from(log))
                .spawn()
                .unwrap(),
        );
        let until = Instant::now() + Duration::from_secs(25);
        loop {
            let frames = swap_offer::Desktop::frames(self);
            if frames.len() == minimum_sizes.len()
                && frames.iter().all(|r| r.x() >= 2048)
                && frames[0].height() > 800
                && frames[1].height() < 800
            {
                eprintln!(
                    "config={:?} output=2048,0 2048x1152 frames={frames:?} tiled=true",
                    cfg.join("tessera.yml")
                );
                break;
            }
            assert!(Instant::now() < until, "fixture not tiled: {frames:?}");
            std::thread::sleep(Duration::from_millis(100));
        }
        let atom = self
            .conn
            .intern_atom(false, b"_NET_FRAME_EXTENTS")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        self.windows
            .iter()
            .map(|window| {
                let reply = self
                    .conn
                    .get_property(
                        false,
                        window.id(),
                        atom,
                        x11rb::protocol::xproto::AtomEnum::CARDINAL,
                        0,
                        4,
                    )
                    .unwrap()
                    .reply()
                    .unwrap();
                let values: Vec<u32> = reply.value32().expect("frame extents").collect();
                let [left, right, top, bottom] = values[..] else {
                    panic!("missing frame extents: {values:?}")
                };
                tessera_backend::FrameExtents::new(left, right, top, bottom)
            })
            .collect()
    }
    fn frames(&mut self) -> Vec<Rect> {
        self.windows
            .iter()
            .map(|w| {
                common::x11_session::read_visible_frame(&self.conn, self.root, w.id())
                    .expect("X11 frame")
            })
            .collect()
    }
    fn focus_window(&mut self, index: usize) {
        let target = self.windows[index].id();
        assert!(
            Command::new("xdotool")
                .args(["windowactivate", "--sync", &target.to_string()])
                .status()
                .unwrap()
                .success()
        );
    }
    fn focused_window(&mut self) -> Option<usize> {
        let active = self
            .conn
            .intern_atom(false, b"_NET_ACTIVE_WINDOW")
            .unwrap()
            .reply()
            .unwrap()
            .atom;
        let reply = self
            .conn
            .get_property(
                false,
                self.root,
                active,
                x11rb::protocol::xproto::AtomEnum::WINDOW,
                0,
                1,
            )
            .unwrap()
            .reply()
            .unwrap();
        let target = reply.value32()?.next()?;
        self.windows.iter().position(|window| window.id() == target)
    }
    fn press_shortcut(&mut self, name: &str) {
        assert_eq!(name, "swap-main");
        require_unambiguous_notice(true);
        assert!(
            Command::new("xdotool")
                .args(["key", "alt+shift+Return"])
                .status()
                .unwrap()
                .success()
        );
    }
    fn press_button(&mut self, label: &str) {
        self.press_in_notice(label, "button");
    }
    fn press_body(&mut self) {
        self.press_in_notice("This swap does not fit here", "body");
    }
    fn capture(&mut self, case: &str) {
        let _ = swap_offer::Desktop::notice_text(self);
        let path = format!("/tmp/tessera-xfce-swap-{case}.png");
        assert!(
            Command::new("import")
                .args(["-window", "root", &path])
                .status()
                .unwrap()
                .success()
        );
        eprintln!("capture: {path}");
    }
    fn notice_text(&mut self) -> String {
        require_unambiguous_notice(false);
        let script = r#"import gi,sys,time
gi.require_version('Atspi','2.0')
from gi.repository import Atspi
Atspi.init()
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
for _ in range(100):
 d=Atspi.get_desktop(0)
 for i in range(d.get_child_count()):
  a=d.get_child_at_index(i)
  if a and a.get_name()=='xfce4-notifyd':
   for j in range(a.get_child_count()):
    frame=a.get_child_at_index(j)
    if not frame: continue
    nodes=[n for n in walk(frame) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
    names=[n.get_name() for n in nodes if n.get_name()]
    if 'Tessera' in names and any('This swap does not fit here' in text and ('Suggested layout:' in text or 'No other layout has room' in text) for text in names):
     print('\n'.join(names)); sys.exit(0)
 time.sleep(.1)
sys.exit('visible swap offer not found')"#;
        let output = Command::new("/usr/bin/python3")
            .args(["-c", script])
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }
    fn button_visible(&mut self, label: &str) -> bool {
        require_unambiguous_notice(false);
        let script = r#"import gi,sys
gi.require_version('Atspi','2.0')
from gi.repository import Atspi
Atspi.init()
def walk(n):
 yield n
 for i in range(n.get_child_count()):
  c=n.get_child_at_index(i)
  if c: yield from walk(c)
d=Atspi.get_desktop(0)
for i in range(d.get_child_count()):
 a=d.get_child_at_index(i)
 if a and a.get_name()=='xfce4-notifyd':
  for j in range(a.get_child_count()):
   frame=a.get_child_at_index(j)
   if not frame: continue
   nodes=[n for n in walk(frame) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
   if any(n.get_name()=='Tessera' for n in nodes) and any('This swap does not fit here' in (n.get_name() or '') and ('Suggested layout:' in (n.get_name() or '') or 'No other layout has room' in (n.get_name() or '')) for n in nodes):
    print(int(any(n.get_name()==sys.argv[1] and n.get_role_name() in ('push button','button') for n in nodes))); sys.exit(0)
print(0)"#;
        let result = Command::new("/usr/bin/python3")
            .args(["-c", script, label])
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stderr)
        );
        String::from_utf8(result.stdout).unwrap().trim() == "1"
    }
    fn stop(&mut self) {
        if let Some(mut app) = self.app.take() {
            let _ = app.kill();
            let _ = app.wait();
        }
        self.windows.clear();
    }
}
const CONFIG: &str = "layouts: [tall, wide]\nnew-windows-to-main: false\nwindow-margins: true\nwindow-margin-size: 5\nfloat-small-windows: false\nnotification-style: system\ntiling-enabled: true\n";
#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn swap_offer_uses_gtk_hud() {
    let _turn = common::x11_session::display_turn();
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = swap_offer::scaled_offer_minima(work, &cycle);
    let config = CONFIG.replace("notification-style: system", "notification-style: hud");
    let setup = swap_offer::setup(&mut desktop, &config, &sizes, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &cycle);
    let log = std::fs::read_to_string(format!(
        "/tmp/tessera-xfce-swap-app-{}-{}.log",
        std::process::id(),
        desktop.app_generation
    ))
    .unwrap();
    assert!(
        log.contains("the user interface uses the gtk provider"),
        "GTK was not selected: {log}"
    );
    let pid = desktop.app.as_ref().unwrap().id();
    swap_offer::hud_offer(&mut desktop, pid, &expected, || {
        assert!(
            Command::new("import")
                .args(["-window", "root", "/tmp/tessera-swap-xfce-gtk-hud.png"])
                .status()
                .unwrap()
                .success()
        );
    });
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn shortcut_control_and_swap_offer() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimums = swap_offer::scaled_offer_minima(work, &cycle);
    eprintln!("work={work:?} scaled_minima={minimums:?}");
    swap_offer::setup(&mut desktop, CONFIG, &[(0, 0); 4], work);
    swap_offer::shortcut_control(&mut desktop, 2048);
    swap_offer::Desktop::stop(&mut desktop);
    let setup = swap_offer::setup(&mut desktop, CONFIG, &minimums, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &cycle);
    let before = swap_offer::exercise(
        &mut desktop,
        "offer-greybird-dark",
        swap_offer::Decision::Apply,
        2048,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    swap_offer::undo(&mut desktop, &before);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn dismiss_keeps_the_arrangement() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimums = swap_offer::scaled_offer_minima(work, &cycle);
    let setup = swap_offer::setup(&mut desktop, CONFIG, &minimums, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &cycle);
    swap_offer::exercise(
        &mut desktop,
        "dismiss-greybird-dark",
        swap_offer::Decision::Dismiss,
        2048,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn a_press_on_the_text_keeps_the_arrangement() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimums = swap_offer::scaled_offer_minima(work, &cycle);
    swap_offer::theme(&mut desktop, "body", CONFIG, &minimums, work, &cycle);
    swap_offer::body_press(&mut desktop);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn expired_offer_keeps_the_arrangement() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimums = swap_offer::scaled_offer_minima(work, &cycle);
    swap_offer::theme(
        &mut desktop,
        "expiry-greybird-dark",
        CONFIG,
        &minimums,
        work,
        &cycle,
    );
    let observed = swap_offer::expiry(&mut desktop, Duration::from_millis(8500));
    eprintln!("expiry observation: {observed:?}");
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn no_fit_notice_has_no_picture_or_actions() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimums = swap_offer::scaled_no_fit_minima(work, &cycle);
    let setup = swap_offer::setup(&mut desktop, CONFIG, &minimums, work);
    swap_offer::prove_no_fit(work, &setup.frame_minima, &cycle, 3);
    swap_offer::no_fit(
        &mut desktop,
        "no-fit-greybird-dark",
        3,
        "No other layout has room",
    );
}

/// The notification theme of the session, given back when the test process ends: `UNRUN` ends it
/// with no drop, so a shell that waits for the end of its input does it.
struct NotifyTheme {
    original: String,
    restorer: Child,
}
impl NotifyTheme {
    fn current() -> String {
        let output = Command::new("xfconf-query")
            .args(["-c", "xfce4-notifyd", "-p", "/theme"])
            .output()
            .unwrap();
        assert!(output.status.success(), "cannot read notification theme");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    }
    fn save() -> Self {
        let original = Self::current();
        let restorer = Command::new("sh")
            .args([
                "-c",
                "cat; exec xfconf-query -c xfce4-notifyd -p /theme -s \"$0\"",
                &original,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the shell that restores the theme");
        Self { original, restorer }
    }
    fn set(name: &str) {
        assert!(
            Command::new("xfconf-query")
                .args(["-c", "xfce4-notifyd", "-p", "/theme", "-s", name])
                .status()
                .unwrap()
                .success()
        );
        assert_eq!(Self::current(), name, "notification theme did not change");
    }
}
impl Drop for NotifyTheme {
    fn drop(&mut self) {
        drop(self.restorer.stdin.take());
        if !self.restorer.wait().is_ok_and(|status| status.success()) {
            eprintln!(
                "failed to restore notification theme to {:?}",
                self.original
            );
        }
    }
}

fn theme_case(theme: &str, case: &str) {
    let _turn = common::x11_session::display_turn();
    let original = NotifyTheme::save();
    let original_name = original.original.clone();
    NotifyTheme::set(theme);
    let mut desktop = Xfce::new();
    let work = Rect::new(2048, 0, 2048, 1152).unwrap();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let minimums = swap_offer::scaled_offer_minima(work, &cycle);
    let setup = swap_offer::setup(&mut desktop, CONFIG, &minimums, work);
    let expected = swap_offer::prove_offer(work, &setup.frame_minima, &cycle);
    swap_offer::exercise(
        &mut desktop,
        case,
        swap_offer::Decision::Dismiss,
        2048,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    swap_offer::Desktop::stop(&mut desktop);
    drop(original);
    assert_eq!(
        NotifyTheme::current(),
        original_name,
        "notification theme was not restored"
    );
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn offer_is_visible_in_greybird_bright() {
    theme_case("Greybird-bright", "theme-greybird-bright");
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn offer_is_visible_in_greybird_dark() {
    theme_case("Greybird", "theme-greybird-dark");
}

/// The visible windows of `pid` on the X server.
fn visible_windows(pid: u32) -> Vec<String> {
    let found = Command::new("xdotool")
        .args(["search", "--onlyvisible", "--pid", &pid.to_string()])
        .output()
        .unwrap();
    let found = String::from_utf8(found.stdout).unwrap();
    found.split_whitespace().map(str::to_owned).collect()
}

impl acceptance::Application for Xfce {
    fn pid(&self) -> u32 {
        self.app.as_ref().expect("a running application").id()
    }

    fn has_window(&mut self) -> bool {
        !visible_windows(acceptance::Application::pid(self)).is_empty()
    }
}

/// The pixels of the one window of `pid`, which is the HUD; `None` without a window.
fn hud_pixels(pid: u32) -> Option<Vec<u8>> {
    let windows = visible_windows(pid);
    if windows.is_empty() {
        return None;
    }
    assert_eq!(windows.len(), 1, "one HUD window: {windows:?}");
    let shot = Command::new("import")
        .args(["-window", &windows[0], "-depth", "8", "rgba:-"])
        .output()
        .unwrap();
    assert!(shot.status.success() && !shot.stdout.is_empty());
    Some(shot.stdout)
}

/// The animation switch of the session, put back when the test process ends.
struct Animations(Child);

impl Animations {
    fn set(enabled: bool) -> Self {
        let restorer = Command::new("sh")
            .args([
                "-c",
                "old=$(xfconf-query -c xsettings -p /Gtk/EnableAnimations 2>/dev/null); cat; \
                 if [ -n \"$old\" ]; then xfconf-query -c xsettings -p /Gtk/EnableAnimations -s \"$old\"; \
                 else xfconf-query -c xsettings -p /Gtk/EnableAnimations -r; fi",
            ])
            .stdin(Stdio::piped())
            .spawn()
            .expect("the shell that restores the animation switch");
        std::thread::sleep(Duration::from_millis(500));
        assert!(
            Command::new("xfconf-query")
                .args([
                    "-c",
                    "xsettings",
                    "-p",
                    "/Gtk/EnableAnimations",
                    "-n",
                    "-t",
                    "bool"
                ])
                .args(["-s", if enabled { "true" } else { "false" }])
                .status()
                .unwrap()
                .success()
        );
        Self(restorer)
    }
}

impl Drop for Animations {
    fn drop(&mut self) {
        drop(self.0.stdin.take());
        if !self.0.wait().is_ok_and(|status| status.success()) {
            eprintln!("failed to restore the animation switch");
        }
    }
}

fn xfce_work() -> Rect {
    Rect::new(2048, 0, 2048, 1152).unwrap()
}

fn hud_motion_case(reduced: bool) {
    let _turn = common::x11_session::display_turn();
    let _animations = Animations::set(!reduced);
    let mut desktop = Xfce::new();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = swap_offer::scaled_offer_minima(xfce_work(), &cycle);
    let config = CONFIG.replace("notification-style: system", "notification-style: hud");
    swap_offer::setup(&mut desktop, &config, &sizes, xfce_work());
    let pid = desktop.app.as_ref().unwrap().id();
    acceptance::hud_motion(&mut desktop, pid, reduced, || hud_pixels(pid));
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn hud_pictures_move_with_motion_enabled() {
    hud_motion_case(false);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn hud_pictures_stand_still_under_reduce_motion() {
    hud_motion_case(true);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn an_offer_outside_the_cycle_says_so_and_applies() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let cycle = [tessera_core::layout::LayoutId::Tall];
    let sizes = swap_offer::scaled_offer_minima(xfce_work(), &cycle);
    let config = CONFIG.replace("layouts: [tall, wide]", "layouts: [tall]");
    let setup = swap_offer::setup(&mut desktop, &config, &sizes, xfce_work());
    let expected = swap_offer::prove_offer(xfce_work(), &setup.frame_minima, &cycle);
    assert!(expected.outside_cycle);
    let before = swap_offer::exercise(
        &mut desktop,
        "outside-greybird-dark",
        swap_offer::Decision::Apply,
        2048,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    swap_offer::undo(&mut desktop, &before);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn a_stale_offer_is_refused_before_it_expires() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let mut desktop = Xfce::new();
    let cycle = [
        tessera_core::layout::LayoutId::Tall,
        tessera_core::layout::LayoutId::Wide,
    ];
    let sizes = swap_offer::scaled_offer_minima(xfce_work(), &cycle);
    swap_offer::setup(&mut desktop, CONFIG, &sizes, xfce_work());
    acceptance::stale(&mut desktop, Duration::from_secs(8), |desktop| {
        drop(desktop.windows.remove(1));
    });
}

const LIFETIME: Duration = Duration::from_secs(8);
const CYCLE: [tessera_core::layout::LayoutId; 2] = [
    tessera_core::layout::LayoutId::Tall,
    tessera_core::layout::LayoutId::Wide,
];

/// Starts the application on the `style` channel with an offer from `cycle` ready to be asked for.
fn ready(
    style: &str,
    cycle: &[tessera_core::layout::LayoutId],
) -> (Xfce, swap_offer::ExpectedOffer) {
    let mut desktop = Xfce::new();
    let sizes = swap_offer::scaled_offer_minima(xfce_work(), cycle);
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
    let setup = swap_offer::setup(&mut desktop, &config, &sizes, xfce_work());
    let expected = swap_offer::prove_offer(xfce_work(), &setup.frame_minima, cycle);
    (desktop, expected)
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn dismiss_on_the_hud_keeps_the_arrangement() {
    let _turn = common::x11_session::display_turn();
    let (mut desktop, expected) = ready("hud", &CYCLE);
    acceptance::hud_dismiss(&mut desktop, LIFETIME, &expected);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn a_hud_without_a_fitting_layout_only_explains() {
    let _turn = common::x11_session::display_turn();
    let mut desktop = Xfce::new();
    let minima = swap_offer::scaled_no_fit_minima(xfce_work(), &CYCLE);
    let config = CONFIG.replace("notification-style: system", "notification-style: hud");
    let setup = swap_offer::setup(&mut desktop, &config, &minima, xfce_work());
    swap_offer::prove_no_fit(xfce_work(), &setup.frame_minima, &CYCLE, 3);
    acceptance::hud_no_fit(&mut desktop);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn a_hud_offer_outside_the_cycle_says_so_and_applies() {
    let _turn = common::x11_session::display_turn();
    let (mut desktop, expected) = ready("hud", &CYCLE[..1]);
    acceptance::hud_outside(&mut desktop, &expected);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn a_stale_offer_on_the_hud_is_refused() {
    let _turn = common::x11_session::display_turn();
    let (mut desktop, _) = ready("hud", &CYCLE);
    acceptance::hud_stale(&mut desktop, LIFETIME, |desktop| {
        drop(desktop.windows.remove(1));
    });
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn the_system_notice_shows_no_hud() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let (mut desktop, _) = ready("system", &CYCLE);
    acceptance::system_channel_alone(&mut desktop);
}

#[test]
#[ignore = "requires disposable real Xfce desktop"]
fn an_offer_is_accepted_from_layouts_after_a_press_on_its_text() {
    let _turn = common::x11_session::display_turn();
    let _theme = NotifyTheme::save();
    NotifyTheme::set("Greybird");
    let (mut desktop, expected) = ready("system", &CYCLE);
    acceptance::press_the_text(&mut desktop);
    acceptance::accept_from_layouts(&mut desktop, &expected);
}
