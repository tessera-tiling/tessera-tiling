// SPDX-License-Identifier: GPL-3.0-or-later
//! An open picture is drawn again for the scale of the monitor its window moves to, and again
//! when the window comes back. The reader is the screen. Needs a Windows desktop session with
//! two monitors at different scales; without them the case is UNRUN.
use crate::common;

use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preview::artwork::{PictureContext, Playback};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui_test_support::conformance::compare_artwork_pixels;
use tessera_ui_windows::platform;
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, HMONITOR, MONITORINFO};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SetWindowPos, WM_CLOSE,
};
use windows_reactor::{
    Border, Color, Component, ComponentContext, View, ViewContext, WindowBackdrop, WindowVisuals,
};

const APPEAR: Duration = Duration::from_secs(30);
const NAME: &str = "scale picture";
/// The picture in logical pixels: whole device pixels at each scale Windows offers.
const SIZE: (u32, u32) = (144, 96);

fn tree() -> TreeNode {
    TreeNode::new(
        NodeId::root(Surface::Preferences).child("scale-change"),
        NodeKind::Diagram,
    )
    .with_diagram(RowDiagram::SwapOnDrag.geometry())
}

struct Probe;

impl Component for Probe {
    type Input = ();
    type Message = ();

    fn create((): &(), _: &ComponentContext<Self>) -> Self {
        Self
    }

    fn update(&mut self, (): (), _: &ComponentContext<Self>) {}

    fn view(&self, (): &(), context: &mut ViewContext<Self>) -> View {
        let size = (f64::from(SIZE.0), f64::from(SIZE.1));
        context.window_title("Tessera scale test");
        context.window_visuals(
            WindowVisuals::new()
                .backdrop(WindowBackdrop::Clear)
                .client_size(size.0, size.1),
        );
        Border::new()
            .automation_name(NAME)
            .width(size.0)
            .height(size.1)
            .background(Color::rgb(0, 0, 0))
            .content(platform::recorded_picture_with_motion(
                &tree(),
                DrawnValues::DEFAULT,
                false,
                size,
                true,
            ))
            .into()
    }
}

/// Closes the window of the case also when the case fails.
struct Open(HWND);

impl Drop for Open {
    fn drop(&mut self) {
        // SAFETY: the window belongs to this process.
        let _ = unsafe {
            PostMessageW(
                Some(self.0),
                WM_CLOSE,
                Default::default(),
                Default::default(),
            )
        };
    }
}

/// Holds the picture on its still. A scale change reads the animation setting of Windows again;
/// under the test clock the picture keeps the motion of the case, so no setting is changed. The
/// clock is in this process only.
struct Still;

impl Still {
    fn hold() -> Self {
        platform::set_picture_time_for_native_test(None, Some(0)).expect("hold the picture clock");
        Self
    }
}

impl Drop for Still {
    fn drop(&mut self) {
        let _ = platform::set_picture_time_for_native_test(None, None);
    }
}

fn dpi(window: HWND) -> u32 {
    // SAFETY: reads the DPI of the live window of this process.
    unsafe { GetDpiForWindow(window) }
}

/// The neutral still at `dpi`, laid over the black ground of the window.
fn neutral(dpi: u32) -> Thumbnail {
    let node = ResolvedNode::of(
        &tree(),
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: SIZE.0,
            height: SIZE.1,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut picture = node
        .picture_artwork(PictureContext {
            dark: false,
            high_contrast: false,
            size: (f64::from(SIZE.0), f64::from(SIZE.1)),
            playback: Playback::Still,
        })
        .expect("neutral picture")
        .raster(SIZE.0 * dpi / 96, SIZE.1 * dpi / 96)
        .expect("neutral pixels");
    for [r, g, b, a] in picture.rgba.as_chunks_mut::<4>().0 {
        for channel in [r, g, b] {
            *channel = ((u16::from(*channel) * u16::from(*a) + 127) / 255) as u8;
        }
        *a = 255;
    }
    picture
}

/// `picture` stretched to the size of `to`: what the window shows when nothing is drawn again.
fn stretched(picture: &Thumbnail, to: &Thumbnail) -> Thumbnail {
    let place = |at: usize, from: usize, to: usize| {
        let at = ((at as f64 + 0.5) * from as f64 / to as f64 - 0.5).clamp(0.0, (from - 1) as f64);
        (at as usize, (at as usize + 1).min(from - 1), at.fract())
    };
    let mut rgba = Vec::with_capacity(to.rgba.len());
    for y in 0..to.height {
        let (top, bottom, down) = place(y, picture.height, to.height);
        for x in 0..to.width {
            let (left, right, along) = place(x, picture.width, to.width);
            for channel in 0..4 {
                let at = |x: usize, y: usize| {
                    f64::from(picture.rgba[(y * picture.width + x) * 4 + channel])
                };
                let upper = at(left, top) * (1.0 - along) + at(right, top) * along;
                let lower = at(left, bottom) * (1.0 - along) + at(right, bottom) * along;
                rgba.push((upper * (1.0 - down) + lower * down).round() as u8);
            }
        }
    }
    Thumbnail {
        width: to.width,
        height: to.height,
        rgba,
    }
}

/// The sum of the channel differences of two pictures of one size.
fn distance(a: &Thumbnail, b: &Thumbnail) -> u64 {
    a.rgba
        .iter()
        .zip(&b.rgba)
        .map(|(a, b)| u64::from(a.abs_diff(*b)))
        .sum()
}

/// What the screen shows in the place of the picture.
fn shown(window: HWND) -> Option<Thumbnail> {
    // SAFETY: UI Automation keeps the live window and element valid for this query.
    let rect: RECT = common::uia::with_uia(window, |automation, root| unsafe {
        common::uia::named_element(automation, root, NAME)?.CurrentBoundingRectangle()
    })?;
    if rect.right <= rect.left || rect.bottom <= rect.top {
        return None;
    }
    let rows = super::winui_page_states::grab(rect);
    Some(Thumbnail {
        width: rows[0].len(),
        height: rows.len(),
        rgba: rows
            .into_iter()
            .flatten()
            .flat_map(|(r, g, b)| [r, g, b, 255])
            .collect(),
    })
}

/// Waits until the window is at `scale` and shows the neutral picture of that scale.
fn wait_drawn(window: HWND, scale: u32) -> Thumbnail {
    let expected = neutral(scale);
    let mut last = String::from("no picture");
    common::uia::wait_until(APPEAR, || {
        if dpi(window) != scale {
            last = format!("the window is at {} dpi", dpi(window));
            return None;
        }
        let actual = shown(window)?;
        match compare_artwork_pixels(&actual, &expected) {
            Ok(()) => Some(actual),
            Err(error) => {
                last = error;
                None
            }
        }
    })
    .unwrap_or_else(|| panic!("the picture is not drawn for {scale} dpi: {last}"))
}

/// Moves the window onto `monitor`, as a person drags it there.
fn move_to(window: HWND, monitor: u64) {
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: the handle comes from the enumeration of this run, the out-structure has its size
    // set, and the window belongs to this process.
    unsafe {
        GetMonitorInfoW(HMONITOR(monitor as usize as *mut _), &mut info)
            .ok()
            .expect("monitor bounds");
        SetWindowPos(
            window,
            None,
            info.rcWork.left + 80,
            info.rcWork.top + 80,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
    }
    .expect("move the window");
}

#[test]
#[ignore = "requires an interactive Windows desktop with mixed monitor scales"]
fn an_open_picture_is_drawn_again_at_the_scale_of_its_monitor() {
    let _live = common::uia::live_window();
    let monitors = common::monitor_dpi_by_handle();
    let Some((home, away)) = monitors.iter().find_map(|a| {
        let b = monitors.iter().find(|b| b.1 > a.1)?;
        Some((*a, *b))
    }) else {
        tessera_ui_test_support::test_support::test_env::exit_unrun(
            "an_open_picture_is_drawn_again_at_the_scale_of_its_monitor",
            "two monitors at different scales",
            &format!("the monitors are {monitors:?}"),
        )
    };
    let _still = Still::hold();
    tessera_ui_platform_windows::shell::open_window(
        "scale-test",
        Box::new(|| Box::new(|view| view.window::<Probe>("scale-test", ()))),
    )
    .expect("open the picture window");
    let window = common::uia::wait_until(APPEAR, common::uia::process_window).expect("the window");
    let open = Open(window);
    move_to(window, home.0);
    wait_drawn(window, home.1);
    for (from, to) in [(home, away), (away, home)] {
        move_to(window, to.0);
        let actual = wait_drawn(window, to.1);
        let expected = neutral(to.1);
        let fresh = distance(&actual, &expected);
        let stale = distance(&actual, &stretched(&neutral(from.1), &expected));
        println!(
            "scale change {} to {} dpi: distance to the new picture {fresh}, to the old one {stale}",
            from.1, to.1
        );
        assert!(
            fresh * 2 < stale,
            "the window stretches the picture of {} dpi at {} dpi: {fresh} and {stale}",
            from.1,
            to.1
        );
    }
    drop(open);
    common::uia::wait_until(APPEAR, || {
        common::uia::process_window().is_none().then_some(())
    })
    .expect("the picture window closes");
}
