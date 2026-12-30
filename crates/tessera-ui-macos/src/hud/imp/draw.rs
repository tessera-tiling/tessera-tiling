// SPDX-License-Identifier: GPL-3.0-or-later
//! Drawing the HUD card: realizing its tree, painting its picture and miniature, and laying out and masking its text.

use super::*;
use objc2::AnyThread;
use objc2_app_kit::{
    NSAttributedStringNSStringDrawing, NSBitmapImageRep, NSDeviceRGBColorSpace, NSImageScaling,
    NSMutableParagraphStyle, NSParagraphStyleAttributeName, NSUserInterfaceItemIdentification,
};
use objc2_foundation::NSMutableAttributedString;

pub(super) fn realize(
    realizer: &mut Realizer<AppKitFactory>,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
    mtm: MainThreadMarker,
) {
    realizer
        .realize(tree, drawn, localizer, Placement::Containers)
        .expect("a container places every node of the HUD tree");
    paint(realizer.factory(), tree, drawn, localizer, mtm);
}

/// Applies the HUD card's text styling and status sign.
pub(super) fn paint(
    factory: &AppKitFactory,
    tree: &Tree,
    drawn: &DrawnValues,
    localizer: &Localizer,
    mtm: MainThreadMarker,
) {
    let Some(parts) = HudParts::of(tree) else {
        return;
    };
    let resolved = tessera_ui::toolkit::realize::resolve_tree(
        tree,
        drawn,
        localizer,
        Placement::Containers,
        false,
    )
    .expect("the HUD tree resolves");
    for line in std::iter::once(parts.title).chain(parts.detail) {
        let (Some(style), Some(view)) = (line.drawn_text, factory.view_of(&line.id)) else {
            continue;
        };
        if let Some(label) = view.downcast_ref::<NSTextField>() {
            let text = drawn.text(style);
            label.setFont(Some(&weighted_font(
                f64::from(text.size),
                text.weight.css().into(),
            )));
            label.setTextColor(Some(&thumbnail::color(text.color)));
            if line.id == parts.title.id {
                show_sign(
                    label,
                    parts.sign(),
                    resolved.iter().find(|node| node.id == line.id),
                    &drawn.hud,
                    mtm,
                );
            }
        }
    }
}

fn fix_size(view: &NSView, side: u32) {
    view.setTranslatesAutoresizingMaskIntoConstraints(false);
    for anchor in [view.widthAnchor(), view.heightAnchor()] {
        anchor
            .constraintEqualToConstant(f64::from(side))
            .setActive(true);
    }
}

/// Puts the square `image` into `parent`, `(x, y)` from the top left corner of `of`.
fn pin_over(image: &NSImageView, parent: &NSView, of: &NSView, (x, y): (f64, f64), side: u32) {
    image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
    parent.addSubview(image);
    fix_size(image, side);
    image
        .leftAnchor()
        .constraintEqualToAnchor_constant(&of.leftAnchor(), x)
        .setActive(true);
    image
        .topAnchor()
        .constraintEqualToAnchor_constant(&of.topAnchor(), y)
        .setActive(true);
}

/// Draws the sign of `level` before the first word of the title: a shape for each level, so the
/// colour is not the only cue. The text itself stays as it is; only its first line moves aside.
fn show_sign(
    title: &NSTextField,
    level: Option<Level>,
    node: Option<&ResolvedNode>,
    card: &HudCard,
    mtm: MainThreadMarker,
) {
    for old in title.subviews().iter() {
        if old.downcast_ref::<NSImageView>().is_some() {
            old.removeFromSuperview();
        }
    }
    let Some(level) = level else { return };
    let (card, side) = (*card, f64::from(card.sign));
    let sign = picture(mtm);
    sign.setImage(
        node.and_then(|node| crate::peers::symbol::image(node, &sign))
            .as_deref(),
    );
    sign.setIdentifier(Some(&NSString::from_str(&format!("{level:?}"))));
    let line = title.font().map_or(side, |font| {
        font.ascender() - font.descender() + font.leading()
    });
    pin_over(&sign, title, title, (0.0, card.sign_top(line)), card.sign);

    let shown = NSMutableAttributedString::initWithAttributedString(
        NSMutableAttributedString::alloc(),
        &title.attributedStringValue(),
    );
    let aside = NSMutableParagraphStyle::new();
    aside.setFirstLineHeadIndent(f64::from(card.sign + card.sign_gap));
    let whole = NSRange::new(0, shown.length());
    // SAFETY: the attribute takes an `NSParagraphStyle`; the range is the whole string.
    unsafe {
        shown.addAttribute_value_range(NSParagraphStyleAttributeName, &aside, whole);
    }
    title.setAttributedStringValue(&shown);
}

/// The decorative picture the thumbnail of the card is drawn on; it keeps its size under
/// pressure.
pub(super) fn picture(mtm: MainThreadMarker) -> Retained<NSImageView> {
    let picture = NSImageView::new(mtm);
    decorative(&picture);
    for orientation in [
        NSLayoutConstraintOrientation::Horizontal,
        NSLayoutConstraintOrientation::Vertical,
    ] {
        picture.setContentCompressionResistancePriority_forOrientation(1000.0, orientation);
    }
    picture
}

/// Converts one prepared straight-alpha frame into a retained native bitmap.
pub(super) fn prepared_image(
    frame: tessera_ui::thumbnail::Thumbnail,
    scale: f64,
) -> Option<Retained<NSImage>> {
    let width = isize::try_from(frame.width).ok()?;
    let height = isize::try_from(frame.height).ok()?;
    // SAFETY: null planes request an AppKit-owned RGBA buffer; the color space is an immutable AppKit constant.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(), std::ptr::null_mut(), width, height, 8, 4, true, false, NSDeviceRGBColorSpace, 0, 0,
        )
    }?;
    let stride = usize::try_from(bitmap.bytesPerRow()).ok()?;
    let byte_count = stride.checked_mul(frame.height)?;
    let destination = bitmap.bitmapData();
    if destination.is_null() {
        return None;
    }
    // SAFETY: AppKit owns at least bytesPerRow * height writable bytes for the lifetime of bitmap.
    let rows = unsafe { std::slice::from_raw_parts_mut(destination, byte_count) };
    for (source, target) in frame
        .rgba
        .chunks_exact(frame.width * 4)
        .zip(rows.chunks_exact_mut(stride))
    {
        for (pixel, out) in source
            .as_chunks::<4>()
            .0
            .iter()
            .zip(target.as_chunks_mut::<4>().0.iter_mut())
        {
            let alpha = u16::from(pixel[3]);
            out[0] = ((u16::from(pixel[0]) * alpha + 127) / 255) as u8;
            out[1] = ((u16::from(pixel[1]) * alpha + 127) / 255) as u8;
            out[2] = ((u16::from(pixel[2]) * alpha + 127) / 255) as u8;
            out[3] = pixel[3];
        }
    }
    let logical = NSSize::new(width as f64 / scale, height as f64 / scale);
    bitmap.setSize(logical);
    let image = NSImage::initWithSize(NSImage::alloc(), logical);
    image.addRepresentation(&bitmap);
    Some(image)
}

pub(super) fn comparison_view(
    factory: &AppKitFactory,
    node: &tessera_ui::toolkit::component::TreeNode,
) -> Option<Retained<NSImageView>> {
    let view = factory.view_of(&node.id)?;
    let holder = view.downcast_ref::<NSStackView>()?;
    holder
        .arrangedSubviews()
        .iter()
        .find_map(|view| view.downcast::<NSImageView>().ok())
}

/// Bounds the wrapping text of `view` at `width` points; zero leaves it unbounded.
pub(super) fn wrap_text_at(view: &NSView, width: f64) {
    for child in view.subviews().iter() {
        if let Some(label) = child.downcast_ref::<NSTextField>() {
            label.setPreferredMaxLayoutWidth(width);
        }
        wrap_text_at(&child, width);
    }
}

const SIGNED_TITLE: &str = "tessera-signed-title";

/// Sizes the title beside a sign: AppKit leaves the first-line indent out of a label's own
/// size, so the label would be too narrow and lose the last words.
pub(super) fn size_signed_title(view: &NSView, indent: f64, room: f64) {
    for child in view.subviews().iter() {
        let Some(label) = child.downcast_ref::<NSTextField>() else {
            size_signed_title(&child, indent, room);
            continue;
        };
        // A reused label drops the size of the notice before.
        for old in label.constraints().iter() {
            if old
                .identifier()
                .is_some_and(|id| id.to_string() == SIGNED_TITLE)
            {
                old.setActive(false);
            }
        }
        let signed = label
            .subviews()
            .iter()
            .any(|sign| sign.downcast_ref::<NSImageView>().is_some());
        let Some(cell) = label.cell().filter(|_| signed) else {
            continue;
        };
        // Alignment rects: the label's frame keeps 2 points on each side of them.
        let mut width = (label.attributedStringValue().size().width + indent).ceil();
        if room > 0.0 {
            width = width.min(room);
        }
        let bounds = NSRect::new(NSPoint::ZERO, NSSize::new(width + 4.0, f64::MAX));
        let height = cell.cellSizeForBounds(bounds).height;
        for constraint in [
            label.widthAnchor().constraintEqualToConstant(width),
            label.heightAnchor().constraintEqualToConstant(height),
        ] {
            constraint.setIdentifier(Some(&NSString::from_str(SIGNED_TITLE)));
            constraint.setActive(true);
        }
    }
}

/// Draws the buttons under `view` as the action of a toast: the system bezel loses its label in
/// the material of the card.
pub(super) fn draw_buttons(view: &NSView, drawn: &DrawnValues) {
    for child in view.subviews().iter() {
        if let Some(button) = child.downcast_ref::<objc2_app_kit::NSButton>() {
            crate::preferences::toast::draw_action(button, drawn);
        } else {
            draw_buttons(&child, drawn);
        }
    }
}

/// The design draws the title and its detail as one block centered in the card's room.
/// The stack that arranges them packs them at its top, so they move into its center
/// gravity, where the stack stands the block the way the design draws it.
pub(super) fn center_text_block(view: &NSView) {
    if let Some(stack) = view.downcast_ref::<NSStackView>() {
        let mut fields: Vec<Retained<NSView>> = Vec::new();
        for child in stack.arrangedSubviews().iter() {
            if child.downcast_ref::<NSTextField>().is_some()
                || child.downcast_ref::<objc2_app_kit::NSButton>().is_some()
            {
                fields.push(child.clone());
            }
        }
        if tessera_ui::hud::center_hud_fields(fields.len()) {
            for field in &fields {
                stack.addView_inGravity(field, NSStackViewGravity::Center);
            }
            return;
        }
    }
    for child in view.subviews().iter() {
        center_text_block(&child);
    }
}

/// The laid-out size of the visible lines under `view`: the widest line, and the height
/// from the top of the first to the bottom of the last. What the core measures its card
/// against.
pub(super) fn text_block(view: &NSView) -> (f64, f64) {
    fn lines(root: &NSView, view: &NSView, found: &mut Vec<NSRect>) {
        for child in view.subviews().iter() {
            if child.isHidden() {
                continue;
            }
            if let Some(label) = child.downcast_ref::<NSTextField>() {
                // The stack lays a line out by its alignment rect, not its frame.
                let own = label.alignmentRectForFrame(label.bounds());
                found.push(label.convertRect_toView(own, Some(root)));
            }
            if child.downcast_ref::<objc2_app_kit::NSButton>().is_some() {
                found.push(child.convertRect_toView(child.bounds(), Some(root)));
            }
            lines(root, &child, found);
        }
    }
    let mut found = Vec::new();
    lines(view, view, &mut found);
    let width = found.iter().map(|line| line.size.width).fold(0.0, f64::max);
    let low = found
        .iter()
        .map(|line| line.origin.y)
        .fold(f64::MAX, f64::min);
    let high = found
        .iter()
        .map(|line| line.origin.y + line.size.height)
        .fold(f64::MIN, f64::max);
    (width, if found.is_empty() { 0.0 } else { high - low })
}

/// A mask whose alpha channel defines the rounded material shape; its RGB colour is unused.
pub(super) fn rounded_mask(radius: f64) -> Retained<NSImage> {
    let side = 2.0 * radius + 1.0;
    let mask = thumbnail::drawn((side, side), false, move |rect| {
        // AppKit masks the material by alpha; the RGB value carries no design colour.
        crate::peers::system_color(tessera_ui::toolkit::names::Color::OnOverlay).setFill();
        objc2_app_kit::NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
            rect, radius, radius,
        )
        .fill();
    });
    mask.setCapInsets(NSEdgeInsets {
        top: radius,
        left: radius,
        bottom: radius,
        right: radius,
    });
    // objc2-app-kit 0.3.2 swaps `Stretch` and `Tile` (src/image.rs against the SDK's
    // NSImage.h: Stretch is 0 on x86_64, 1 where the ABI uses iOS values), and a window
    // refuses a mask that does not stretch; the raw value follows the header.
    mask.setResizingMode(NSImageResizingMode(if cfg!(target_arch = "x86_64") {
        0
    } else {
        1
    }));
    mask
}

/// Fades the card in from transparent and from its entry scale, around its
/// centre (a layer-backed view's anchor is its bottom-left corner), easing out.
pub(super) fn enter(layer: &CALayer, size: (f64, f64), card: &HudCard) {
    let duration = f64::from(card.fade_in_ms) / 1000.0;
    let scale = f64::from(card.fade_in_scale_percent) / 100.0;
    let mut from = CATransform3D::new_scale(scale, scale, 1.0);
    from.m41 = size.0 * (1.0 - scale) / 2.0;
    from.m42 = size.1 * (1.0 - scale) / 2.0;
    let [x1, y1, x2, y2] = card.fade_in_points().map(|v| v as f32);
    let ease = CAMediaTimingFunction::functionWithControlPoints(x1, y1, x2, y2);
    let fade = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("opacity")));
    let grow = CABasicAnimation::animationWithKeyPath(Some(&NSString::from_str("transform")));
    // SAFETY: `opacity` animates `NSNumber`s and `transform` `NSValue`-wrapped
    // `CATransform3D`s, the types handed over here.
    unsafe {
        fade.setFromValue(Some(&NSNumber::new_f64(0.0)));
        fade.setToValue(Some(&NSNumber::new_f64(1.0)));
        grow.setFromValue(Some(&objc2_foundation::NSValue::valueWithCATransform3D(
            from,
        )));
    }
    // Keyed, so a layer lists them in `animationKeys` and a second show replaces them.
    for (key, animation) in [("fade", &fade), ("grow", &grow)] {
        animation.setDuration(duration);
        animation.setTimingFunction(Some(&ease));
        layer.addAnimation_forKey(animation, Some(&NSString::from_str(key)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_signs_match_the_approved_artwork() {
        use tessera_ui::preview::artwork::Playback;
        let Some(mtm) = MainThreadMarker::new() else {
            return;
        };
        let card = DrawnValues::DEFAULT.hud;
        let side = card.sign;
        for level in [Level::Warning, Level::Failure] {
            let frame = level
                .hud_sign_artwork()
                .unwrap()
                .frame(true, None, None, Playback::Still)
                .unwrap();
            let expected = frame.raster(side, side).unwrap();
            let notice = tessera_ui::hud::HudNotice::told(level, "Status".to_owned());
            let tree = tessera_ui::hud::Hud::tree(&notice);
            let title = HudParts::of(&tree).unwrap().title;
            let nodes = tessera_ui::toolkit::realize::resolve_tree(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
                false,
            )
            .unwrap();
            let node = nodes.iter().find(|node| node.id == title.id).unwrap();
            let view = picture(mtm);
            let image = crate::peers::symbol::image(node, &view).unwrap();
            let actual = tessera_ui_test_support::macos::thumbnail::pixels(&image);
            let mut compared = 0;
            let mut matched = 0;
            for (pixel, expected) in actual.iter().zip(expected.rgba.as_chunks::<4>().0.iter()) {
                if expected[3] == 255 {
                    compared += 1;
                    if pixel
                        .iter()
                        .zip(expected)
                        .all(|(a, b)| a.abs_diff(*b) <= 12)
                    {
                        matched += 1;
                    }
                }
            }
            assert!(
                compared > 0 && matched * 10 >= compared * 8,
                "{level:?}: {matched}/{compared} matching pixels"
            );
        }
    }
}
