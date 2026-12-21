// SPDX-License-Identifier: GPL-3.0-or-later
//! `TESSERA_PREVIEW_DUMP=<file>`: one line per view of the window, for the numeric comparison:
//! `depth class x y w h hidden radius font size text`, the rectangle in
//! points from the top-left corner of the content view.

use std::fmt::Write as _;

use objc2::msg_send;
use objc2_app_kit::{NSButton, NSTextField, NSView, NSWindow};

fn walk(view: &NSView, root: &NSView, depth: usize, out: &mut String) {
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
    let radius = view.layer().map_or(0.0, |layer| {
        // SAFETY: The layer is a CALayer whose `cornerRadius` returns a CGFloat.
        unsafe { msg_send![&*layer, cornerRadius] }
    });
    let mut font = String::from("-");
    let mut text = String::new();
    if let Some(field) = view.downcast_ref::<NSTextField>() {
        text = field.stringValue().to_string();
        if let Some(f) = field.font() {
            font = format!("{:.1}/{}", f.pointSize(), f.fontName());
        }
    } else if let Some(button) = view.downcast_ref::<NSButton>() {
        text = button.title().to_string();
    }
    let _ = writeln!(
        out,
        "{depth}\t{class}\t{:.1}\t{:.1}\t{:.1}\t{:.1}\t{}\t{radius:.1}\t{font}\t{}",
        r.origin.x,
        y,
        r.size.width,
        r.size.height,
        u8::from(view.isHidden()),
        text.replace(['\n', '\t'], " ")
    );
    for sub in view.subviews().iter() {
        walk(&sub, root, depth + 1, out);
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
    walk(root, root, 0, &mut out);
    for accessory in window.titlebarAccessoryViewControllers() {
        let view = accessory.view();
        view.layoutSubtreeIfNeeded();
        walk(&view, root, 1, &mut out);
    }
    std::fs::write(path, out).map_err(|e| e.to_string())
}
