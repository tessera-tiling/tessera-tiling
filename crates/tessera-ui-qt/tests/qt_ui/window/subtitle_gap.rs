// SPDX-License-Identifier: GPL-3.0-or-later
//! The gap under a page's subtitle, measured on the live QML items of the settings pages: it is
//! the head gap the core declares (`Spacing::Head`), the same at the wide window and at 430 px
//! where the subtitle wraps onto more lines.
use crate::support::fixtures::{OpenWindow, Probe};
use tessera_ui::SectionId;

/// What the subtitle of `section` takes at `width`: its line count, and the gap from its foot to
/// the first block of the page.
fn under_the_subtitle(open: &OpenWindow, section: SectionId, width: u32) -> (f64, f64) {
    assert!(
        open.root
            .set_text("preferences", "fixedWidth", &width.to_string())
    );
    crate::support::settle();
    open.show(section);
    crate::support::settle();
    let subtitle = open.item_bounds("page-description");
    assert!(open.root.invoke("collectFrames"));
    let frames: serde_json::Value =
        serde_json::from_str(&open.text("preferences", "frames")).unwrap();
    let foot = subtitle[1] + subtitle[3];
    // The parts of the page under its own node, the first of which stands highest.
    let first = frames
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["id"].as_str().unwrap().contains("/content/page:"))
        .filter(|item| item["id"].as_str().unwrap().matches('/').count() == 4)
        .map(|item| item["y"].as_f64().unwrap())
        .filter(|top| *top >= foot)
        .fold(f64::MAX, f64::min);
    (open.number("page-description", "lineCount"), first - foot)
}

crate::support::qt_tests! {
    /// The gap under the subtitle is `Spacing::Head` at the wide window and at 430 px, where the
    /// subtitle of some pages wraps: a wrapped subtitle does not widen it (it once grew to 25 px).
    fn the_gap_under_the_subtitle_is_the_head_gap_at_wide_and_narrow_widths() {
        let open = OpenWindow::open();
        assert!(open.root.invoke("collectFrames"));
        let table: serde_json::Value =
            serde_json::from_str(&open.text("preferences", "translation")).unwrap();
        let head = table["spacingHead"].as_f64().unwrap();
        let mut wrapped = false;
        for section in [
            SectionId::Application,
            SectionId::Spacing,
            SectionId::Mouse,
        ] {
            for width in [1120, 430] {
                let (lines, gap) = under_the_subtitle(&open, section, width);
                wrapped |= width == 430 && lines > 1.0;
                assert!(
                    (gap - head).abs() <= 1.0,
                    "{section:?} at {width} px: {gap} px under the subtitle ({lines} lines), the head gap is {head}"
                );
            }
        }
        assert!(wrapped, "no subtitle wrapped at 430 px: the test measured nothing narrow");
    }
}
