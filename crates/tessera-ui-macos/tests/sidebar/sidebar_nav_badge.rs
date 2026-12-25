// SPDX-License-Identifier: GPL-3.0-or-later
//! The conflict count on the Shortcuts row of the sidebar is the core's `.nav-badge.warn`: a
//! pill at the end of the row, as round, as padded and as filled as `DrawnValues::nav_badge`
//! declares, in the error colour, with the outline the core names. The row's name stays the
//! page's name, and its accessible name still carries the count.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session
//! with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::{first_of, grant, mac_model, spin};

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message, msg_send};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBitmapImageRep, NSBox,
        NSColor, NSColorSpace, NSStackView, NSTableCellView, NSTableRowView, NSTableView,
        NSTextField, NSUserInterfaceItemIdentification, NSView,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::provider::Design;
    use tessera_ui::toolkit::component::Level;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::layout::TranslationTable;
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, ShortcutCollisionRow};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_tables::macos::AppKitTable;
    use tessera_ui_test_support::conformance::{BadgeDrawn, assert_badge_is_core};

    fn table(view: &NSView) -> Option<Retained<NSTableView>> {
        if let Some(table) = view.downcast_ref::<NSTableView>() {
            return Some(table.retain());
        }
        view.subviews().iter().find_map(|child| table(&child))
    }

    fn rgba(color: &NSColor) -> [f64; 4] {
        let color = color
            .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
            .expect("an sRGB colour");
        let (mut r, mut g, mut b, mut a) = (0.0, 0.0, 0.0, 0.0);
        // SAFETY: four valid out-pointers.
        unsafe { color.getRed_green_blue_alpha(&mut r, &mut g, &mut b, &mut a) };
        [r, g, b, a]
    }

    /// A Mac session with one shortcut another application holds.
    fn conflicted() -> PreferencesModel {
        let mut model = mac_model(&Localizer::with_locale("en"));
        let command = "swap-screen-cw";
        let accelerator = model
            .shortcuts
            .command_accelerators
            .get(command)
            .cloned()
            .expect("the command has a default shortcut");
        model.shortcuts.collisions = vec![ShortcutCollisionRow {
            command: command.to_owned(),
            accelerator,
            owner: "Other".to_owned(),
        }];
        model
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let adapter = AppKitRuntimeAdapter::new();
        grant(&adapter);
        adapter.configure_preferences(
            conflicted(),
            Rc::new(conflicted),
            Rc::new(|| OpenWindows::Unsupported),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        // The bug shows on the selected row, so the badged row is the one showing.
        adapter.activate_action(&preferences_page_action(SectionId::Shortcuts));
        let failures = adapter.take_failures();
        assert!(failures.is_empty(), "the window did not open: {failures:?}");
        let window = app
            .windows()
            .into_iter()
            .find(|window| window.isVisible())
            .expect("the preferences window is on screen");
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        for _ in 0..6 {
            spin();
        }
        let content = window.contentView().expect("the window has content");
        content.layoutSubtreeIfNeeded();
        let table = table(&content).expect("the window has a sidebar table");
        let (selected, cell) = (0..table.numberOfRows())
            .filter_map(|row| {
                table
                    .viewAtColumn_row_makeIfNecessary(0, row, true)
                    .map(|view| (row, view))
            })
            .filter_map(|(row, view)| {
                view.downcast::<NSTableCellView>()
                    .ok()
                    .map(|cell| (row, cell))
            })
            .find(|(_, cell)| first_of::<NSStackView>(cell).is_some())
            .expect("one sidebar row carries a badge");
        assert_eq!(
            table.selectedRow(),
            selected,
            "the badged Shortcuts row is the selected one"
        );
        cell.layoutSubtreeIfNeeded();
        // SAFETY: a plain property getter of a cell view on the main thread.
        let name = unsafe { cell.textField() }.expect("the row has its name");
        assert_eq!(
            name.stringValue().to_string(),
            "Shortcuts",
            "the badged row is Shortcuts, its name without the count"
        );
        let label = name
            .accessibilityLabel()
            .map(|label| label.to_string())
            .unwrap_or_default();
        assert!(
            label.contains('1'),
            "the row's accessible name carries the count: {label:?}"
        );

        let drawn = DrawnValues::for_design(Design::MacOs).nav_badge;
        let pill = first_of::<NSStackView>(&cell).expect("the badge pill");
        let surface = first_of::<NSBox>(&pill).expect("the pill's surface");
        let text = crate::common::find_text(&pill, "! 1").expect("the badge shows the count");
        // The box draws the radius the core asks for, within what the box can show: a radius
        // wider than half the box's height leaves the rounded path empty and the fill unpainted.
        let height = surface.frame().size.height;
        let declared = f64::from(drawn.pill.radius);
        let rounded = surface.cornerRadius();
        assert!(
            rounded <= height / 2.0,
            "the pill rounds {rounded} pt on a {height} pt tall surface, no wider than half its height"
        );
        assert!(
            (rounded - declared.min(height / 2.0)).abs() <= 0.5,
            "the pill rounds {rounded} pt, of the {declared} pt the core asks for on a {height} pt tall surface"
        );
        assert_eq!(
            surface.borderWidth(),
            0.0,
            "the pill has no border of its own"
        );
        let outline = cell
            .subviews()
            .iter()
            .find(|view| {
                view.identifier()
                    .is_some_and(|id| id.to_string() == "TesseraBadgeOutline")
            })
            .and_then(|view| view.downcast::<NSBox>().ok())
            .expect("the badge of a failure has an outline");
        assert!(!outline.isHidden(), "the selected row shows the outline");
        assert_eq!(
            Some(outline.borderWidth() as u32),
            drawn.outline(Level::Failure)
        );
        // The shared check. Not run: it needs the visible window.
        let values = DrawnValues::for_design(Design::MacOs);
        // SAFETY: a plain property getter of a view on the main thread.
        let emphasized = unsafe { cell.superview() }
            .and_then(|row| row.downcast::<NSTableRowView>().ok())
            .is_some_and(|row| row.isEmphasized());
        let bytes = |color: &NSColor| {
            let [r, g, b, _] = rgba(color);
            [r, g, b].map(|c| (c * 255.0).round() as u8)
        };
        let fill = bytes(&surface.fillColor());
        let dark = drawn.colors(Level::Failure, true).0 == fill;
        let ink = first_of::<NSTextField>(&pill)
            .and_then(|label| label.textColor())
            .map(|color| bytes(&color))
            .expect("the pill has its ink");
        let own = if emphasized {
            NSColor::alternateSelectedControlTextColor()
        } else {
            NSColor::labelColor()
        };
        let role = if bytes(&outline.borderColor()) == bytes(&own) {
            values.badge_outline_ink(emphasized)
        } else {
            tessera_ui::toolkit::names::Color::Danger
        };
        let localizer = Localizer::with_locale("en");
        let spoken = tessera_ui::preferences::pages::shell::section_badges(&conflicted())
            [&SectionId::Shortcuts]
            .spoken
            .resolve(&localizer);
        assert_badge_is_core(
            &values,
            dark,
            &spoken,
            &BadgeDrawn {
                fill,
                ink,
                outline: Some((outline.borderWidth() as u32, role)),
                spoken: label
                    .rsplit(" \u{2014} ")
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
                emphasized,
            },
        );
        let (frame, text) = (pill.frame(), text.alignmentRectForFrame(text.frame()));
        let inline = text.origin.x;
        let block = frame.size.height - text.size.height;
        assert!(
            (inline - f64::from(drawn.pill.padding_inline)).abs() <= 0.5,
            "inline padding {inline}, the core declares {}",
            drawn.pill.padding_inline
        );
        assert!(
            (block - 2.0 * f64::from(drawn.pill.padding_block)).abs() <= 1.0,
            "block padding {block} in all, the core declares {} on each side",
            drawn.pill.padding_block
        );
        let fill = rgba(&surface.fillColor());
        assert!([false, true].into_iter().any(|dark| {
            let expected = drawn.colors(Level::Failure, dark).0;
            fill.iter()
                .zip(expected)
                .all(|(got, want)| (got - f64::from(want) / 255.0).abs() < 0.01)
        }));
        assert!((fill[3] - 1.0).abs() < 0.01);
        let trailing = cell.bounds().size.width - (frame.origin.x + frame.size.width);
        let inset = f64::from(AppKitTable.spacing(Spacing::HeadingIndent));
        assert!(
            (trailing - inset).abs() <= 0.5,
            "the badge ends the row: {trailing} pt from its end, the row's inset is {inset}"
        );
        assert!(
            name.frame().origin.x + name.frame().size.width <= frame.origin.x,
            "the name stays left of the badge"
        );
        // The painted surface, not the configured one: a point of the pill outside the
        // numeral must differ from what the selected row paints behind it.
        let bounds = cell.bounds();
        let render = || {
            let bitmap = cell
                .bitmapImageRepForCachingDisplayInRect(bounds)
                .expect("a bitmap for the cell");
            cell.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
            bitmap
        };
        let sample =
            |bitmap: &NSBitmapImageRep, w: f64, h: f64, x_pt: f64, y_pt: f64| -> [i32; 3] {
                let x = ((x_pt * bitmap.pixelsWide() as f64 / w).round() as isize)
                    .clamp(0, bitmap.pixelsWide() - 1);
                // The rows of a bitmap run from the top.
                let y = (((h - y_pt) * bitmap.pixelsHigh() as f64 / h).round() as isize)
                    .clamp(0, bitmap.pixelsHigh() - 1);
                let color = bitmap.colorAtX_y(x, y).expect("a pixel of the cell");
                crate::common::channels(&color)
            };
        // Midway through the inline padding, on the pill's middle line: inside the stadium
        // fill, clear of the numeral and of the rounded ends.
        let at = (
            frame.origin.x + text.origin.x - f64::from(drawn.pill.padding_inline) / 2.0,
            frame.origin.y + pill.bounds().size.height / 2.0,
        );
        let painted = sample(&render(), bounds.size.width, bounds.size.height, at.0, at.1);
        // What the selected row paints behind the pill: the same point with the pill hidden.
        pill.setHidden(true);
        cell.layoutSubtreeIfNeeded();
        let behind = sample(&render(), bounds.size.width, bounds.size.height, at.0, at.1);
        pill.setHidden(false);
        let gap = painted
            .iter()
            .zip(behind)
            .map(|(painted, behind)| (painted - behind).abs())
            .max()
            .unwrap_or(0);
        assert!(
            gap > crate::common::PIXEL_TOLERANCE,
            "the pill paints its fill on the selected row: {painted:?} over {behind:?} at \
             {at:?}; surface frame {:?}, hidden {}, alpha {}; fill {fill:?}; cell {bounds:?}, \
             selected row {selected}",
            surface.frame(),
            surface.isHidden(),
            surface.alphaValue(),
        );
        // The emphasized slice: an accessory window never becomes key, so the session cannot
        // composite the emphasized selection the signed Smoke shows. Drive the row's emphasized
        // path directly and render the ROW, selection included: the cell render above never sees
        // the selection at all. The true key-window composite stays with the signed Smoke.
        let row_view = table
            .rowViewAtRow_makeIfNecessary(selected, false)
            .expect("the selected row view")
            .downcast::<NSTableRowView>()
            .expect("a table row view");
        // SAFETY: `setEmphasized:` takes a flag and returns nothing; the row is an
        // AccentRowView, whose override tints the selection exactly as a key window would.
        unsafe {
            let _: () = msg_send![&*row_view, setEmphasized: true];
        }
        row_view.layoutSubtreeIfNeeded();
        let row_bounds = row_view.bounds();
        let origin = cell.frame().origin;
        let row_at = (origin.x + at.0, origin.y + at.1);
        let render_row = || {
            let bitmap = row_view
                .bitmapImageRepForCachingDisplayInRect(row_bounds)
                .expect("a bitmap for the row");
            row_view.cacheDisplayInRect_toBitmapImageRep(row_bounds, &bitmap);
            bitmap
        };
        let row_painted = sample(
            &render_row(),
            row_bounds.size.width,
            row_bounds.size.height,
            row_at.0,
            row_at.1,
        );
        pill.setHidden(true);
        row_view.layoutSubtreeIfNeeded();
        let row_behind = sample(
            &render_row(),
            row_bounds.size.width,
            row_bounds.size.height,
            row_at.0,
            row_at.1,
        );
        pill.setHidden(false);
        let row_gap = row_painted
            .iter()
            .zip(row_behind)
            .map(|(painted, behind)| (painted - behind).abs())
            .max()
            .unwrap_or(0);
        assert!(
            row_gap > crate::common::PIXEL_TOLERANCE,
            "the pill paints over the emphasized selection: {row_painted:?} over \
             {row_behind:?} at {row_at:?} (cell point {at:?}); the true key-window composite \
             stays with the signed Smoke capture"
        );
        window.close();
        for _ in 0..4 {
            spin();
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
