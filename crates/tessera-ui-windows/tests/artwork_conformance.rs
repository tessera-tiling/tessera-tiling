// SPDX-License-Identifier: GPL-3.0-or-later
//! Live WinUI artwork pixels; UNRUN outside an interactive Windows desktop.
#![cfg(windows)]

mod common;

use std::time::Duration;
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::conformance::{
    ArtworkCase, RealizedStillArtwork, assert_artwork_pixels, assert_still_artwork_at_scale,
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
            .content(platform::recorded_picture(
                &input.node,
                input.drawn,
                input.dark,
                (w, h),
            ))
            .into()
    }
}

struct WinUiArtwork {
    window: Option<HWND>,
    case: Option<ArtworkCase>,
    scale: u32,
    picture: Option<windows::Win32::UI::Accessibility::IUIAutomationElement>,
}

fn bounds(window: HWND, name: &str) -> Option<RECT> {
    common::uia::with_uia(window, |automation, root| unsafe {
        common::uia::named_element(automation, root, name)?.CurrentBoundingRectangle()
    })
}

fn screen(rect: RECT) -> Vec<u8> {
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
    // SAFETY: the screen and memory DCs and bitmap are owned until after the copied pixels are read.
    unsafe {
        let dc = GetDC(None);
        let copy = CreateCompatibleDC(Some(dc));
        let mut bits = std::ptr::null_mut();
        let bitmap =
            CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).expect("DIB");
        let old = SelectObject(copy, bitmap.into());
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
            std::slice::from_raw_parts(bits.cast::<u8>(), (width * height * 4) as usize).to_vec();
        SelectObject(copy, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(copy);
        ReleaseDC(None, dc);
        result.expect("screen capture");
        pixels
    }
}

impl WinUiArtwork {
    fn set(&mut self, case: &ArtworkCase, white: bool) {
        let node = TreeNode::new(case.node.id.clone(), NodeKind::Diagram)
            .with_diagram(case.node.diagram.clone().expect("diagram"))
            .with_decorative(case.node.decorative);
        let input = Input {
            node,
            drawn: (*case.node.drawn).clone(),
            dark: case.dark,
            size: case.size,
            white,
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
        self.case = Some(case.clone());
        let expected = tessera_ui::preview::artwork::PictureSource::of(&case.node)
            .artwork(tessera_ui::preview::artwork::PictureContext {
                dark: case.dark,
                high_contrast: false,
                size: (f64::from(case.size.0), f64::from(case.size.1)),
                playback: tessera_ui::preview::artwork::Playback::Still,
            })
            .expect("neutral still")
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .expect("neutral pixels");
        let (opaque, pixel) = expected
            .rgba
            .chunks_exact(4)
            .enumerate()
            .max_by_key(|(_, rgba)| rgba[3])
            .expect("neutral artwork pixels");
        assert!(pixel[3] > 0, "neutral artwork has visible pixels");
        let (transparent, pixel) = expected
            .rgba
            .chunks_exact(4)
            .enumerate()
            .min_by_key(|(_, rgba)| rgba[3])
            .expect("neutral artwork pixels");
        assert_eq!(pixel[3], 0, "neutral artwork has a transparent pixel");
        common::uia::wait_until(Duration::from_secs(30), || {
            let rect = bounds(window, "artwork")?;
            let width = (rect.right - rect.left) as usize;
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
        .expect("picture painted");
        let picture = common::uia::with_uia(window, |automation, root| {
            // SAFETY: the elements and walker belong to the live UI Automation tree.
            unsafe {
                let parent = common::uia::named_element(automation, root, "artwork")?;
                let picture = automation.RawViewWalker()?.GetFirstChildElement(&parent)?;
                if let Some(previous) = &self.picture {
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
    }
}

impl RealizedStillArtwork for WinUiArtwork {
    fn show(&mut self, case: &ArtworkCase) {
        self.set(case, false);
    }
    fn capture(&mut self) -> Thumbnail {
        let case = self.case.as_ref().unwrap().clone();
        let window = self.window.unwrap();
        let rect = bounds(window, "artwork").expect("artwork bounds");
        let width = case.size.0 * self.scale;
        let height = case.size.1 * self.scale;
        assert_eq!(
            (rect.right - rect.left, rect.bottom - rect.top),
            (width as i32, height as i32)
        );
        let black = screen(rect);
        self.set(&case, true);
        let white = screen(rect);
        common::uia::pump_for(Duration::from_millis(100));
        assert_eq!(white, screen(rect), "white matte must show a settled frame");
        self.set(&case, false);
        assert_eq!(
            black,
            screen(rect),
            "both mattes must show the same settled frame"
        );
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for (b, w) in black.chunks_exact(4).zip(white.chunks_exact(4)) {
            let alpha = 255u16
                - (0..3)
                    .map(|c| u16::from(w[c].saturating_sub(b[c])))
                    .sum::<u16>()
                    / 3;
            for c in [2, 1, 0] {
                rgba.push(if alpha == 0 {
                    0
                } else {
                    ((u16::from(b[c]) * 255 + alpha / 2) / alpha).min(255) as u8
                });
            }
            rgba.push(alpha as u8);
        }
        let actual = Thumbnail {
            width: width as usize,
            height: height as usize,
            rgba,
        };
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

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn winui_artwork_still_conforms() {
    let _live = common::uia::live_window();
    let mut surface = WinUiArtwork {
        window: None,
        case: None,
        scale: 1,
        picture: None,
    };
    // SAFETY: this reads the current system DPI without changing the desktop.
    let dpi = unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() };
    assert!(
        dpi == 96 || dpi == 192,
        "expected a 1x or 2x display, got {dpi} DPI"
    );
    let scale = dpi / 96;
    surface.scale = scale;
    assert_still_artwork_at_scale(&mut surface, scale);
}
