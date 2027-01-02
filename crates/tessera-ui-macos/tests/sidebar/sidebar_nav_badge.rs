// SPDX-License-Identifier: GPL-3.0-or-later
//! The AppKit shortcut conflict pill, rendered without ordering a Preferences window.

use std::rc::Rc;

use block2::StackBlock;
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua,
    NSAppearanceNameDarkAqua, NSBox, NSColor, NSColorSpace, NSStackView, NSTableCellView,
};
use objc2_foundation::NSPoint;
use tessera_i18n::Localizer;
use tessera_ui::preferences::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::shell::section_badges;
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::{ColorSpec, Spacing};
use tessera_ui::{Design, ShortcutCollisionRow};
use tessera_ui_macos::{MacHarness, peers::spec_color};
use tessera_ui_tables::macos::AppKitTable;
use tessera_ui_test_support::conformance::{BadgeDrawn, assert_badge_is_core};
use tessera_ui_test_support::{assert_eq, test_support::DRAWN_PROBE};

use crate::common::{find_text, first_of, mac_model};

fn conflicted(values: DrawnValues) -> PreferencesModel {
    let mut model = mac_model(&Localizer::with_locale("en"));
    let command = "swap-screen-cw";
    model.shortcuts.collisions = vec![ShortcutCollisionRow {
        command: command.to_owned(),
        accelerator: model.shortcuts.command_accelerators[command].clone(),
        owner: "Other".to_owned(),
    }];
    model.drawn = values;
    model
}

fn rgba(color: &NSColor) -> [u8; 4] {
    let color = color
        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
        .expect("an sRGB colour");
    [
        color.redComponent(),
        color.greenComponent(),
        color.blueComponent(),
        color.alphaComponent(),
    ]
    .map(|channel| (channel * 255.0).round() as u8)
}

fn rgb(color: &NSColor) -> [u8; 3] {
    let [r, g, b, _] = rgba(color);
    [r, g, b]
}

fn check_row(
    harness: &MacHarness,
    values: &DrawnValues,
    spoken: &str,
    dark: bool,
    selected: bool,
    emphasized: bool,
) {
    let table = harness
        .sidebar_table()
        .expect("sidebar")
        .downcast::<objc2_app_kit::NSTableView>()
        .expect("source list");
    let index = harness
        .sidebar_row(SectionId::Shortcuts)
        .expect("shortcut row") as isize;
    let cell = table
        .viewAtColumn_row_makeIfNecessary(0, index, true)
        .expect("shortcut cell")
        .downcast::<NSTableCellView>()
        .expect("table cell");
    let row = table
        .rowViewAtRow_makeIfNecessary(index, false)
        .expect("shortcut row view");
    assert_eq!(row.isSelected(), selected);
    row.setEmphasized(emphasized);
    row.layoutSubtreeIfNeeded();
    cell.layoutSubtreeIfNeeded();

    let name = find_text(&cell, "Shortcuts").expect("row title");
    let label = name
        .accessibilityLabel()
        .expect("spoken row title")
        .to_string();
    assert_eq!(label, format!("Shortcuts \u{2014} {spoken}"));
    let pill = first_of::<NSStackView>(&cell).expect("error pill");
    let surface = first_of::<NSBox>(&pill).expect("pill fill");
    let text = find_text(&pill, "! 1").expect("painted error sign and count");
    assert!(
        !text.isAccessibilityElement(),
        "the row speaks the count, not the sign"
    );
    let fill = rgb(&surface.fillColor());
    let ink = rgb(&text.textColor().expect("badge ink"));
    let (want_fill, want_ink) = values.nav_badge.colors(Level::Failure, dark);
    assert_eq!(
        fill, want_fill,
        "the AppKit error fill follows the core, dark={dark}"
    );
    assert_eq!(
        ink, want_ink,
        "the AppKit error ink follows the core, dark={dark}"
    );
    assert_eq!(rgba(&surface.fillColor())[3], 255, "the fill is opaque");

    let shape = values.nav_badge.pill;
    let frame = pill.frame();
    let text_frame = text.alignmentRectForFrame(text.frame());
    let radius = f64::from(shape.radius).min(surface.frame().size.height / 2.0);
    assert!(
        (surface.cornerRadius() - radius).abs() <= 0.5,
        "pill radius"
    );
    assert!(
        (text_frame.origin.x - f64::from(shape.padding_inline)).abs() <= 0.5,
        "inline padding"
    );
    assert!(
        (frame.size.height - text_frame.size.height - 2.0 * f64::from(shape.padding_block)).abs()
            <= 1.0,
        "block padding"
    );
    let inset = f64::from(AppKitTable.spacing(Spacing::HeadingIndent));
    assert!(
        (cell.bounds().size.width - frame.origin.x - frame.size.width - inset).abs() <= 0.5,
        "badge ends the row"
    );
    assert!(
        name.frame().origin.x + name.frame().size.width <= frame.origin.x,
        "row title does not overlap badge"
    );

    let outline = cell
        .subviews()
        .iter()
        .filter_map(|view| view.downcast::<NSBox>().ok())
        .next()
        .expect("failure outline");
    assert_eq!(
        !outline.isHidden(),
        selected,
        "only selected rows show an outline"
    );
    if selected {
        let actual_color = rgba(&outline.fillColor());
        let role = values.badge_outline_ink(emphasized);
        assert_eq!(
            actual_color,
            rgba(&spec_color(ColorSpec::role(role))),
            "painted outline uses the selected row text role"
        );
        assert_badge_is_core(
            values,
            dark,
            spoken,
            &BadgeDrawn {
                fill,
                ink,
                outline: Some((
                    ((outline.frame().size.width - frame.size.width) / 2.0).round() as u32,
                    role,
                )),
                spoken: label
                    .strip_prefix("Shortcuts \u{2014} ")
                    .expect("badge description")
                    .to_owned(),
                emphasized: row.isEmphasized(),
            },
        );
    }

    let bounds = row.bounds();
    let bitmap = row
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("row bitmap");
    let pixel_at = |point, view: &objc2_app_kit::NSView| {
        let at = row.convertPoint_fromView(point, Some(view));
        let x = (at.x * bitmap.pixelsWide() as f64 / bounds.size.width).floor() as isize;
        let y = if row.isFlipped() {
            at.y
        } else {
            bounds.size.height - at.y
        };
        let y = (y * bitmap.pixelsHigh() as f64 / bounds.size.height).floor() as isize;
        bitmap.colorAtX_y(x, y).expect("a pixel of the badge")
    };
    row.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    let fill_pixel = pixel_at(
        NSPoint::new(
            f64::from(shape.padding_inline) / 2.0,
            frame.size.height / 2.0,
        ),
        &pill,
    );
    let [r, g, b] = want_fill.map(|channel| f64::from(channel) / 255.0);
    let expected = NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
        .colorUsingColorSpace(&bitmap.colorSpace())
        .expect("the core fill in the bitmap's colour space");
    assert!(
        fill_pixel.alphaComponent() > 0.99,
        "the painted fill is opaque"
    );
    let got = crate::common::channels(&fill_pixel);
    let want = crate::common::channels(&expected);
    assert!(
        got.into_iter()
            .zip(want)
            .all(|(got, want)| (got - want).abs() <= crate::common::PIXEL_TOLERANCE),
        "painted fill {got:?}, expected {want:?}, dark={dark}, selected={selected}, emphasized={emphasized}"
    );

    if selected {
        let width = (outline.bounds().size.height - frame.size.height) / 2.0;
        let edge = NSPoint::new(outline.bounds().size.width / 2.0, width / 2.0);
        let painted = pixel_at(edge, &outline);
        outline.setAlphaValue(0.0);
        row.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let behind = pixel_at(edge, &outline);
        outline.setAlphaValue(1.0);
        assert_ne!(
            rgba(&painted),
            rgba(&behind),
            "the outline paints outside the pill, dark={dark}, emphasized={emphasized}"
        );
    }
}

pub fn run() {
    let values = DrawnValues::for_design(Design::MacOs);
    let probe = DrawnValues {
        nav_badge: tessera_ui::toolkit::drawn::NavBadgeValues {
            pill: tessera_ui::toolkit::drawn::TagValues {
                padding_inline: values.nav_badge.pill.padding_inline + 2,
                radius: 3,
                ..values.nav_badge.pill
            },
            failure_fill: DRAWN_PROBE.nav_badge.failure_fill,
            ..values.nav_badge
        },
        sidebar_selection: tessera_ui::toolkit::drawn::SidebarSelectionValues {
            text: DRAWN_PROBE.sidebar_selection.text,
            ..values.sidebar_selection
        },
        ..values
    };
    let localizer = Localizer::with_locale("en");
    let spoken = section_badges(&conflicted(values))[&SectionId::Shortcuts]
        .spoken
        .resolve(&localizer);
    // SAFETY: these are AppKit's static appearance names.
    let themes = unsafe {
        [
            (NSAppearanceNameAqua, false),
            (NSAppearanceNameDarkAqua, true),
        ]
    };
    for values in [probe, values] {
        for (section, selected) in [
            (SectionId::Application, false),
            (SectionId::Shortcuts, true),
        ] {
            let harness = MacHarness::build_offscreen(
                Rc::new(move || conflicted(values)),
                WindowSpec::PREFERENCES.width(),
                section,
            );
            let window = harness.window().expect("wide preferences");
            assert!(!window.isVisible() && !window.isKeyWindow());
            for (theme, dark) in themes {
                let appearance = NSAppearance::appearanceNamed(theme).expect("system appearance");
                window.setAppearance(Some(&appearance));
                window
                    .contentView()
                    .expect("window content")
                    .layoutSubtreeIfNeeded();
                appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                    check_row(&harness, &values, &spoken, dark, selected, false);
                    if selected {
                        check_row(&harness, &values, &spoken, dark, selected, true);
                    }
                }));
            }
        }
    }
    let narrow = MacHarness::build_offscreen(
        Rc::new(move || conflicted(values)),
        crate::narrow_form::TIGHT,
        SectionId::Shortcuts,
    );
    let window = narrow.window().expect("compact preferences");
    assert!(!window.isVisible() && !window.isKeyWindow());
    assert!(
        narrow.sidebar_table().expect("sidebar").window().is_none(),
        "the compact window does not mount the sidebar or its badge"
    );
    assert!(
        narrow.picker_items().iter().any(|item| item == "Shortcuts"),
        "the compact picker still offers Shortcuts"
    );
}
