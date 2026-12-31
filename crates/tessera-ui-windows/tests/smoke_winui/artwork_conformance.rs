// SPDX-License-Identifier: GPL-3.0-or-later
//! Live WinUI artwork pixels; UNRUN outside an interactive Windows desktop.
#![cfg(windows)]

use crate::common;

use std::time::Duration;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::TreeNode;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::conformance::{
    ArtworkCase, ArtworkMotion, RealizedArtwork, RealizedStillArtwork,
    assert_artwork_conforms_at_scale, assert_artwork_pixels, assert_still_artwork_at_scale,
    compare_artwork_pixels,
};
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, RECT};
use windows_reactor::{
    Border, Color, Component, ComponentContext, View, ViewContext, WindowBackdrop, WindowVisuals,
};

#[derive(Clone, PartialEq)]
struct Input {
    node: TreeNode,
    drawn: DrawnValues,
    dark: bool,
    size: (u32, u32),
    white: bool,
    reduced: bool,
}

struct Probe;
impl Component for Probe {
    type Input = Input;
    type Message = ();
    fn create(_: &Input, _: &ComponentContext<Self>) -> Self {
        Self
    }
    fn update(&mut self, _: (), _: &ComponentContext<Self>) {}
    fn view(&self, input: &Input, context: &mut ViewContext<Self>) -> View {
        let (w, h) = (f64::from(input.size.0), f64::from(input.size.1));
        context.window_title("Tessera artwork conformance");
        context.window_visuals(
            WindowVisuals::new()
                .backdrop(WindowBackdrop::Clear)
                .client_size(w, h),
        );
        let ground = if input.white { 255 } else { 0 };
        Border::new()
            .automation_name("artwork")
            .width(w)
            .height(h)
            .background(Color::rgb(ground, ground, ground))
            .content(platform::recorded_picture_with_motion(
                &input.node,
                input.drawn,
                input.dark,
                (w, h),
                input.reduced,
            ))
            .into()
    }
}

struct WinUiArtwork {
    window: Option<HWND>,
    case: Option<ArtworkCase>,
    scale: u32,
    picture: Option<windows::Win32::UI::Accessibility::IUIAutomationElement>,
    elapsed: u32,
}

fn bounds(window: HWND, name: &str) -> Option<RECT> {
    // SAFETY: UI Automation keeps the live window and element valid for this query.
    common::uia::with_uia(window, |automation, root| unsafe {
        common::uia::named_element(automation, root, name)?.CurrentBoundingRectangle()
    })
}

/// The composed screen inside `rect` as BGRX, row by row from the top.
pub(super) fn screen(rect: RECT) -> Vec<u8> {
    shot(rect, None)
}

/// The composed screen inside `rect`, or what the window `own` with that rectangle draws by itself.
fn shot(rect: RECT, own: Option<HWND>) -> Vec<u8> {
    use windows::Win32::Graphics::Gdi::{
        BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS,
        DeleteDC, DeleteObject, GetDC, HDC, ReleaseDC, SRCCOPY, SelectObject,
    };
    #[link(name = "user32")]
    unsafe extern "system" {
        fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
    }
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
    // SAFETY: the screen and memory DCs and bitmap are owned until after the copied pixels are read.
    unsafe {
        let dc = GetDC(None);
        let copy = CreateCompatibleDC(Some(dc));
        let mut bits = std::ptr::null_mut();
        let bitmap =
            CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("DIB");
        let old = SelectObject(copy, bitmap.into());
        let copied = if let Some(window) = own {
            // PW_RENDERFULLCONTENT: composed WinUI content included.
            PrintWindow(window, copy, 2) != 0
        } else {
            BitBlt(
                copy,
                0,
                0,
                width,
                height,
                Some(dc),
                rect.left,
                rect.top,
                SRCCOPY,
            )
            .is_ok()
        };
        let pixels =
            std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize).to_vec();
        SelectObject(copy, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, dc);
        assert!(copied, "capture failed (own window: {})", own.is_some());
        pixels
    }
}

/// Says whether another window covers the probe window, and saves what the probe window draws by
/// itself as a PNG in the folder `TESSERA_ARTWORK_FAILURE_DIR`, when that names one.
fn report_failure(window: HWND) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::{
        GA_ROOT, GetAncestor, GetWindowRect, WindowFromPoint,
    };
    let mut rect = RECT::default();
    // SAFETY: queries of the live window of this process.
    let top = unsafe {
        GetWindowRect(window, &mut rect).expect("window bounds");
        let centre = POINT {
            x: (rect.left + rect.right) / 2,
            y: (rect.top + rect.bottom) / 2,
        };
        GetAncestor(WindowFromPoint(centre), GA_ROOT)
    };
    eprintln!("artwork window {rect:?}, covered: {}", top != window);
    let Some(folder) = std::env::var_os("TESSERA_ARTWORK_FAILURE_DIR") else {
        return;
    };
    let mut rgb = Vec::new();
    for pixel in shot(rect, Some(window)).as_chunks::<4>().0 {
        rgb.extend([pixel[2], pixel[1], pixel[0]]);
    }
    let path = std::path::Path::new(&folder).join("artwork-window.png");
    let file = std::fs::File::create(&path).expect("failure picture");
    let mut encoder = png::Encoder::new(
        file,
        (rect.right - rect.left) as u32,
        (rect.bottom - rect.top) as u32,
    );
    encoder.set_color(png::ColorType::Rgb);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&rgb))
        .expect("write failure picture");
    eprintln!("artwork window saved to {}", path.display());
}

/// Rebuild the straight-alpha thumbnail from one black-matte and one
/// white-matte shot: the compositing `capture` has always used.
fn matte_pair_thumbnail(black: &[u8], white: &[u8], width: u32, height: u32) -> Thumbnail {
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for (b, w) in black
        .as_chunks::<4>()
        .0
        .iter()
        .zip(white.as_chunks::<4>().0.iter())
    {
        let alpha = 255u16
            - (0..3)
                .map(|c| u16::from(w[c].saturating_sub(b[c])))
                .sum::<u16>()
                / 3;
        for c in [2, 1, 0] {
            rgba.push(
                ((u16::from(b[c]) * 255 + alpha / 2)
                    .checked_div(alpha)
                    .unwrap_or(0))
                .min(255) as u8,
            );
        }
        rgba.push(alpha as u8);
    }
    Thumbnail {
        width: width as usize,
        height: height as usize,
        rgba,
    }
}

impl WinUiArtwork {
    fn set(&mut self, case: &ArtworkCase, white: bool) {
        let mut node = TreeNode::new(case.node.id.clone(), case.node.kind)
            .with_decorative(case.node.decorative);
        node.diagram = case.node.diagram.clone();
        node.miniature = case.node.miniature.clone();
        let input = Input {
            node,
            drawn: *case.node.drawn,
            dark: case.dark,
            size: case.size,
            white,
            reduced: case.motion != ArtworkMotion::Normal,
        };
        tessera_ui_platform_windows::shell::open_window(
            "artwork-conformance",
            Box::new(move || {
                Box::new(move |view| view.window::<Probe>("artwork-conformance", input.clone()))
            }),
        )
        .expect("open artwork probe");
        let window = common::uia::wait_until(Duration::from_secs(30), common::uia::process_window)
            .expect("artwork window");
        if let Some(previous) = self.window {
            assert_eq!(
                window, previous,
                "the artwork window must stay open between cases"
            );
        }
        // SAFETY: the live window belongs to this process.
        let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) };
        assert_eq!(dpi, case.scale * 96, "display scale");
        self.window = Some(window);
        let expected = self.expected_frame(case);
        let (opaque, pixel) = expected
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .max_by_key(|(_, rgba)| rgba[3])
            .expect("neutral artwork pixels");
        assert!(pixel[3] > 0, "neutral artwork has visible pixels");
        let (transparent, pixel) = expected
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .enumerate()
            .min_by_key(|(_, rgba)| rgba[3])
            .expect("neutral artwork pixels");
        assert_eq!(pixel[3], 0, "neutral artwork has a transparent pixel");
        common::uia::wait_until(Duration::from_secs(30), || {
            // The still comes first, and under the test clock no timer asks for the animation.
            #[cfg(debug_assertions)]
            if case.motion == ArtworkMotion::Normal {
                platform::set_picture_time_for_native_test(
                    Some(window),
                    Some(u64::from(self.elapsed)),
                )
                .expect("wake picture");
            }
            let rect = bounds(window, "artwork")?;
            let width = (rect.right - rect.left) as usize;
            if (rect.right - rect.left, rect.bottom - rect.top)
                != (expected.width as i32, expected.height as i32)
            {
                return None;
            }
            let pixels = screen(rect);
            [opaque, transparent]
                .into_iter()
                .all(|pixel| {
                    let x = pixel % expected.width;
                    let y = pixel / expected.width;
                    let offset = (y * width + x) * 4;
                    let rgba = &expected.rgba[pixel * 4..pixel * 4 + 4];
                    (0..3).all(|channel| {
                        let alpha = u16::from(rgba[3]);
                        let background = if white { 255 } else { 0 };
                        let reference = (u16::from(rgba[2 - channel]) * alpha
                            + background * (255 - alpha)
                            + 127)
                            / 255;
                        u16::from(pixels[offset + channel]).abs_diff(reference)
                            <= u16::from(
                                tessera_ui_test_support::conformance::ARTWORK_CHANNEL_TOLERANCE,
                            )
                    })
                })
                .then_some(())
        })
        .unwrap_or_else(|| {
            report_failure(window);
            panic!("picture painted")
        });
        let picture = common::uia::with_uia(window, |automation, root| {
            // SAFETY: the elements and walker belong to the live UI Automation tree.
            unsafe {
                let parent = common::uia::named_element(automation, root, "artwork")?;
                let picture = automation.RawViewWalker()?.GetFirstChildElement(&parent)?;
                if let Some(previous) = &self.picture
                    && self
                        .case
                        .as_ref()
                        .is_some_and(|old| old.node.kind == case.node.kind)
                {
                    assert!(
                        automation.CompareElements(previous, &picture)?.as_bool(),
                        "the same Picture must receive each case"
                    );
                }
                Ok(picture)
            }
        })
        .expect("picture identity");
        self.picture = Some(picture);
        self.case = Some(case.clone());
    }

    /// Neutral pixels for the case at the frozen presentation clock: the Still
    /// frame once the animation reached its end, else the frame at the clock.
    /// Moved out of `set` unchanged so `capture` can gate on the same frame.
    fn expected_frame(&self, case: &ArtworkCase) -> Thumbnail {
        let source = tessera_ui::preview::artwork::PictureSource::of(&case.node);
        let context = tessera_ui::preview::artwork::PictureContext {
            dark: case.dark,
            high_contrast: false,
            size: (f64::from(case.size.0), f64::from(case.size.1)),
            playback: tessera_ui::preview::artwork::Playback::At(0),
        };
        let duration = source
            .artwork(context)
            .expect("neutral picture")
            .duration_ms;
        let playback = if case.motion != ArtworkMotion::Normal || self.elapsed >= duration {
            tessera_ui::preview::artwork::Playback::Still
        } else {
            tessera_ui::preview::artwork::Playback::At(self.elapsed)
        };
        source
            .artwork(tessera_ui::preview::artwork::PictureContext {
                playback,
                ..context
            })
            .expect("neutral still")
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .expect("neutral pixels")
    }
}

impl RealizedStillArtwork for WinUiArtwork {
    fn show(&mut self, case: &ArtworkCase) {
        self.set(case, false);
    }
    fn capture(&mut self) -> Thumbnail {
        let case = self.case.as_ref().unwrap().clone();
        let window = self.window.unwrap();
        let width = case.size.0 * self.scale;
        let height = case.size.1 * self.scale;
        // Hold the frozen presentation clock across both matte shots so black
        // and white record the same frame instead of two ticks of a repaint.
        // The clock is process-global and `set` only writes the same `elapsed`;
        // the peer schedules no wake timer while it is set.
        #[cfg(debug_assertions)]
        platform::set_picture_time_for_native_test(Some(window), Some(u64::from(self.elapsed)))
            .expect("hold picture clock");
        let expected = self.expected_frame(&case);
        // Settle one full pair under the shared comparator. Entry shows
        // black: `show` opens on black, every prior attempt ends on black,
        // and the tail below flips nothing, so no opening `set` is needed.
        // Every retry path also ends on black: a white-side failure falls
        // through to the trailing `set(false)`. Stability alone never passes
        // a stale shot: the compare below is the real gate.
        let (black, black_again, white, white_again, actual) =
            common::uia::wait_until(Duration::from_secs(30), || {
                let rect = bounds(window, "artwork")?;
                assert_eq!(
                    (rect.right - rect.left, rect.bottom - rect.top),
                    (width as i32, height as i32)
                );
                let black = screen(rect);
                self.set(&case, true);
                let settled = (|| {
                    let rect = bounds(window, "artwork")?;
                    assert_eq!(
                        (rect.right - rect.left, rect.bottom - rect.top),
                        (width as i32, height as i32)
                    );
                    let white = screen(rect);
                    common::uia::pump_for(Duration::from_millis(100));
                    let rect = bounds(window, "artwork")?;
                    let white_again = screen(rect);
                    if white_again != white {
                        return None;
                    }
                    let actual = matte_pair_thumbnail(&black, &white, width, height);
                    compare_artwork_pixels(&actual, &expected).ok()?;
                    Some((white, white_again, actual))
                })();
                self.set(&case, false);
                let (white, white_again, actual) = settled?;
                let rect = bounds(window, "artwork")?;
                assert_eq!(
                    (rect.right - rect.left, rect.bottom - rect.top),
                    (width as i32, height as i32)
                );
                let black_again = screen(rect);
                if black_again != black {
                    return None;
                }
                Some((black, black_again, white, white_again, actual))
            })
            .unwrap_or_else(|| {
                report_failure(window);
                panic!("mattes must settle on the neutral frame")
            });
        // The window is black here. Both asserts below verify the exact
        // verified pair against its own stability re-shots: no new `set` or
        // `screen` runs in the tail, and only the passed pair is returned.
        assert_eq!(white, white_again, "white matte must show a settled frame");
        assert_eq!(
            black, black_again,
            "both mattes must show the same settled frame"
        );
        let mut shifted = actual.clone();
        for row in shifted.rgba.chunks_exact_mut(actual.width * 4) {
            row.copy_within(..(actual.width - 2) * 4, 8);
            row[..8].fill(0);
        }
        assert!(
            std::panic::catch_unwind(|| assert_artwork_pixels(&shifted, &actual)).is_err(),
            "the comparator must reject a two-pixel shift"
        );
        actual
    }
    fn decoration_exposed(&self) -> bool {
        common::uia::with_uia(self.window.unwrap(), |automation, root| {
            // SAFETY: UI Automation owns the live elements and walkers throughout this read.
            unsafe {
                let black = common::uia::named_element(automation, root, "artwork")?;
                let exposed = automation
                    .ControlViewWalker()?
                    .GetFirstChildElement(&black)
                    .is_ok();
                let walker = automation.RawViewWalker()?;
                fn focused_descendant(
                    walker: &windows::Win32::UI::Accessibility::IUIAutomationTreeWalker,
                    parent: &windows::Win32::UI::Accessibility::IUIAutomationElement,
                ) -> windows::core::Result<bool> {
                    // SAFETY: the walker and its elements remain live throughout the traversal.
                    unsafe {
                        let mut child = walker.GetFirstChildElement(parent);
                        while let Ok(element) = child {
                            if element.CurrentIsKeyboardFocusable()?.as_bool()
                                || focused_descendant(walker, &element)?
                            {
                                return Ok(true);
                            }
                            child = walker.GetNextSiblingElement(&element);
                        }
                    }
                    Ok(false)
                }
                Ok(exposed || focused_descendant(&walker, &black)?)
            }
        })
        .expect("artwork accessibility")
    }
    fn close(&mut self) {
        use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_CLOSE};
        // SAFETY: the handle belongs to the probe window in this process.
        unsafe {
            PostMessageW(
                Some(self.window.unwrap()),
                WM_CLOSE,
                Default::default(),
                Default::default(),
            )
        }
        .expect("close artwork window");
    }
}

#[cfg(debug_assertions)]
impl RealizedArtwork for WinUiArtwork {
    fn show(&mut self, case: &ArtworkCase) {
        self.elapsed = 0;
        platform::set_picture_time_for_native_test(None, Some(0)).expect("set picture clock");
        self.set(case, false);
    }

    fn advance(&mut self, elapsed_ms: u32) {
        self.elapsed = elapsed_ms;
        let case = self.case.as_ref().expect("shown picture").clone();
        platform::set_picture_time_for_native_test(self.window, Some(u64::from(elapsed_ms)))
            .expect("advance picture clock");
        let source = tessera_ui::preview::artwork::PictureSource::of(&case.node);
        let context = tessera_ui::preview::artwork::PictureContext {
            dark: case.dark,
            high_contrast: false,
            size: (f64::from(case.size.0), f64::from(case.size.1)),
            playback: tessera_ui::preview::artwork::Playback::At(0),
        };
        let duration = source
            .artwork(context)
            .expect("neutral picture")
            .duration_ms;
        let playback = if case.motion != ArtworkMotion::Normal || elapsed_ms >= duration {
            tessera_ui::preview::artwork::Playback::Still
        } else {
            tessera_ui::preview::artwork::Playback::At(elapsed_ms)
        };
        let expected = source
            .artwork(tessera_ui::preview::artwork::PictureContext {
                playback,
                ..context
            })
            .expect("neutral frame")
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .expect("neutral frame pixels");
        common::uia::wait_until(Duration::from_secs(30), || {
            let actual = RealizedStillArtwork::capture(self);
            tessera_ui_test_support::conformance::compare_artwork_pixels(&actual, &expected)
                .is_ok()
                .then_some(())
        })
        .expect("native animation frame");
    }

    fn capture(&mut self) -> Thumbnail {
        RealizedStillArtwork::capture(self)
    }

    fn decoration_exposed(&self) -> bool {
        RealizedStillArtwork::decoration_exposed(self)
    }

    fn close(&mut self) {
        RealizedStillArtwork::close(self);
    }
}

#[cfg(debug_assertions)]
fn surface() -> WinUiArtwork {
    let scale: u32 = std::env::var("TESSERA_ARTWORK_SCALE")
        .expect("TESSERA_ARTWORK_SCALE must identify the display scale")
        .parse()
        .expect("TESSERA_ARTWORK_SCALE must be an integer");
    assert!(scale == 1 || scale == 2, "expected 1x or 2x display");
    WinUiArtwork {
        window: None,
        case: None,
        scale,
        picture: None,
        elapsed: 0,
    }
}

#[cfg(debug_assertions)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn winui_artwork_conforms() {
    let _live = common::uia::live_window();
    let mut surface = surface();
    let scale = surface.scale;
    platform::set_picture_time_for_native_test(None, Some(0)).expect("set picture clock");
    assert_artwork_conforms_at_scale(&mut surface, scale);
    platform::set_picture_time_for_native_test(None, None).expect("restore picture clock");
}

/// The first case fills an empty place, whose picture is handed over as pixels and not as a PNG.
#[cfg(debug_assertions)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn winui_artwork_still_conforms() {
    let _live = common::uia::live_window();
    let mut surface = surface();
    let scale = surface.scale;
    platform::set_picture_time_for_native_test(None, Some(0)).expect("set picture clock");
    assert_still_artwork_at_scale(&mut surface, scale);
    platform::set_picture_time_for_native_test(None, None).expect("restore picture clock");
}

/// The still matrix with a notice of a changed setting after each picture.
#[cfg(debug_assertions)]
struct Noticed(WinUiArtwork);

#[cfg(debug_assertions)]
impl Noticed {
    fn notice(&self) {
        use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, WM_SETTINGCHANGE};
        // SAFETY: the live window belongs to this process and the message carries no pointer.
        unsafe { SendMessageW(self.0.window.unwrap(), WM_SETTINGCHANGE, None, None) };
    }
}

#[cfg(debug_assertions)]
impl RealizedStillArtwork for Noticed {
    fn show(&mut self, case: &ArtworkCase) {
        RealizedStillArtwork::show(&mut self.0, case);
        self.notice();
        // A picture that took the motion of the system now gets its still and then its animation.
        for _ in 0..5 {
            platform::set_picture_time_for_native_test(self.0.window, Some(0))
                .expect("wake picture");
            common::uia::pump_for(Duration::from_millis(100));
        }
    }
    fn capture(&mut self) -> Thumbnail {
        RealizedStillArtwork::capture(&mut self.0)
    }
    fn decoration_exposed(&self) -> bool {
        RealizedStillArtwork::decoration_exposed(&self.0)
    }
    /// Without the test clock the same notice selects the motion of the system, which is on.
    fn close(&mut self) {
        let rect = bounds(self.0.window.unwrap(), "artwork").expect("artwork bounds");
        let still = screen(rect);
        platform::set_picture_time_for_native_test(None, None).expect("release picture clock");
        self.notice();
        common::uia::wait_until(Duration::from_secs(10), || {
            (screen(rect) != still).then_some(())
        })
        .expect("the notice must select the motion of the system");
        RealizedStillArtwork::close(&mut self.0);
    }
}

#[cfg(debug_assertions)]
#[test]
#[ignore = "requires an interactive Windows desktop"]
fn a_setting_notice_keeps_the_motion_of_the_case_under_the_test_clock() {
    let _live = common::uia::live_window();
    let _motion = crate::artwork_playback::MotionSetting::set(true);
    let surface = surface();
    let scale = surface.scale;
    platform::set_picture_time_for_native_test(None, Some(0)).expect("set picture clock");
    assert_still_artwork_at_scale(&mut Noticed(surface), scale);
}
