// SPDX-License-Identifier: GPL-3.0-or-later
//! The real `tessera` binary's own surfaces on a real (headless) GNOME Shell through the shipped
//! extension: the `gnome-wayland` live session runs `<this test binary>`. Outside that profile the
//! tests report UNRUN.
//!
//! What is checked is what the Shell OBSERVES (windows the extension lists, with their frames)
//! and what the binary REPORTS about the session it really reached; never a fake backend.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gtk4::gdk::prelude::{TextureExt, TextureExtManual};
use tessera_backend_gnome::{GnomeIpcClient, GnomeSessionDriver};
use tessera_core::geometry::Rect;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};
use tessera_ui_gtk_toolkit::hud_shadow_margin;

#[allow(unused_imports)]
use crate::common;
use crate::gnome_live;
use crate::live_harness;
use common::test_env;

use gnome_live::{Client, connect, connect_observer, socket, wait_for, window_titled};
use live_harness::{Controller, tessera};
use tessera_backend_gnome::doubles::gnome_pointer::Pointer;

/// Left edge of the second virtual monitor of the live Shell.
const SECOND_MONITOR_X: i32 = 1920;

/// A scratch directory with a configuration that lets an MCP agent drive the layout and shows
/// the announcements as the HUD.
fn scratch(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("tessera-gnome-{name}-{}", std::process::id()));
    let config = dir.join("config");
    std::fs::create_dir_all(config.join("tessera")).unwrap();
    std::fs::write(
        config.join("tessera").join("tessera.yml"),
        "notification-style: hud\nhud-duration-ms: 5000\n",
    )
    .unwrap();
    (dir, config)
}

/// Where the compositor captures are kept: `TESSERA_SURFACE_CAPTURES` when set, else the scratch
/// directory.
fn captures_dir(fallback: &Path) -> PathBuf {
    let dir = std::env::var_os("TESSERA_SURFACE_CAPTURES")
        .map_or_else(|| fallback.to_path_buf(), PathBuf::from);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The headless Shell starts with the Activities overview open, which scales every window down:
/// leave it (Escape through Mutter's RemoteDesktop) so a capture shows windows where the
/// extension reports their frames.
pub(super) fn leave_overview() {
    let status = Command::new("python3")
        .args([
            "-c",
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../.github/workflows/containers/gnome-session/leave_overview.py"
            )),
        ])
        .status()
        .expect("leave_overview.py starts");
    assert!(status.success(), "the overview could not be left: {status}");
}

/// The compositor's own frame of the first monitor (`.github/workflows/containers/gnome-session/screencast.py`,
/// Mutter ScreenCast through PipeWire), started now; wait on it with [`finish_capture`].
pub(super) fn start_capture(out: &Path) -> Controller {
    Controller(
        Command::new("python3")
            .args([
                "-c",
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../../.github/workflows/containers/gnome-session/screencast.py"
                )),
            ])
            .arg(out)
            .spawn()
            .expect("the compositor capture starts"),
    )
}

/// Waits for a capture started by [`start_capture`], calling `meanwhile` between polls.
pub(super) fn finish_capture(mut capture: Controller, out: &Path, mut meanwhile: impl FnMut()) {
    let deadline = Instant::now() + Duration::from_secs(90);
    loop {
        if let Some(status) = capture.0.try_wait().unwrap() {
            assert!(status.success(), "the compositor capture failed: {status}");
            break;
        }
        assert!(
            Instant::now() < deadline,
            "the compositor capture never finished"
        );
        meanwhile();
        std::thread::sleep(Duration::from_millis(30));
    }
    assert!(
        std::fs::metadata(out).unwrap().len() > 0,
        "{} is empty",
        out.display()
    );
}

/// A decoded capture: premultiplied native-endian ARGB32.
pub(super) struct Frame {
    pub(super) width: usize,
    pub(super) height: usize,
    pixels: Vec<u8>,
}

impl Frame {
    pub(super) fn load(path: &Path) -> Self {
        let texture = gtk4::gdk::Texture::from_filename(path)
            .unwrap_or_else(|error| panic!("{} is not a decodable image: {error}", path.display()));
        let (width, height) = (texture.width() as usize, texture.height() as usize);
        let mut pixels = vec![0_u8; width * height * 4];
        texture.download(&mut pixels, width * 4);
        Self {
            width,
            height,
            pixels,
        }
    }

    pub(super) fn pixel(&self, x: usize, y: usize) -> [u8; 4] {
        let at = (y * self.width + x) * 4;
        [
            self.pixels[at],
            self.pixels[at + 1],
            self.pixels[at + 2],
            self.pixels[at + 3],
        ]
    }

    /// The part of `frame` that lies on this capture (the first monitor, at the origin), as
    /// `(x0, y0, x1, y1)`.
    fn clip(&self, frame: Rect) -> (usize, usize, usize, usize) {
        let x0 = frame.x().max(0) as usize;
        let y0 = frame.y().max(0) as usize;
        let x1 = ((frame.x() + frame.width() as i32).max(0) as usize).min(self.width);
        let y1 = ((frame.y() + frame.height() as i32).max(0) as usize).min(self.height);
        (x0.min(x1), y0.min(y1), x1, y1)
    }

    /// How many distinct colours the surface region holds: a blank or flat rectangle has one or
    /// two, a rendered window many.
    fn distinct_colours(&self, frame: Rect) -> usize {
        let (x0, y0, x1, y1) = self.clip(frame);
        let mut seen = std::collections::HashSet::new();
        for y in y0..y1 {
            for x in x0..x1 {
                seen.insert(self.pixel(x, y));
            }
        }
        seen.len()
    }

    /// The WCAG contrast of the brightest pixel of `area` (the text) against its most common
    /// colour (the card fill). A HUD still fading in draws its text at a fraction of its opacity,
    /// which this ratio shows as a drop below the text role's contrast.
    fn text_contrast(&self, area: Rect) -> f64 {
        let (x0, y0, x1, y1) = self.clip(area);
        let rgb = |[b, g, r, _]: [u8; 4]| [f64::from(r), f64::from(g), f64::from(b)];
        let mut counts = std::collections::HashMap::new();
        let mut brightest = ([0.0; 3], 0.0_f64);
        for y in y0..y1 {
            for x in x0..x1 {
                let pixel = self.pixel(x, y);
                *counts.entry(pixel).or_insert(0_usize) += 1;
                let light = tessera_ui::wcag::relative_luminance(rgb(pixel));
                if light > brightest.1 {
                    brightest = (rgb(pixel), light);
                }
            }
        }
        let fill = counts.into_iter().max_by_key(|&(_, n)| n).map(|(p, _)| p);
        contrast_ratio(brightest.0, rgb(fill.expect("the area holds pixels")))
    }

    /// The share of the surface region that differs from `before`.
    fn changed_share(&self, before: &Self, frame: Rect) -> f64 {
        assert_eq!((self.width, self.height), (before.width, before.height));
        let (x0, y0, x1, y1) = self.clip(frame);
        let total = ((x1 - x0) * (y1 - y0)).max(1);
        let changed = (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| self.pixel(x, y) != before.pixel(x, y))
            .count();
        changed as f64 / total as f64
    }
}

/// The compositor really drew `frame`: the capture shows many colours there and the region
/// changed against the capture taken before the surface was up.
fn assert_drawn(what: &str, shot: &Path, before: &Path, frame: Rect) {
    let (shot, before) = (Frame::load(shot), Frame::load(before));
    let (x0, y0, x1, y1) = shot.clip(frame);
    assert!(
        x1 > x0 && y1 > y0,
        "{what}: {frame:?} lies off the captured monitor"
    );
    let colours = shot.distinct_colours(frame);
    let changed = shot.changed_share(&before, frame);
    assert!(
        colours >= 16,
        "{what}: only {colours} colours at {frame:?}, the frame is blank there"
    );
    assert!(
        changed > 0.05,
        "{what}: only {:.1}% of {frame:?} changed against the frame before it",
        changed * 100.0
    );
    eprintln!(
        "{what}: {colours} colours, {:.0}% of {frame:?} changed",
        changed * 100.0
    );
}

/// The widest per-channel difference (of 255) still read as "the same pixel" when comparing the
/// scene around a surface. Mutter restyles a window that gains or loses focus (libadwaita's
/// backdrop state moves card and sidebar colours by up to 3/255, measured on the captures of the
/// layout HUD, which takes the focus of the preferences window it covers), so an exact match
/// would reject a scene that did not move. A moved or redrawn element differs by far more.
const SAME_PIXEL_TOLERANCE: u8 = 6;

/// Whether `pixel` differs from the `background` of its band: a glyph or an edge, not the fill.
fn is_ink(pixel: [u8; 4], background: [u8; 4]) -> bool {
    pixel
        .iter()
        .zip(background)
        .any(|(a, b)| a.abs_diff(b) > INK_DISTANCE)
}

/// How far (of 255) a pixel must be from the fill of its band to count as ink.
const INK_DISTANCE: u8 = 24;

/// The share of the band of `BAND` px around `frame` (the frame itself excluded) whose pixels
/// are within [`SAME_PIXEL_TOLERANCE`] of the same pixel in `reference`.
fn band_share_unchanged(shot: &Frame, reference: &Frame, frame: Rect) -> f64 {
    const BAND: i32 = 24;
    assert_eq!(
        (shot.width, shot.height),
        (reference.width, reference.height)
    );
    let (x0, y0, x1, y1) = shot.clip(frame);
    let wide = Rect::new(
        frame.x() - BAND,
        frame.y() - BAND,
        frame.width() + 2 * BAND as u32,
        frame.height() + 2 * BAND as u32,
    )
    .expect("the band around the surface is a valid rectangle");
    let (wx0, wy0, wx1, wy1) = shot.clip(wide);
    let shot_background = shot.pixel(wx0, wy0);
    let reference_background = reference.pixel(wx0, wy0);
    let (mut band, mut band_same) = (0_usize, 0_usize);
    for y in wy0..wy1 {
        for x in wx0..wx1 {
            if (x0..x1).contains(&x) && (y0..y1).contains(&y) {
                continue;
            }
            band += 1;
            let (a, b) = (shot.pixel(x, y), reference.pixel(x, y));
            let same_colour = a
                .iter()
                .zip(b)
                .all(|(a, b)| a.abs_diff(b) <= SAME_PIXEL_TOLERANCE);
            // A label of the window behind the surface is drawn dimmer once that window loses
            // the focus: its ink is still ink in both captures, at the same pixel.
            let same_ink = is_ink(a, shot_background) && is_ink(b, reference_background);
            band_same += usize::from(same_colour || same_ink);
        }
    }
    band_same as f64 / band.max(1) as f64
}

/// What is checked between `shot` (with the surface) and `reference` (after it hid): the band
/// around `frame` is the same scene (within [`SAME_PIXEL_TOLERANCE`], so a focus restyle of the
/// window behind does not count as movement), and inside `frame` the shot shows many colours and
/// differs from the reference. Nothing is assumed about the rest of the screen: the focus of
/// other windows may differ between the two captures. The colours and the changed share are
/// measured on `opaque`, the part of `frame` that is surface and not rounded corner or shadow.
fn assert_only_the_surface_differs(
    what: &str,
    shot: &Path,
    reference: &Path,
    frame: Rect,
    opaque: Rect,
) {
    let (shot, reference) = (Frame::load(shot), Frame::load(reference));
    let (x0, y0, x1, y1) = shot.clip(frame);
    assert!(
        x1 > x0 && y1 > y0,
        "{what}: {frame:?} lies off the captured monitor"
    );
    let same = band_share_unchanged(&shot, &reference, frame);
    assert!(
        same >= 0.99,
        "{what}: the scene around {frame:?} changed between the captures ({:.1}% within {SAME_PIXEL_TOLERANCE}/255), so the difference proves nothing",
        same * 100.0
    );
    let text = shot.text_contrast(opaque);
    assert!(
        text >= AA_NORMAL_TEXT_RATIO,
        "{what}: the text of {opaque:?} has {text:.2}:1 against the card, below the {AA_NORMAL_TEXT_RATIO}:1 of its role: the fade-in never completed or the card colours are wrong"
    );
    eprintln!("{what}: text contrast {text:.2}:1");
    let colours = shot.distinct_colours(opaque);
    let changed = shot.changed_share(&reference, opaque);
    assert!(
        colours >= 16,
        "{what}: only {colours} colours at {opaque:?}"
    );
    assert!(
        changed > 0.5,
        "{what}: only {:.1}% of {opaque:?} differs from the same scene without it",
        changed * 100.0
    );
    eprintln!(
        "{what}: {colours} colours, {:.0}% of {opaque:?} (inside {frame:?}) differs from the same scene without it; surrounding band {:.2}% within {SAME_PIXEL_TOLERANCE}/255",
        changed * 100.0,
        same * 100.0
    );
}

/// The part of the HUD window that is the opaque card: the window frame the Shell lists holds
/// the card inside a transparent margin its shadow fades out in (`hud_shadow_margin`), and the
/// card has rounded corners. Both come from the declared `HUD_CARD`, so a change of the card
/// moves this area with it. Half of the window is shadow and corner at the shipped card, which
/// is why the share of the whole frame cannot be held to the 50% the card itself must reach.
fn hud_opaque_area(frame: Rect) -> Rect {
    let inset = hud_shadow_margin(HUD_CARD) + HUD_CARD.radius;
    let shrink = 2 * inset;
    assert!(
        frame.width() > shrink && frame.height() > shrink,
        "the HUD frame {frame:?} is smaller than its shadow and corners ({inset}px each side)"
    );
    Rect::new(
        frame.x() + inset as i32,
        frame.y() + inset as i32,
        frame.width() - shrink,
        frame.height() - shrink,
    )
    .expect("the opaque area of the HUD is a valid rectangle")
}

/// Twice the centre of `frame`, so odd sizes compare without rounding.
fn doubled_centre(frame: Rect) -> (i64, i64) {
    (
        2 * i64::from(frame.x()) + i64::from(frame.width()),
        2 * i64::from(frame.y()) + i64::from(frame.height()),
    )
}

/// The HUD is placed centred when it maps; a HUD that resizes while mapped keeps its top-left
/// corner and loses the centre. Windows of different sizes may differ by a pixel of rounding.
fn assert_stays_centred(listed: &[Rect]) {
    let first = doubled_centre(listed[0]);
    for frame in listed {
        let centre = doubled_centre(*frame);
        assert!(
            (centre.0 - first.0).abs() <= 4 && (centre.1 - first.1).abs() <= 4,
            "the HUD left the centre it appeared at: {:?} is centred at {centre:?} (doubled), not {first:?}; all listed: {listed:?}",
            frame
        );
    }
}

/// Where the Shell shows the HUD, once it has a size. Tessera does not manage the HUD, so only the
/// inspection lists it.
fn hud_frame(observer: &mut GnomeIpcClient) -> Option<Rect> {
    let windows = observer.fetch_inspection().ok()?.windows;
    let hud = windows
        .into_iter()
        .find(|window| window.title.as_deref() == Some("Tessera HUD"))?
        .frame;
    Rect::new(hud.x, hud.y, hud.width, hud.height)
}

/// Whether the controller owns its application id on the private session bus: the point from
/// which `--preferences` forwards to it instead of becoming the primary instance.
fn controller_owns_the_bus() -> bool {
    Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--dest",
            "org.freedesktop.DBus",
            "--object-path",
            "/org/freedesktop/DBus",
            "--method",
            "org.freedesktop.DBus.NameHasOwner",
            tessera_app::APPLICATION_ID,
        ])
        .output()
        .is_ok_and(|out| String::from_utf8_lossy(&out.stdout).contains("true"))
}

/// The value of `key:` in the `--debug-info` text.
fn field<'a>(report: &'a str, key: &str) -> &'a str {
    report
        .lines()
        .find_map(|line| line.strip_prefix(key)?.strip_prefix(": "))
        .unwrap_or_else(|| panic!("no `{key}` line in:\n{report}"))
}

/// `tessera --debug-info`, run as a plain command with no controller around it: the report must
/// describe the session the extension serves, not an unconnected backend.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn debug_info_reports_the_session_the_extension_serves() {
    if !test_env::require_profile("gnome_surfaces_live", &["gnome-wayland"]) {
        return;
    }
    let (_dir, config) = scratch("debug-info");
    // The extension is reachable and serving: the report is a read of that session. The probe
    // connection ends before `--debug-info` dials: the extension admits ONE controller.
    drop(connect(&socket()));

    let output = tessera(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
        env!("CARGO_TARGET_TMPDIR"),
        &config,
    )
    .arg("--debug-info")
    .output()
    .unwrap();
    let report = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{report}\n{stderr}");

    assert!(
        !report.contains("backend-status"),
        "GNOME is verified: no experimental notice:\n{report}"
    );
    let capabilities = field(&report, "capabilities");
    let stderr = &stderr;
    for operation in [
        "window_enumerate",
        "window_move",
        "window_resize",
        "output_enumerate",
        "workspace_activate",
        "window_workspace_move",
    ] {
        assert!(
            capabilities.contains(&format!("{operation}="))
                && !capabilities.contains(&format!("{operation}=unavailable")),
            "{operation} is served by the connected extension, yet the report says otherwise:\n{capabilities}\nstderr:\n{stderr}"
        );
    }
}

/// The preferences window and the layout HUD, opened over the GNOME adapter: both must be real
/// windows of the Shell, inside the outputs, with the controller still alive afterwards.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_and_the_layout_hud_open_over_the_gnome_adapter() {
    if !test_env::require_profile("gnome_surfaces_live", &["gnome-wayland"]) {
        return;
    }
    let _shell = gnome_live::ShellState::observe();
    let (dir, config) = scratch("surfaces");
    // The captures show the first monitor.
    Pointer::on_the_first_monitor(&dir);
    let _windows = [
        Client::spawn(&[], &dir, "tessera-surface-a"),
        Client::spawn(&[], &dir, "tessera-surface-b"),
    ];
    let (mut observer, _epoch) = connect_observer(&socket());
    window_titled(&mut observer, "tessera-surface-a");

    let log = std::fs::File::create(dir.join("tessera.log")).unwrap();
    let controller = Controller(
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["--autostart", "--tiling-enabled", "--log"])
        .stdout(Stdio::from(log.try_clone().unwrap()))
        .stderr(Stdio::from(log))
        .spawn()
        .expect("the controller starts"),
    );

    let captures = captures_dir(&dir);
    let before_preferences = captures.join("1-before-preferences.png");
    let mut controller = controller;
    wait_for("the controller to own its application id", || {
        assert!(
            controller.0.try_wait().unwrap().is_none(),
            "the controller exited early:\n{}",
            std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default()
        );
        controller_owns_the_bus().then_some(())
    });
    leave_overview();
    // Let the controller finish tiling the two test windows before the reference frame.
    std::thread::sleep(Duration::from_secs(3));
    finish_capture(
        start_capture(&before_preferences),
        &before_preferences,
        || {},
    );
    let (output_observer, _) = connect_observer(&socket());
    let output_driver = GnomeSessionDriver::new(Arc::new(Mutex::new(output_observer)));
    let outputs = tessera_backend::SessionDriver::output_enumeration(&output_driver)
        .expect("the extension enumerates outputs")
        .outputs()
        .expect("output enumeration succeeds")
        .into_iter()
        .filter_map(|output| output.frame)
        .collect::<Vec<_>>();
    let frame_is_on_an_output = |frame: Rect| {
        outputs
            .iter()
            .any(|output| output.intersection(frame) == Some(frame))
    };
    // The controller holds the application id, so `--preferences` forwards to it and exits
    // normally: the window belongs to the controller, which must stay up.
    let mut preferences = tessera(
        tessera_app_test_support::harness::cli::cli_test_binary()
            .to_str()
            .expect("UTF-8 executable path"),
        env!("CARGO_TARGET_TMPDIR"),
        &config,
    )
    .arg("--preferences")
    .stdout(Stdio::null())
    .stderr(Stdio::null())
    .spawn()
    .expect("the preferences command starts");
    let preferences_title = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE)
        .text("ui-preferences-title");
    let window = window_titled(&mut observer, &preferences_title);
    assert!(
        window.frame.width() > 300
            && window.frame.height() > 300
            && frame_is_on_an_output(window.frame),
        "the preferences window is a usable window inside the outputs: {:?}",
        window.frame
    );
    let status = wait_for("the forwarded --preferences command to exit", || {
        preferences.try_wait().unwrap()
    });
    assert!(
        status.success(),
        "--preferences forwarded to the controller and exited: {status}"
    );
    assert!(
        controller.0.try_wait().unwrap().is_none(),
        "the controller keeps the preferences window alive"
    );
    // The frame the Shell lists now is where the window is while the compositor captures it.
    let window = window_titled(&mut observer, &preferences_title);
    let with_preferences = captures.join("2-preferences.png");
    finish_capture(start_capture(&with_preferences), &with_preferences, || {});
    assert_drawn(
        "preferences",
        &with_preferences,
        &before_preferences,
        window.frame,
    );

    // The HUD lives 5 s here (`hud-duration-ms`): announce a layout change repeatedly and poll the Shell tightly.
    // A refused cycle (the session still busy) is retried by the loop that waits for the HUD.
    let cycle_layout = || {
        tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        )
        .args(["do", "cycle-layout"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .expect("tessera do cycle-layout runs")
    };
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut next_cycle = Instant::now();
    let hud = loop {
        if Instant::now() >= next_cycle {
            cycle_layout();
            next_cycle = Instant::now() + Duration::from_millis(1500);
        }
        if let Some(frame) = hud_frame(&mut observer) {
            break frame;
        }
        if Instant::now() > deadline {
            let log = std::fs::read_to_string(dir.join("tessera.log")).unwrap_or_default();
            panic!("the layout HUD never appeared as a Shell window\n--- tessera log ---\n{log}");
        }
        std::thread::sleep(Duration::from_millis(30));
    };
    let hud_seen = Instant::now();
    assert!(
        hud.width() > 50 && hud.height() > 20 && frame_is_on_an_output(hud),
        "the HUD is a small window inside the outputs: {hud:?}"
    );
    let hud_is_listed = |observer: &mut GnomeIpcClient| hud_frame(observer).is_some();
    // Capture while the HUD is on screen, with no announcement in between, then take a reference
    // after the Shell stops listing it. The frame compared is the one the Shell lists throughout
    // the capture. An announcement over a HUD that is still up must not resize it in place: the
    // Shell keeps the top-left corner of a window that resizes, so the card would sit off-centre
    // until the next map. Every frame it lists has the centre of the first one. A capture during
    // which the Shell stopped listing the HUD or moved or resized it is thrown away and redone
    // after a new announcement. Whether the scene around the HUD held still is not assumed:
    // `assert_only_the_surface_differs` measures it.
    let with_hud = captures.join("3-layout-hud.png");
    let mut attempt = 0;
    // Every frame the Shell lists for the HUD, the first one included.
    let mut listed = vec![hud];
    let mut appeared = hud_seen;
    // The fade-in the card appears with, from the declared card plus a margin for the frame that
    // draws its last step: the capture shows the settled card, not a frame of the fade.
    let fade = Duration::from_millis(u64::from(HUD_CARD.fade_in_ms) + 100);
    let frame = loop {
        if let Some(rest) = fade.checked_sub(appeared.elapsed()) {
            std::thread::sleep(rest);
        }
        let mut seen = vec![hud_frame(&mut observer)];
        finish_capture(start_capture(&with_hud), &with_hud, || {
            seen.push(hud_frame(&mut observer));
        });
        listed.extend(seen.iter().flatten().copied());
        assert_stays_centred(&listed);
        if let Some(settled) = seen[0]
            && seen.iter().all(|frame| *frame == Some(settled))
        {
            eprintln!(
                "layout HUD: listed as {hud:?} when it appeared, {settled:?} during the capture"
            );
            eprintln!(
                "layout HUD: capture finished {:?} after it appeared",
                appeared.elapsed()
            );
            break settled;
        }
        eprintln!("layout HUD: frames listed during the capture: {seen:?}");
        attempt += 1;
        assert!(attempt < 3, "the HUD never stayed put for a whole capture");
        wait_for("the HUD to hide before another attempt", || {
            (!hud_is_listed(&mut observer)).then_some(())
        });
        assert!(cycle_layout().success(), "the layout cycles again");
        wait_for("the HUD to appear again", || {
            hud_is_listed(&mut observer).then_some(())
        });
        appeared = Instant::now();
    };
    assert!(
        frame_is_on_an_output(frame),
        "the HUD stays inside the outputs: {frame:?}"
    );
    wait_for("the HUD to hide again", || {
        (!hud_is_listed(&mut observer)).then_some(())
    });
    assert!(
        controller.0.try_wait().unwrap().is_none(),
        "the controller survives the HUD"
    );
    // The reference, HUD gone; the band around the HUD is compared, not assumed.
    std::thread::sleep(Duration::from_secs(1));
    let without_hud = captures.join("4-layout-hud-reference.png");
    finish_capture(start_capture(&without_hud), &without_hud, || {});
    assert_only_the_surface_differs(
        "layout HUD",
        &with_hud,
        &without_hud,
        frame,
        hud_opaque_area(frame),
    );
}

/// By default a window of another monitor is on every workspace of GNOME. The preferences window
/// that opens there is a window of the snapshot like any other.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn preferences_on_the_second_monitor_are_in_the_snapshot() {
    if !test_env::require_profile("gnome_surfaces_live", &["gnome-wayland"]) {
        return;
    }
    let _shell = gnome_live::ShellState::observe();
    let (dir, config) = scratch("second-monitor");
    let run = |arguments: &[&str]| {
        let mut command = tessera(
            tessera_app_test_support::harness::cli::cli_test_binary()
                .to_str()
                .expect("UTF-8 executable path"),
            env!("CARGO_TARGET_TMPDIR"),
            &config,
        );
        command
            .args(arguments)
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        Controller(command.spawn().expect("tessera starts"))
    };
    let _controller = run(&["--autostart", "--tiling-enabled"]);
    wait_for("the controller to own its application id", || {
        controller_owns_the_bus().then_some(())
    });
    Pointer::start(&dir).move_to(SECOND_MONITOR_X + 960, 540);
    let _preferences = run(&["--preferences"]);
    let title = tessera_i18n::Localizer::with_locale(tessera_i18n::FALLBACK_LOCALE)
        .text("ui-preferences-title");
    let (mut observer, _epoch) = connect_observer(&socket());
    let window = window_titled(&mut observer, &title);
    assert!(window.frame.x() >= SECOND_MONITOR_X, "{window:?}");
}
