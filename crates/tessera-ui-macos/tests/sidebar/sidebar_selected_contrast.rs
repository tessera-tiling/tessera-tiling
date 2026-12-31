// SPDX-License-Identifier: GPL-3.0-or-later
//! The name of the selected page reads on the row that macOS paints, light and dark, with the
//! default colour and with an accent, in a list with and without the keyboard. The row is painted
//! into a bitmap; the window is never ordered in.
//!
//! Red when the painted text is under 4.5:1 on the painted row, or when the row is not painted as
//! selected.

use std::rc::Rc;

use block2::StackBlock;
use objc2::MainThreadMarker;
use objc2_app_kit::{
    NSAppearanceCustomization, NSBitmapImageRep, NSColorSpace, NSTableView, NSView,
};
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::wcag::{AA_NORMAL_TEXT_RATIO, contrast_ratio};
use tessera_ui_macos::MacHarness;

use crate::common::{channels, find_text, mac_model, with_system_accents};

fn painted(view: &NSView) -> objc2::rc::Retained<NSBitmapImageRep> {
    let bounds = view.bounds();
    let bitmap = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("a bitmap for the row");
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    bitmap
}

/// The opaque sRGB colour at the pixel, 0 to 255.
fn pixel(bitmap: &NSBitmapImageRep, x: isize, y: isize) -> Option<[f64; 3]> {
    let pixel = bitmap
        .colorAtX_y(x, y)?
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())?;
    (pixel.alphaComponent() > 0.99).then(|| channels(&pixel).map(f64::from))
}

fn check(harness: &MacHarness, case: &str, emphasized: bool) {
    let table = harness
        .sidebar_table()
        .and_then(|table| table.downcast::<NSTableView>().ok())
        .expect("the list of pages");
    let row_of = |page| {
        let index = harness.sidebar_row(page).expect("the page has a row") as isize;
        let row = table
            .rowViewAtRow_makeIfNecessary(index, true)
            .expect("the row of the page");
        row.setEmphasized(emphasized);
        row.layoutSubtreeIfNeeded();
        row
    };
    let row = row_of(SectionId::Shortcuts);
    assert!(row.isSelected(), "{case}: the open page is not selected");
    let bitmap = painted(&row);
    let (wide, high) = (bitmap.pixelsWide(), bitmap.pixelsHigh());
    // Free of text: near the end of the row, at half its height.
    let at = (wide - wide / 10, high / 2);
    let ground =
        pixel(&bitmap, at.0, at.1).unwrap_or_else(|| panic!("{case}: the row has no ground"));
    let other = painted(&row_of(SectionId::Application));
    assert_ne!(
        pixel(&other, at.0, at.1),
        Some(ground),
        "{case}: the selected row looks like any other"
    );

    let name = find_text(&row, "Shortcuts").expect("the name of the page");
    let place = row.convertRect_fromView(name.bounds(), Some(&name));
    let scale = wide as f64 / row.bounds().size.width;
    let column = |x: f64| (x * scale) as isize;
    let ratio = (column(place.min().x)..column(place.max().x).min(wide))
        .flat_map(|x| (0..high).map(move |y| (x, y)))
        .filter_map(|(x, y)| pixel(&bitmap, x, y))
        .map(|ink| contrast_ratio(ink, ground))
        .fold(1.0, f64::max);
    println!("{case}: {ratio:.2}:1");
    assert!(
        ratio >= AA_NORMAL_TEXT_RATIO,
        "{case}: the name reads at {ratio:.2}:1 on the selected row"
    );
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    with_system_accents(mtm, |accent| {
        let harness = MacHarness::build_offscreen(
            Rc::new(|| mac_model(&Localizer::with_locale("en"))),
            WindowSpec::PREFERENCES.width(),
            SectionId::Shortcuts,
        );
        let window = harness.window().expect("the window is built");
        assert!(!window.isVisible(), "the window was ordered in");
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let appearance = content.effectiveAppearance();
        for emphasized in [false, true] {
            let case = format!(
                "{}, accent {accent:?}, keyboard {emphasized}",
                appearance.name()
            );
            appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                check(&harness, &case, emphasized);
            }));
        }
    });
}
