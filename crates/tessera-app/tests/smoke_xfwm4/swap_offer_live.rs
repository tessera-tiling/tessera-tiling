// SPDX-License-Identifier: GPL-3.0-or-later
//! Real Xfce application and notification actions.
use crate::{common, swap_offer, ui_plugin};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};
use tessera_core::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;

struct Xfce {
    display: String,
    conn: RustConnection,
    root: u32,
    windows: Vec<common::x11_session::TitledWindow>,
    dir: tempfile::TempDir,
    config: String,
    app: Option<Child>,
}
impl Xfce {
    fn new() -> Self {
        let display = std::env::var("DISPLAY").unwrap();
        let (conn, screen) = x11rb::connect(Some(&display)).unwrap();
        let root = conn.setup().roots[screen].root;
        Self {
            display,
            conn,
            root,
            windows: Vec::new(),
            dir: tempfile::tempdir().unwrap(),
            config: String::new(),
            app: None,
        }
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
        let cfg = self.dir.path().join("config/tessera");
        std::fs::create_dir_all(&cfg).unwrap();
        std::fs::write(cfg.join("tessera.yml"), &self.config).unwrap();
        let log = std::fs::File::create("/tmp/tessera-xfce-swap-app.log").unwrap();
        self.app = Some(
            Command::new(env!("CARGO_BIN_EXE_tessera"))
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
            if frames.len() == 4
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
        assert!(
            Command::new("xdotool")
                .args(["key", "alt+shift+Return"])
                .status()
                .unwrap()
                .success()
        );
    }
    fn press_button(&mut self, label: &str) {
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
   for n in walk(a):
    if n.get_name()==sys.argv[1] and n.get_state_set().contains(Atspi.StateType.SHOWING):
     act=n.get_action_iface(); assert act and act.do_action(0); sys.exit(0)
 time.sleep(.1)
sys.exit('visible notification button not found: '+sys.argv[1])"#;
        assert!(
            Command::new("/usr/bin/python3")
                .args(["-c", script, label])
                .status()
                .unwrap()
                .success()
        );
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
   nodes=[n for n in walk(a) if n.get_state_set().contains(Atspi.StateType.SHOWING)]
   if any(n.get_name()=='Use this layout and swap' for n in nodes):
    print('\\n'.join(n.get_name() for n in nodes if n.get_name())); sys.exit(0)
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
fn shortcut_control_and_swap_offer() {
    let _turn = common::x11_session::display_turn();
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
        "offer-light",
        swap_offer::Decision::Apply,
        2048,
        &expected,
        &tessera_i18n::Localizer::with_locale("en"),
    );
    swap_offer::undo(&mut desktop, &before);
}
