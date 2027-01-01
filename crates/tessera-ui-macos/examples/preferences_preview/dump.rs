// SPDX-License-Identifier: GPL-3.0-or-later
//! `TESSERA_PREVIEW_DUMP=<file>`: one line per view of the window, for the numeric comparison:
//! `depth class x y w h hidden radius font size text iconLoaded foreground fill press enabled
//! textX textWidth textNeed`,
//! the rectangle in points from the top-left corner of the content view. `iconLoaded`
//! is `1` an image view holds an image, `0` it holds none, `-` a view that is not an image view.
//! `press` is `1` for a view that is no control and answers a click (a card, a row). `enabled` is
//! `1` or `0` for a control. The last three tell where AppKit draws the text of a label or a button, how
//! wide, and the width that the whole text needs. A segment of a segmented control is a `SegmentButton` row
//! under the control.

use std::fmt::Write as _;

use objc2::{msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAttributedStringNSStringDrawing, NSBezelStyle,
    NSBox, NSBoxType, NSButton, NSColor, NSColorSpace, NSControl, NSImageView, NSTextAlignment,
    NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSObjectProtocol, NSPoint, NSRect};

pub(super) fn walk(view: &NSView, root: &NSView, depth: usize, out: &mut String) {
    if view.isHidden() {
        return;
    }
    let b = view.bounds();
    let r = view.convertRect_toView(b, Some(root));
    let height = root.bounds().size.height;
    let y = if root.isFlipped() {
        r.origin.y
    } else {
        height - r.origin.y - r.size.height
    };
    let class = view.class().name().to_string_lossy().into_owned();
    let layer_radius: f64 = view.layer().map_or(0.0, |layer| {
        // SAFETY: The layer is a CALayer whose `cornerRadius` returns a CGFloat.
        unsafe { msg_send![&*layer, cornerRadius] }
    });
    let radius = radius_column(
        layer_radius,
        view.downcast_ref::<NSBox>()
            .filter(|surface| surface.boxType() == NSBoxType::Custom)
            .map(NSBox::cornerRadius),
        view.downcast_ref::<NSButton>()
            .is_some_and(NSButton::isBordered),
    );
    let mut font = String::from("-");
    let mut text = String::new();
    let mut foreground = "-".to_owned();
    if let Some(field) = view.downcast_ref::<NSTextField>() {
        foreground = field
            .textColor()
            .map_or_else(|| "-".to_owned(), |color| rgba(&color));
        text = field.stringValue().to_string();
        if let Some(f) = field.font() {
            font = format!("{:.1}/{}", f.pointSize(), f.fontName());
        }
    } else if let Some(button) = view.downcast_ref::<NSButton>() {
        text = button.title().to_string();
    }
    // No image is how AppKit reports a symbol that did not resolve.
    let icon_loaded = icon_load_state(
        view.downcast_ref::<NSImageView>()
            .map(|icon| icon.image().is_some()),
    );
    let button = view.downcast_ref::<NSButton>();
    let is_bordered = button.is_some_and(NSButton::isBordered);
    let bezel_style = button.map(|button| button.bezelStyle());
    let bezel_color = button
        .filter(|_| bezel_style == Some(NSBezelStyle::Push))
        .and_then(NSButton::bezelColor);
    let background_color = view
        .layer()
        .and_then(|layer| layer.backgroundColor())
        .and_then(|color| NSColor::colorWithCGColor(&color))
        .or_else(|| {
            view.downcast_ref::<NSBox>()
                .filter(|surface| {
                    surface.boxType() == NSBoxType::Custom && !surface.isTransparent()
                })
                .map(NSBox::fillColor)
        })
        .or_else(|| {
            (depth == 0)
                .then(|| view.window().map(|window| window.backgroundColor()))
                .flatten()
        });
    let fill = fill_column(
        is_bordered,
        bezel_style,
        bezel_color.as_deref(),
        background_color.as_deref(),
    );
    let control = view.downcast_ref::<NSControl>();
    let press = control.is_none() && view.respondsToSelector(sel!(performClick:));
    let enabled = control.map_or("-", |control| if control.isEnabled() { "1" } else { "0" });
    let _ = writeln!(
        out,
        "{depth}\t{class}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{radius}\t{font}\t{}\t{icon_loaded}\t{foreground}\t{fill}\t{}\t{enabled}\t{}",
        r.origin.x,
        y,
        r.size.width,
        r.size.height,
        u8::from(view.isHidden()),
        text.replace(['\n', '\t'], " "),
        u8::from(press),
        text_extent(view, root),
    );
    if let Some(control) = view.downcast_ref::<objc2_app_kit::NSSegmentedControl>() {
        segments(control, root, depth + 1, out);
    }
    for sub in view.subviews().iter() {
        walk(&sub, root, depth + 1, out);
    }
}

/// The `textX textWidth textNeed` columns. A cell keeps the same room beside its text at any width, so
/// its natural width tells that room. A text that wraps, in a frame with
/// the height of a second line, needs the width it has.
fn text_extent(view: &NSView, root: &NSView) -> String {
    let unmeasured = || "-\t-\t-".to_owned();
    let (cell, title) = if let Some(field) = view.downcast_ref::<NSTextField>() {
        (field.cell(), field.attributedStringValue())
    } else if let Some(button) = view.downcast_ref::<NSButton>() {
        (button.cell(), button.attributedTitle())
    } else {
        return unmeasured();
    };
    let Some(cell) = cell.filter(|_| title.length() > 0) else {
        return unmeasured();
    };
    let line = title.size();
    let whole = line.width;
    let area = cell.titleRectForBounds(view.bounds());
    let pad = if view.downcast_ref::<NSTextField>().is_some() {
        cell.cellSize().width - whole
    } else {
        0.0
    };
    let room = area.size.width - pad;
    let drawn = whole.min(room);
    let lines = cell.wraps() && area.size.height >= 2.0 * line.height;
    let need = if lines { drawn } else { whole };
    let before = match cell.alignment() {
        NSTextAlignment::Center => (room - drawn) / 2.0,
        NSTextAlignment::Right => room - drawn,
        _ => 0.0,
    };
    let start = NSPoint::new(area.origin.x + pad / 2.0 + before, area.origin.y);
    let x = view.convertPoint_toView(start, Some(root)).x;
    format!("{x:.1}\t{drawn:.1}\t{need:.1}")
}

/// One row per segment the control draws: AppKit gives a segment no view of its own.
/// The control exposes no radius for a segment, so that column stays unmeasured.
fn segments(
    control: &objc2_app_kit::NSSegmentedControl,
    root: &NSView,
    depth: usize,
    out: &mut String,
) {
    if !control.respondsToSelector(sel!(tesseraCellAt:)) {
        return;
    }
    for at in 0..control.segmentCount() {
        // SAFETY: the control answers the selector with this type (`peers::segmented`).
        let cell: NSRect = unsafe { msg_send![control, tesseraCellAt: at] };
        let r = control.convertRect_toView(cell, Some(root));
        let y = if root.isFlipped() {
            r.origin.y
        } else {
            root.bounds().size.height - r.origin.y - r.size.height
        };
        let label = control.labelForSegment(at).unwrap_or_default();
        let _ = writeln!(
            out,
            "{depth}\tSegmentButton\t{:.1}\t{y:.1}\t{:.1}\t{:.1}\t0\t-\t-\t{label}\t-\t-\t-\t0\t{}",
            r.origin.x,
            r.size.width,
            r.size.height,
            u8::from(control.isEnabled() && control.isEnabledForSegment(at)),
        );
    }
}

fn rgba(color: &NSColor) -> String {
    let Some(color) = color.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()) else {
        return "-".to_owned();
    };
    format!(
        "{:.0},{:.0},{:.0},{:.0}",
        color.redComponent() * 255.0,
        color.greenComponent() * 255.0,
        color.blueComponent() * 255.0,
        color.alphaComponent() * 255.0
    )
}

/// The dump's fill column reports only a bezel color that the button paints.
pub(super) fn fill_column(
    is_bordered: bool,
    bezel_style: Option<NSBezelStyle>,
    bezel_color: Option<&NSColor>,
    background_color: Option<&NSColor>,
) -> String {
    let painted_bezel = if is_bordered && bezel_style == Some(NSBezelStyle::Push) {
        bezel_color
    } else {
        None
    };
    painted_bezel
        .or(background_color)
        .map_or_else(|| "-".to_owned(), rgba)
}

/// The radius column: the layer's own, else the one a custom box draws. AppKit draws a system
/// bezel without telling its radius, so that one is `-`, not square.
fn radius_column(layer: f64, custom_box: Option<f64>, system_bezel: bool) -> String {
    if layer == 0.0 && system_bezel {
        return "-".to_owned();
    }
    format!("{:.1}", layer.max(custom_box.unwrap_or(0.0)))
}

/// The `iconLoaded` column: the numeric comparison parses `1` and `0` only, and `-` marks a
/// view the column does not describe.
fn icon_load_state(image_present: Option<bool>) -> &'static str {
    match image_present {
        Some(true) => "1",
        Some(false) => "0",
        None => "-",
    }
}

#[cfg(test)]
mod tests {
    use super::{icon_load_state, radius_column};

    /// An image view reports its load state as `1` or `0`, every other view as `-`.
    #[test]
    fn the_icon_column_carries_the_load_state_the_comparison_parses() {
        assert_eq!(icon_load_state(Some(true)), "1");
        assert_eq!(icon_load_state(Some(false)), "0");
        assert_eq!(icon_load_state(None), "-");
    }

    /// A custom box reports the corners it draws, a system bezel reports no measurement.
    #[test]
    fn the_radius_column_tells_a_square_view_from_an_unmeasured_bezel() {
        assert_eq!(radius_column(6.0, None, true), "6.0");
        assert_eq!(radius_column(0.0, Some(9.4), false), "9.4");
        assert_eq!(radius_column(0.0, None, true), "-");
        assert_eq!(radius_column(0.0, None, false), "0.0");
    }
}
/// The content dump plus the window's titlebar accessories, in the same
/// content-origin coordinates (accessories map to positive y 0-40,
/// overlapping the top header). Appended at depth 1 so existing content rows
/// keep their depths and parents; read-only, the window keeps its root,
/// order and sizes.
pub fn write_window(
    window: &NSWindow,
    root: &NSView,
    path: &std::path::Path,
) -> Result<(), String> {
    let mut out = String::new();
    #[allow(deprecated)]
    let previous = NSAppearance::currentAppearance();
    // SAFETY: The preview runs on the AppKit main thread and restores its drawing appearance.
    #[allow(deprecated)]
    unsafe {
        NSAppearance::setCurrentAppearance(Some(&root.effectiveAppearance()));
    }
    walk(root, root, 0, &mut out);
    for accessory in window.titlebarAccessoryViewControllers() {
        let view = accessory.view();
        view.layoutSubtreeIfNeeded();
        walk(&view, root, 1, &mut out);
    }
    // SAFETY: Still on the AppKit main thread; this puts the caller's appearance back.
    #[allow(deprecated)]
    unsafe {
        NSAppearance::setCurrentAppearance(previous.as_deref());
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}
