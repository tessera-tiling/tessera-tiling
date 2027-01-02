// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use std::process::{Child, Command};
use tessera_core::geometry::Point;
use tessera_ui::hud::{HudTimeline, HudWindowLayer, card_shadow, centered_origin};
use tessera_ui_platform_windows::hud::Win32HudSurface;
use windows::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

const TITLE: PCWSTR = w!("Tessera corner proof backdrop");
const COLOURS: [(&str, u32); 2] = [("bright", 0x00e8_d5bb), ("dark", 0x0038_4959)];

struct Ground {
    child: Child,
    clicks: std::path::PathBuf,
}

impl Ground {
    fn start(rgb: u32) -> Self {
        let clicks =
            std::env::temp_dir().join(format!("tessera-corner-{}.txt", std::process::id()));
        std::fs::write(&clicks, b"").unwrap();
        let child = Command::new("powershell")
            .args([
                "-NoProfile",
                "-Command",
                r#"
                $ErrorActionPreference = 'Stop'
                Add-Type -AssemblyName System.Windows.Forms,System.Drawing
                $form = New-Object Windows.Forms.Form
                $form.Text = 'Tessera corner proof backdrop'
                $form.FormBorderStyle = 'None'
                $form.StartPosition = 'Manual'
                $form.Bounds = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea
                $form.BackColor = [Drawing.ColorTranslator]::FromHtml('#' + $env:TESSERA_CORNER_BG)
                $form.Add_MouseDown({ [IO.File]::AppendAllText($env:TESSERA_CORNER_CLICKS, '1') })
                [Windows.Forms.Application]::Run($form)
            "#,
            ])
            .env("TESSERA_CORNER_BG", format!("{rgb:06x}"))
            .env("TESSERA_CORNER_CLICKS", &clicks)
            .spawn()
            .unwrap();
        let probe = Self { child, clicks };
        let mut owner = 0;
        // SAFETY: the live window's owner is written to the local variable.
        unsafe { GetWindowThreadProcessId(shown(TITLE), Some(&mut owner)) };
        assert_eq!(
            owner,
            probe.child.id(),
            "the other program owns the backdrop"
        );
        probe
    }

    fn click_reaches_it(&self, point: POINT) {
        let count = || std::fs::metadata(&self.clicks).unwrap().len();
        let before = count();
        click(point);
        assert_eq!(count(), before + 1, "the other program receives {point:?}");
    }
}

impl Drop for Ground {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        let _ = std::fs::remove_file(&self.clicks);
    }
}

pub(super) fn window_rect(window: HWND) -> RECT {
    let mut rect = RECT::default();
    // SAFETY: uses a live window and writes to the caller's rectangle.
    unsafe { GetWindowRect(window, &raw mut rect) }.unwrap();
    rect
}

pub(super) fn corners(at: RECT) -> [(i32, i32); 4] {
    [
        (at.left, at.top),
        (at.right - 1, at.top),
        (at.left, at.bottom - 1),
        (at.right - 1, at.bottom - 1),
    ]
}

fn blend(behind: u32, above: u32, alpha: f64) -> u32 {
    [16, 8, 0].into_iter().fold(0, |out, shift| {
        let channel = |rgb: u32| f64::from(rgb >> shift & 255);
        out << 8 | (channel(behind) * (1.0 - alpha) + channel(above) * alpha).round() as u32
    })
}

pub(super) fn close_colour(actual: u32, expected: u32, tolerance: u32, context: &str) {
    assert!(
        [16, 8, 0].into_iter().all(|shift| {
            ((actual >> shift) & 255).abs_diff((expected >> shift) & 255) <= tolerance
        }),
        "{context}: {actual:06x} differs from {expected:06x}"
    );
}

pub(super) fn shadow_corners(window: HWND, frame: RECT, ground: u32) -> [u32; 4] {
    // SAFETY: reads the DPI from a live top-level window.
    let dpi = unsafe { GetDpiForWindow(window) };
    let w = to_logical((frame.right - frame.left) as u32, dpi);
    let h = to_logical((frame.bottom - frame.top) as u32, dpi);
    let shadow = card_shadow(&HUD_CARD, (w, h)).unwrap();
    let (top, side, _) = HUD_CARD.shadow_room();
    [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)].map(|(x, y)| {
        let i = ((y + top) * shadow.width + x + side) as usize * 4;
        let rgb = u32::from_be_bytes([
            0,
            shadow.pixels[i],
            shadow.pixels[i + 1],
            shadow.pixels[i + 2],
        ]);
        blend(ground, rgb, f64::from(shadow.pixels[i + 3]) / 255.0)
    })
}

fn wait_for_paint(at: RECT, ground: u32) {
    use windows::Win32::Graphics::Gdi::GetPixel;

    let x = at.right - 7;
    let y = (at.top + at.bottom) / 2;
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    loop {
        // SAFETY: the DC is queried once and released before pumping messages.
        let pixel = unsafe {
            let screen = GetDC(None);
            let pixel = GetPixel(screen, x, y).0;
            ReleaseDC(None, screen);
            pixel
        };
        if pixel.swap_bytes() >> 8 != ground && pixel != u32::MAX {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "WinUI did not paint the card over the backing window"
        );
        crate::common::uia::pump_for(Duration::from_millis(25));
    }
}

#[test]
#[ignore = "Tier 4: requires live Windows desktop / WinUI session"]
fn the_desktop_stays_clear_through_the_fade_and_takes_corner_clicks() {
    let _live = crate::common::uia::live_window();
    let work = crate::common::work_area::primary_work_area();
    let device_work = crate::common::work_area::work_area();
    let timeout = Duration::from_secs(25);
    let settle = Duration::from_millis(140);
    let pump = crate::common::uia::pump_for;
    for (background, rgb) in COLOURS {
        let ground = Ground::start(rgb);
        for locale in ["en", "pt-BR"] {
            let l = Arc::new(Localizer::with_locale(locale));
            let mut hud = Win32HudSurface::with_errors(
                timeout,
                Default::default(),
                Arc::clone(&l),
                DrawnValues::DEFAULT,
            );
            hud.place_within(work);
            hud.input().unwrap().bind(Arc::new(|_| {}));
            let notice = Hud::tree(&HudNotice::layout_card(
                LayoutId::Tall,
                Some("DP-1"),
                Some(3),
                &l,
            ));
            let title = HSTRING::from(spoken_text(&notice, &l));
            hud.show(&notice);
            let card = shown(PCWSTR(title.as_ptr()));
            wait_for_paint(window_rect(card), rgb);
            shot(
                window_rect(card),
                &format!("corners-layout-{locale}-{background}"),
            );
            HudSurface::destroy(&hud);
            assert!(is_gone(PCWSTR(title.as_ptr())));

            let tree = Hud::tree(&with_button(&l));
            let title = HSTRING::from(spoken_text(&tree, &l));
            hud.show(&tree);
            let card = shown(PCWSTR(title.as_ptr()));
            wait_for_paint(window_rect(card), rgb);
            let frame = window_rect(card);
            let width = frame.right - frame.left;
            let high = frame.bottom - frame.top;
            let point = Point::new(device_work.left + 1, device_work.top + 1);
            let bounds = Rect::new(
                device_work.left,
                device_work.top,
                (device_work.right - device_work.left) as u32,
                (device_work.bottom - device_work.top) as u32,
            )
            .unwrap();
            let center = centered_origin(&[bounds], point, width as u32, high as u32).unwrap();
            assert!(
                (center.x - frame.left).abs() <= 2 && (center.y - frame.top).abs() <= 2,
                "the native card stays at the core's origin: {center:?}, {frame:?}"
            );
            let key = format!("corners-button-{locale}-{background}");
            let read = |pixels: &[u32], x: i32, y: i32| {
                pixels[((y - frame.top) * width + x - frame.left) as usize]
            };
            let full = shot(frame, &format!("{key}-full"));
            let inside = (frame.right - 7, frame.top + high / 2);
            assert_ne!(read(&full, inside.0, inside.1), rgb, "the card is painted");
            for ((x, y), expected) in corners(frame)
                .into_iter()
                .zip(shadow_corners(card, frame, rgb))
            {
                close_colour(read(&full, x, y), expected, 2, &key);
            }

            let mut fade = HudTimeline::new(HUD_CARD, timeout);
            fade.trigger();
            let quarter = Duration::from_millis(u64::from(HUD_CARD.fade_in_ms) / 4);
            for part in 0..=4 {
                let step = fade.advance(if part == 0 { Duration::ZERO } else { quarter });
                hud.set_presentation(step.opacity, step.scale);
                pump(settle);
                assert_eq!(
                    window_rect(card),
                    frame,
                    "opacity does not displace the card"
                );
                let label = format!("{key}-fade-{part}");
                let pixels = shot(frame, &label);
                assert!(!pixels.is_empty());
                for (x, y) in corners(frame).into_iter().chain([inside]) {
                    close_colour(
                        read(&pixels, x, y),
                        blend(rgb, read(&full, x, y), step.opacity),
                        8,
                        &label,
                    );
                }
            }
            assert_eq!(
                fade.opacity(),
                1.0,
                "the core fade completed in its duration"
            );
            for (x, y) in corners(frame) {
                ground.click_reaches_it(POINT { x, y });
            }
            ground.click_reaches_it(POINT {
                x: frame.right + 6,
                y: frame.top + high / 2,
            });
            ground.click_reaches_it(POINT {
                x: frame.right - 30,
                y: frame.bottom + 20,
            });
            HudWindowLayer::hide(&mut hud);
            assert!(is_gone(PCWSTR(title.as_ptr())));
        }
    }
}
