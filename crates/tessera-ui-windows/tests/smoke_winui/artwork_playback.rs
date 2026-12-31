// SPDX-License-Identifier: GPL-3.0-or-later
//! Live WinUI picture playback. UNRUN outside an interactive Windows desktop.
#![cfg(windows)]

use crate::common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;
use tessera_core::layout::{LayoutId, LayoutOptions};
use tessera_ui::preview::artwork::{PictureCancellation, PictureQueue};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};
use windows::Win32::Foundation::{HWND, RECT};
use windows_reactor::{
    Border, Color, Component, ComponentCompletion, ComponentContext, StackPanel, View, ViewContext,
    WindowBackdrop, WindowVisuals,
};

static FIRST_PICTURE_START: std::sync::Mutex<Option<std::time::Instant>> =
    std::sync::Mutex::new(None);

#[derive(Clone, Copy, PartialEq)]
struct PictureCase {
    layout: LayoutId,
    dark: bool,
    size: (f64, f64),
    frame: (f64, f64),
    switch_before_mount: bool,
}

#[derive(Clone)]
struct Input {
    picture: PictureCase,
    sender: mpsc::Sender<ComponentCompletion<PictureCase>>,
}

impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.picture == other.picture
    }
}

struct PlaybackProbe(PictureCase, std::cell::Cell<bool>);

impl Component for PlaybackProbe {
    type Input = Input;
    type Message = PictureCase;

    fn create(input: &Input, context: &ComponentContext<Self>) -> Self {
        input
            .sender
            .send(context.completion())
            .expect("picture control sender");
        Self(
            input.picture,
            std::cell::Cell::new(input.picture.switch_before_mount),
        )
    }

    fn update(&mut self, picture: PictureCase, _: &ComponentContext<Self>) {
        self.0 = picture;
    }

    fn view(&self, _: &Input, context: &mut ViewContext<Self>) -> View {
        let drawn = DrawnValues::DEFAULT;
        let node = tessera_ui::preferences::pages::previews::sample_preview(
            &NodeId::root(Surface::Preferences),
            "picture",
            self.0.layout,
            &drawn,
            None,
            5,
            Some(LayoutOptions::default()),
        );
        let reduced = !windows::UI::ViewManagement::UISettings::new()
            .and_then(|settings| settings.AnimationsEnabled())
            .expect("animation setting");
        if self.1.replace(false) {
            use windows::Win32::UI::WindowsAndMessaging::{
                SPI_SETCLIENTAREAANIMATION, SPIF_SENDCHANGE, SystemParametersInfoW,
            };

            // SAFETY: this flag passes the BOOL false as a null pointer value.
            unsafe { SystemParametersInfoW(SPI_SETCLIENTAREAANIMATION, 0, None, SPIF_SENDCHANGE) }
                .expect("switch animation before picture mount");
        }
        context.window_title("Tessera playback test");
        context.window_visuals(
            WindowVisuals::new()
                .backdrop(WindowBackdrop::Clear)
                .client_size(self.0.frame.0, self.0.frame.1),
        );
        FIRST_PICTURE_START
            .lock()
            .unwrap()
            .get_or_insert_with(std::time::Instant::now);
        Border::new()
            .automation_name("playback picture")
            .width(self.0.frame.0)
            .height(self.0.frame.1)
            .background(Color::rgb(0, 0, 0))
            .content(tessera_ui_windows::platform::recorded_picture_with_motion(
                &node,
                drawn,
                self.0.dark,
                self.0.size,
                reduced,
            ))
            .into()
    }
}

fn bounds(window: HWND) -> Option<RECT> {
    // SAFETY: UI Automation keeps the live window and element valid for this query.
    common::uia::with_uia(window, |automation, root| unsafe {
        common::uia::named_element(automation, root, "playback picture")?.CurrentBoundingRectangle()
    })
}

fn pixels(rect: RECT) -> Vec<u8> {
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDC, ReleaseDC, SRCCOPY, SelectObject,
    };
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    assert!(width > 0 && height > 0);
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width,
            biHeight: -height,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    // SAFETY: both DCs and the bitmap remain alive until the pixels are copied.
    unsafe {
        let dc = GetDC(None);
        let copy = CreateCompatibleDC(Some(dc));
        let mut data = std::ptr::null_mut();
        let bitmap =
            CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut data, None, 0).expect("bitmap");
        let previous = SelectObject(copy, bitmap.into());
        let result = BitBlt(
            copy,
            0,
            0,
            width,
            height,
            Some(dc),
            rect.left,
            rect.top,
            SRCCOPY,
        );
        let pixels =
            std::slice::from_raw_parts(data.cast::<u8>(), (width * height * 4) as usize).to_vec();
        SelectObject(copy, previous);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, dc);
        result.expect("capture picture");
        pixels
    }
}

struct LivePicture {
    window: HWND,
    sender: ComponentCompletion<PictureCase>,
}

impl LivePicture {
    fn open(picture: PictureCase) -> Self {
        let (send, receive) = mpsc::channel();
        let input = Input {
            picture,
            sender: send,
        };
        tessera_ui_platform_windows::shell::open_window(
            "playback-test",
            Box::new(move || {
                Box::new(move |view| view.window::<PlaybackProbe>("playback-test", input.clone()))
            }),
        )
        .expect("open playback window");
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("playback window");
        let sender = receive
            .recv_timeout(Duration::from_secs(30))
            .expect("playback control");
        Self { window, sender }
    }

    fn set(&self, picture: PictureCase) {
        assert!(
            self.sender.clone().complete(picture),
            "replace picture input"
        );
    }

    fn capture(&self) -> Vec<u8> {
        pixels(bounds(self.window).expect("picture bounds"))
    }

    fn painted(&self) -> Vec<u8> {
        common::uia::wait_until(Duration::from_secs(30), || {
            let image = self.capture();
            (image
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|pixel| pixel[..3].iter().any(|value| *value > 32))
                .count()
                > 50)
                .then_some(image)
        })
        .expect("picture did not paint")
    }
}

impl Drop for LivePicture {
    fn drop(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        // SAFETY: the window belongs to this test process.
        let _ = unsafe {
            PostMessageW(
                Some(self.window),
                WM_CLOSE,
                Default::default(),
                Default::default(),
            )
        };
    }
}

fn normal() -> PictureCase {
    PictureCase {
        layout: LayoutId::Tall,
        dark: false,
        size: (160.0, 100.0),
        frame: (160.0, 100.0),
        switch_before_mount: false,
    }
}

/// The large sample picture of the Layouts page: one frame fits the budget, the whole loop does
/// not. It must still move after its first loop. Run at each display scale.
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn large_picture_keeps_moving_past_its_loop() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(true);
    let picture = LivePicture::open(PictureCase {
        size: (640.0, 400.0),
        frame: (640.0, 400.0),
        ..normal()
    });
    picture.painted();
    // The sample loop is 6150 ms.
    common::uia::pump_for(Duration::from_secs(7));
    let later = picture.painted();
    common::uia::wait_until(Duration::from_secs(10), || {
        (picture.capture() != later).then_some(())
    })
    .expect("large picture stands still");
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn cold_animated_picture_first_paint_timing() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(true);
    let mut samples = Vec::new();
    for _ in 0..20 {
        *FIRST_PICTURE_START.lock().unwrap() = None;
        let picture = LivePicture::open(normal());
        picture.painted();
        let start = FIRST_PICTURE_START
            .lock()
            .unwrap()
            .expect("picture creation time");
        samples.push(start.elapsed().as_millis());
        drop(picture);
        common::uia::wait_until(Duration::from_secs(30), || {
            common::uia::process_window().is_none().then_some(())
        })
        .expect("picture window closed");
    }
    samples.sort_unstable();
    println!(
        "FIRST_PAINT_MS median={} worst={} poll_ms={} samples={samples:?}",
        (samples[9] + samples[10]) as f64 / 2.0,
        samples[19],
        common::uia::POLL.as_millis()
    );
}

pub(super) struct MotionSetting(bool);
impl MotionSetting {
    pub(super) fn set(enabled: bool) -> Self {
        use windows::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION, SPIF_SENDCHANGE,
            SPIF_UPDATEINIFILE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        };
        let mut old = windows::core::BOOL(0);
        // SAFETY: the GET writes one BOOL to this valid out-pointer.
        unsafe {
            SystemParametersInfoW(
                SPI_GETCLIENTAREAANIMATION,
                0,
                Some((&raw mut old).cast()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .expect("read animation setting");
        let guard = Self(old.as_bool());
        // SAFETY: this parameter is a BOOL value encoded as a pointer, not dereferenced.
        unsafe {
            SystemParametersInfoW(
                SPI_SETCLIENTAREAANIMATION,
                0,
                Some(std::ptr::without_provenance_mut(usize::from(enabled))),
                SPIF_SENDCHANGE | SPIF_UPDATEINIFILE,
            )
        }
        .expect("change animation setting");
        guard
    }
}
impl Drop for MotionSetting {
    fn drop(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::{
            SPI_GETCLIENTAREAANIMATION, SPI_SETCLIENTAREAANIMATION, SPIF_SENDCHANGE,
            SPIF_UPDATEINIFILE, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
        };
        let mut actual = windows::core::BOOL(0);
        // SAFETY: SET takes a BOOL value; GET writes one BOOL through the valid out-pointer.
        let restored = unsafe {
            SystemParametersInfoW(
                SPI_SETCLIENTAREAANIMATION,
                0,
                Some(std::ptr::without_provenance_mut(usize::from(self.0))),
                SPIF_SENDCHANGE | SPIF_UPDATEINIFILE,
            )
            .is_ok()
                && SystemParametersInfoW(
                    SPI_GETCLIENTAREAANIMATION,
                    0,
                    Some((&raw mut actual).cast()),
                    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
                )
                .is_ok()
        };
        if !restored || actual.as_bool() != self.0 {
            eprintln!("failed to restore the Windows animation setting");
            assert!(
                std::thread::panicking(),
                "failed to restore the Windows animation setting"
            );
        }
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn oversized_same_subject_keeps_the_old_still() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(false);
    let picture = LivePicture::open(normal());
    let before = picture.painted();
    picture.set(PictureCase {
        size: (8000.0, 8000.0),
        ..normal()
    });
    common::uia::pump_for(Duration::from_secs(2));
    assert_eq!(
        picture.capture(),
        before,
        "oversized same subject lost its still"
    );
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn oversized_different_subject_clears_the_old_picture() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(false);
    let picture = LivePicture::open(normal());
    picture.painted();
    picture.set(PictureCase {
        layout: LayoutId::Grid,
        size: (8000.0, 8000.0),
        ..normal()
    });
    common::uia::wait_until(Duration::from_secs(30), || {
        picture
            .capture()
            .as_chunks::<4>()
            .0
            .iter()
            .all(|pixel| pixel[..3] == [0, 0, 0])
            .then_some(())
    })
    .expect("oversized different subject left the previous picture visible");
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn switching_reduced_motion_stops_the_live_picture() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(true);
    let picture = LivePicture::open(normal());
    let first = picture.painted();
    common::uia::wait_until(Duration::from_secs(10), || {
        (picture.capture() != first).then_some(())
    })
    .expect("picture never started moving");
    let _reduced = MotionSetting::set(false);
    let enabled = windows::UI::ViewManagement::UISettings::new()
        .and_then(|settings| settings.AnimationsEnabled())
        .expect("read animation setting after switch");

    assert!(!enabled, "the VM did not apply reduced motion");
    common::uia::pump_for(Duration::from_secs(2));
    let settled = picture.capture();
    common::uia::pump_for(Duration::from_secs(1));
    assert_eq!(
        picture.capture(),
        settled,
        "picture moved after reduced motion was enabled"
    );
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn motion_changed_between_read_and_registration_is_respected() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(true);
    let picture = LivePicture::open(PictureCase {
        switch_before_mount: true,
        ..normal()
    });
    common::uia::pump_for(Duration::from_millis(500));
    let settled = picture.painted();
    // The still stands for 2.2 s before a picture that moves goes on, so look at it for longer.
    let moved = common::uia::wait_until(Duration::from_secs(3), || {
        (picture.capture() != settled).then_some(())
    });
    assert!(
        moved.is_none(),
        "a motion change before registration was lost"
    );
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn replacement_discards_a_picture_waiting_in_the_worker() {
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(false);
    let picture = LivePicture::open(normal());
    picture.painted();
    let rect = bounds(picture.window).expect("picture bounds");
    let reference = |layout| {
        let node = tessera_ui::preferences::pages::previews::sample_preview(
            &NodeId::root(Surface::Preferences),
            "picture",
            layout,
            &DrawnValues::DEFAULT,
            None,
            5,
            Some(LayoutOptions::default()),
        );
        let resolved = tessera_ui::toolkit::factory::ResolvedNode::of(
            &node,
            None,
            0,
            tessera_ui::toolkit::factory::Position::Frame(tessera_ui::toolkit::layout::Rect {
                x: 0,
                y: 0,
                width: 160,
                height: 100,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            std::rc::Rc::new(DrawnValues::DEFAULT),
        );
        resolved
            .picture_artwork(tessera_ui::preview::artwork::PictureContext {
                dark: true,
                high_contrast: false,
                size: (160.0, 100.0),
                playback: tessera_ui::preview::artwork::Playback::Still,
            })
            .expect("replacement reference")
            .raster(
                (rect.right - rect.left) as u32,
                (rect.bottom - rect.top) as u32,
            )
            .expect("replacement reference pixels")
    };
    let obsolete = reference(LayoutId::Tall);
    let replacement = reference(LayoutId::Grid);
    let matches = |actual: &[u8], expected: &tessera_ui::thumbnail::Thumbnail| {
        let mut compared = 0usize;
        let mut different = 0usize;
        for (actual, expected) in actual
            .as_chunks::<4>()
            .0
            .iter()
            .zip(expected.rgba.as_chunks::<4>().0.iter())
        {
            if expected[3] < 240 {
                continue;
            }
            compared += 1;
            if (0..3).any(|channel| actual[channel].abs_diff(expected[2 - channel]) > 20) {
                different += 1;
            }
        }
        assert!(compared > 0, "reference has no opaque pixels");
        different * 10 < compared
    };
    let (started, start) = mpsc::channel();
    let (release, released) = mpsc::channel();
    assert!(
        PictureQueue::shared()
            .submit(
                PictureCancellation::default(),
                move || {
                    started.send(()).expect("worker gate");
                    released.recv().expect("release worker");
                },
                |_| {}
            )
            .is_ok()
    );
    start
        .recv_timeout(Duration::from_secs(30))
        .expect("worker gate did not start");
    picture.set(PictureCase {
        dark: true,
        ..normal()
    });
    common::uia::pump_for(Duration::from_millis(100));
    picture.set(PictureCase {
        layout: LayoutId::Grid,
        dark: true,
        ..normal()
    });
    common::uia::pump_for(Duration::from_millis(100));
    release.send(()).expect("release worker");
    common::uia::wait_until(Duration::from_secs(30), || {
        let actual = picture.capture();
        assert!(
            !matches(&actual, &obsolete),
            "obsolete theme frame became visible"
        );
        matches(&actual, &replacement).then_some(())
    })
    .expect("replacement did not match its neutral raster");
}

struct TickCounter(Arc<AtomicUsize>);
impl<S: tracing::Subscriber> tracing_subscriber::Layer<S> for TickCounter {
    fn on_event(&self, event: &tracing::Event<'_>, _: tracing_subscriber::layer::Context<'_, S>) {
        if event.metadata().target() == "tessera_ui::artwork_playback" {
            self.0.fetch_add(1, Ordering::SeqCst);
        }
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn settled_picture_stops_its_playback_timer() {
    use tracing_subscriber::prelude::*;
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(true);
    let ticks = Arc::new(AtomicUsize::new(0));
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(TickCounter(ticks.clone())),
    )
    .expect("install tick subscriber");
    let picture = LivePicture::open(normal());
    picture.painted();
    common::uia::wait_until(Duration::from_secs(10), || {
        (ticks.load(Ordering::SeqCst) > 0).then_some(())
    })
    .expect("playback did not reach the neutral tick");
    let _reduced = MotionSetting::set(false);
    common::uia::pump_for(Duration::from_secs(2));
    let settled = ticks.load(Ordering::SeqCst);
    common::uia::pump_for(Duration::from_secs(1));
    assert_eq!(
        ticks.load(Ordering::SeqCst),
        settled,
        "playback timer kept firing after the picture settled"
    );
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn closing_picture_cancels_queued_work_and_wakes() {
    use tracing_subscriber::prelude::*;
    let _live = common::uia::live_window();
    let _motion = MotionSetting::set(true);
    let ticks = Arc::new(AtomicUsize::new(0));
    tracing::subscriber::set_global_default(
        tracing_subscriber::registry().with(TickCounter(ticks.clone())),
    )
    .expect("install tick subscriber");
    let picture = LivePicture::open(normal());
    picture.painted();
    common::uia::wait_until(Duration::from_secs(10), || {
        (ticks.load(Ordering::SeqCst) > 0).then_some(())
    })
    .expect("playback did not reach the neutral tick");
    let (started, start) = mpsc::channel();
    let (release, released) = mpsc::channel();
    assert!(
        PictureQueue::shared()
            .submit(
                PictureCancellation::default(),
                move || {
                    started.send(()).expect("worker gate");
                    released.recv().expect("release worker");
                },
                |_| {}
            )
            .is_ok()
    );
    start
        .recv_timeout(Duration::from_secs(30))
        .expect("worker gate did not start");
    picture.set(PictureCase {
        dark: true,
        ..normal()
    });
    common::uia::pump_for(Duration::from_millis(100));
    drop(picture);
    common::uia::pump_for(Duration::from_millis(100));
    let closed = ticks.load(Ordering::SeqCst);
    release.send(()).expect("release worker");
    common::uia::pump_for(Duration::from_secs(1));
    assert_eq!(
        ticks.load(Ordering::SeqCst),
        closed,
        "closed picture continued ticking"
    );
}

struct PlaceProbe;

impl Component for PlaceProbe {
    type Input = ();
    type Message = ();

    fn create((): &(), _: &ComponentContext<Self>) -> Self {
        Self
    }

    fn update(&mut self, (): (), _: &ComponentContext<Self>) {}

    fn view(&self, (): &(), context: &mut ViewContext<Self>) -> View {
        let drawn = DrawnValues::DEFAULT;
        let node = tessera_ui::preferences::pages::previews::layout_preview(
            &NodeId::root(Surface::Preferences),
            "place",
            LayoutId::Tall,
            &drawn,
        );
        context.window_title("Tessera picture place test");
        context.window_visuals(WindowVisuals::new().client_size(320.0, 300.0));
        StackPanel::new()
            .children((
                tessera_ui_windows::platform::recorded_picture_with_motion(
                    &node,
                    drawn,
                    false,
                    (160.0, 100.0),
                    true,
                ),
                Border::new()
                    .automation_name("after picture")
                    .width(160.0)
                    .height(10.0)
                    .background(Color::rgb(0, 0, 0)),
            ))
            .into()
    }
}

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn a_picture_place_has_its_size_before_the_first_frame() {
    let _live = common::uia::live_window();
    // Hold the only picture worker, so no frame can be published yet.
    let (release, released) = mpsc::channel::<()>();
    assert!(
        PictureQueue::shared()
            .submit(
                PictureCancellation::default(),
                move || released.recv().expect("release worker"),
                |_| {}
            )
            .is_ok()
    );
    tessera_ui_platform_windows::shell::open_window(
        "place-test",
        Box::new(|| Box::new(|view| view.window::<PlaceProbe>("place-test", ()))),
    )
    .expect("open place window");
    let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
        .expect("place window");
    let below = || {
        common::uia::with_uia(window, |automation, root| unsafe {
            // SAFETY: UI Automation keeps the live window and element valid for this query.
            common::uia::named_element(automation, root, "after picture")?
                .CurrentBoundingRectangle()
        })
    };
    common::uia::pump_for(Duration::from_secs(1));
    let before = below().expect("element below the picture");
    let place = RECT {
        left: before.left,
        top: before.top - 100,
        right: before.right,
        bottom: before.top,
    };
    let empty = pixels(place);
    release.send(()).expect("release worker");
    // Without a reserved place the frame paints elsewhere and pushes the element down instead.
    common::uia::wait_until(Duration::from_secs(30), || {
        (pixels(place) != empty || below()?.top != before.top).then_some(())
    })
    .expect("no frame was published");
    common::uia::pump_for(Duration::from_millis(500));
    let after = below().expect("element below the picture");
    assert_eq!(
        (after.top, after.bottom),
        (before.top, before.bottom),
        "the first frame moved the page"
    );
    // SAFETY: the window belongs to this test process.
    let _ = unsafe {
        windows::Win32::UI::WindowsAndMessaging::PostMessageW(
            Some(window),
            windows::Win32::UI::WindowsAndMessaging::WM_CLOSE,
            Default::default(),
            Default::default(),
        )
    };
}
