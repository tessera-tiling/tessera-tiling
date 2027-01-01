// SPDX-License-Identifier: GPL-3.0-or-later

use rstest::{fixture, rstest};
use tessera_ui::accent::AccentPaint;
use tessera_ui::plugin::notify_accent;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::contrast_ratio;
use tessera_ui_tables::windows::Win32Translation;
use tessera_ui_test_support::{assert_eq, assert_ne};

struct RestoreAccent(Option<[u8; 3]>);

impl Drop for RestoreAccent {
    fn drop(&mut self) {
        notify_accent(self.0);
    }
}

#[fixture]
fn restore_accent() -> RestoreAccent {
    RestoreAccent(tessera_ui::accent::user_accent())
}

fn grounds(dark: bool) -> [[u8; 3]; 3] {
    [Color::WindowBackground, Color::Card, Color::Sidebar].map(|role| {
        let [r, g, b, _] = Win32Translation::role(role, dark).to_le_bytes();
        [r, g, b]
    })
}

fn paint(chosen: [u8; 3], dark: bool) -> AccentPaint {
    let [window, card, sidebar] = grounds(dark);
    AccentPaint::in_preferences(chosen, dark, window, card, sidebar)
}

fn native_palette() -> [[u8; 3]; 7] {
    [
        [12, 24, 48],
        [18, 36, 72],
        [24, 48, 96],
        [30, 60, 120],
        [60, 90, 150],
        [90, 120, 180],
        [120, 150, 210],
    ]
}

fn shade(palette: [[u8; 3]; 7], step: i8) -> Option<[u8; 3]> {
    palette.get(usize::try_from(step + 3).ok()?).copied()
}

fn ratio(a: [u8; 3], b: [u8; 3]) -> f64 {
    contrast_ratio(a.map(f64::from), b.map(f64::from))
}

#[rstest]
#[case::orange([0xc2, 0x41, 0x0f])]
#[case::yellow([0xaf, 0xff, 0x00])]
#[case::dark_blue([0x10, 0x10, 0x60])]
#[case::white([255; 3])]
#[case::black([0; 3])]
fn custom_fills_keep_fixed_native_marks_readable(
    restore_accent: RestoreAccent,
    #[case] chosen: [u8; 3],
) {
    let _restore = restore_accent;
    notify_accent(Some(chosen));
    let shades = DrawnValues::windows_accent_shades(false, |dark| paint(chosen, dark), |_| None)
        .expect("a custom choice needs no native shades");
    for (dark, fill, ink) in [(false, shades[2], [255; 3]), (true, shades[5], [0; 3])] {
        assert!(
            ratio(fill, ink) >= 4.5,
            "{chosen:?}: {fill:?} under {ink:?}"
        );
        for ground in grounds(dark) {
            assert!(
                ratio(fill, ground) >= 3.0,
                "{chosen:?}: {fill:?} on {ground:?}"
            );
        }
    }
    assert!(ratio(shades[3], [255; 3]) >= 4.5, "native selected text");
    assert_eq!(shades[2], shades[3], "the base and light fill agree");
    assert_eq!(shades[4], shades[5], "the two dark fill consumers agree");
}

#[rstest]
#[case::orange([0xc2, 0x41, 0x0f])]
#[case::yellow([0xaf, 0xff, 0x00])]
#[case::dark_blue([0x10, 0x10, 0x60])]
#[case::white([255; 3])]
#[case::black([0; 3])]
fn custom_text_reads_on_each_plain_and_accent_tinted_ground(
    restore_accent: RestoreAccent,
    #[case] chosen: [u8; 3],
) {
    let _restore = restore_accent;
    notify_accent(Some(chosen));
    let shades = DrawnValues::windows_accent_shades(false, |dark| paint(chosen, dark), |_| None)
        .expect("a custom palette");
    assert_eq!(shades[0], shades[1], "the two light text consumers agree");
    for (dark, ink) in [(false, shades[1]), (true, shades[6])] {
        for plain in grounds(dark) {
            let tinted = std::array::from_fn(|at| {
                ((u32::from(plain[at]) * 84 + u32::from(chosen[at]) * 16 + 50) / 100) as u8
            });
            for ground in [plain, tinted] {
                assert!(
                    ratio(ink, ground) >= 4.5,
                    "{chosen:?}: {ink:?} on {ground:?}"
                );
            }
        }
    }
}

#[rstest]
#[case::system(false, None)]
#[case::contrast_system(true, None)]
#[case::contrast_override(true, Some([0xc2, 0x41, 0x0f]))]
fn system_and_contrast_keep_each_native_shade_in_its_slot(
    restore_accent: RestoreAccent,
    #[case] contrast: bool,
    #[case] chosen: Option<[u8; 3]>,
) {
    let _restore = restore_accent;
    notify_accent(chosen);
    let native = native_palette();
    assert_eq!(
        DrawnValues::windows_accent_shades(
            contrast,
            |dark| paint([255, 0, 0], dark),
            |step| shade(native, step),
        ),
        Some(native),
    );
}

#[rstest]
fn override_ignores_system_reports_then_resume_uses_the_latest_palette(
    restore_accent: RestoreAccent,
) {
    let _restore = restore_accent;
    let first = native_palette();
    let second = first.map(|rgb| rgb.map(|channel| channel + 7));
    let chosen = [0xc2, 0x41, 0x0f];
    let resolve = |contrast, native| {
        DrawnValues::windows_accent_shades(
            contrast,
            |dark| paint(chosen, dark),
            |step| shade(native, step),
        )
    };
    notify_accent(None);
    assert_eq!(resolve(false, first), Some(first));
    notify_accent(Some(chosen));
    let custom = resolve(false, first).expect("a custom palette");
    assert_ne!(custom, first);
    assert_eq!(resolve(false, second), Some(custom));
    assert_eq!(
        resolve(true, second),
        Some(second),
        "enter a contrast theme"
    );
    assert_eq!(
        resolve(false, second),
        Some(custom),
        "leave a contrast theme"
    );
    notify_accent(None);
    assert_eq!(resolve(false, second), Some(second));
}

#[rstest]
#[case::dark3(-3)]
#[case::dark2(-2)]
#[case::dark1(-1)]
#[case::base(0)]
#[case::light1(1)]
#[case::light2(2)]
#[case::light3(3)]
fn an_incomplete_native_palette_yields_no_override(
    restore_accent: RestoreAccent,
    #[case] missing: i8,
) {
    let _restore = restore_accent;
    let chosen = [0xc2, 0x41, 0x0f];
    let native = native_palette();
    for (contrast, user) in [(false, None), (true, None), (true, Some(chosen))] {
        notify_accent(user);
        assert_eq!(
            DrawnValues::windows_accent_shades(
                contrast,
                |dark| paint(chosen, dark),
                |step| (step != missing).then(|| shade(native, step)).flatten(),
            ),
            None,
            "contrast={contrast}, missing={missing}",
        );
    }
}
