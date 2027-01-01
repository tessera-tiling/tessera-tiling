// SPDX-License-Identifier: GPL-3.0-or-later
//! Native symbol pictures, accessible names, and backing-scale realization.

use super::*;
use objc2::{MainThreadOnly, define_class, msg_send};

pub(super) fn icon_tile_wraps_a_tinted_image(mtm: MainThreadMarker) {
    use tessera_ui::toolkit::component::{Look, Symbol};
    let page = NodeId::root(Surface::Preferences).child("page");
    let id = page.child("tile");
    let tree = Tree::new(
        TreeNode::new(page, NodeKind::Group).with_child(
            TreeNode::new(id.clone(), NodeKind::Diagram)
                .with_look(Look::IconTile)
                .with_symbol(Symbol::Edit)
                .with_decorative(true),
        ),
    )
    .expect("tree");
    let mut realizer = realizer(mtm);
    realize(&mut realizer, &tree, "en");
    let object = record(&realizer, &id).object.expect("stack");
    let views = object
        .downcast_ref::<objc2_app_kit::NSStackView>()
        .expect("stack")
        .arrangedSubviews();
    let view = views.objectAtIndex(0);
    let tile = view.downcast_ref::<NSBox>().expect("tile");
    assert_eq!(
        tile.cornerRadius(),
        f64::from(DrawnValues::DEFAULT.control_radius)
    );
    assert_eq!(tile.fittingSize().width, 32.0);
    let content = tile.contentView().expect("content");
    let icon = content
        .downcast_ref::<objc2_app_kit::NSImageView>()
        .expect("icon");
    assert!(icon.contentTintColor().is_some());
}

define_class!(
    // SAFETY: NSWindow may be subclassed; the override only answers a number.
    #[unsafe(super = NSWindow)]
    #[thread_kind = MainThreadOnly]
    #[name = "TesseraTestRetinaWindow"]
    struct RetinaWindow;

    impl RetinaWindow {
        #[unsafe(method(backingScaleFactor))]
        fn retina_scale(&self) -> f64 {
            2.0
        }
    }
);

fn retina_window(mtm: MainThreadMarker) -> Retained<RetinaWindow> {
    let this = RetinaWindow::alloc(mtm).set_ivars(());
    let rect = objc2_foundation::NSRect::new(
        objc2_foundation::NSPoint::new(0.0, 0.0),
        objc2_foundation::NSSize::new(64.0, 64.0),
    );
    // SAFETY: the designated initializer of NSWindow.
    let window: Retained<RetinaWindow> = unsafe {
        msg_send![
            super(this),
            initWithContentRect: rect,
            styleMask: objc2_app_kit::NSWindowStyleMask::Borderless,
            backing: objc2_app_kit::NSBackingStoreType::Buffered,
            defer: true,
        ]
    };
    // SAFETY: the test owns the window through `Retained`.
    unsafe { window.setReleasedWhenClosed(false) };
    window
}

/// `image` paints the neutral raster of `node` in the light and the dark appearance.
fn assert_neutral(
    image: &objc2_app_kit::NSImage,
    node: &tessera_ui::toolkit::factory::ResolvedNode,
    symbol: tessera_ui::toolkit::component::Symbol,
    rtl: bool,
    scale: f64,
) {
    use objc2::AnyThread;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBitmapImageRep,
        NSDeviceRGBColorSpace, NSGraphicsContext, NSWorkspace,
    };
    use objc2_foundation::{NSPoint, NSRect};
    use tessera_ui::preview::artwork::SymbolPictureContext;
    use tessera_ui::toolkit::names::ColorScheme;
    use tessera_ui_macos::preferences::style::AppKitThemePalette;

    // SAFETY: the system's appearance names.
    let appearances = unsafe {
        [
            (NSAppearanceNameAqua, ColorScheme::Light),
            (NSAppearanceNameDarkAqua, ColorScheme::Dark),
        ]
    };
    for (name, scheme) in appearances {
        let context = SymbolPictureContext::of(
            node,
            &AppKitThemePalette,
            scheme,
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast(),
            tessera_ui::Design::MacOs,
            rtl,
            scale,
            &AppKitTable,
        );
        let want = node
            .symbol_picture(context)
            .and_then(|picture| picture.raster())
            .unwrap_or_else(|| panic!("the core draws {symbol:?}"));
        assert_eq!(
            (image.size().width, image.size().height),
            context.artwork.size,
            "{symbol:?}: size"
        );
        let (width, height) = (want.width as isize, want.height as isize);
        // SAFETY: null planes ask AppKit to allocate the declared bitmap.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), width, height, 8, 4, true,
                false, NSDeviceRGBColorSpace, width * 4, 32,
            )
        }
        .expect("bitmap");
        bitmap.setSize(image.size());
        let graphics =
            NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap).expect("bitmap context");
        NSAppearance::appearanceNamed(name)
            .expect("appearance")
            .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                NSGraphicsContext::saveGraphicsState_class();
                NSGraphicsContext::setCurrentContext(Some(&graphics));
                image.drawInRect(NSRect::new(NSPoint::new(0.0, 0.0), image.size()));
                NSGraphicsContext::restoreGraphicsState_class();
            }));
        // SAFETY: the bitmap holds `width * 4 * height` bytes, the raster's length.
        let got = unsafe { std::slice::from_raw_parts(bitmap.bitmapData(), want.rgba.len()) };
        assert!(
            got.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
            "{symbol:?} is blank"
        );
        // Only translucent RGB can differ due to premultiplication rounding.
        let same = got
            .as_chunks::<4>()
            .0
            .iter()
            .zip(want.rgba.as_chunks::<4>().0.iter())
            .all(|(got, want)| {
                let alpha = u16::from(want[3]);
                got[3] == want[3]
                    && (0..3).all(|channel| {
                        let expected = ((u16::from(want[channel]) * alpha + 127) / 255) as u8;
                        let tolerance = if alpha == 255 { 0 } else { 2 };
                        got[channel].abs_diff(expected) <= tolerance
                    })
            });
        assert!(
            same,
            "{symbol:?} {scheme:?} {scale}x: not the neutral colours"
        );
    }
}

/// Every symbol the core has a picture for is on its node, in the core's colours and size,
/// in the light and the dark appearance, at 1x and 2x.
pub(super) fn every_symbol_node_draws_the_neutral_picture(mtm: MainThreadMarker) {
    use objc2_app_kit::{NSBox, NSImageView, NSStackView};
    use tessera_ui::toolkit::realize::resolve_tree;
    use tessera_ui::toolkit::reference::reference_symbols;

    println!(
        "symbols drawn with increased contrast: {}",
        objc2_app_kit::NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast()
    );
    let page = NodeId::root(Surface::Preferences).child("page");
    let id = page.child("sign");
    for symbol in reference_symbols() {
        let tree = Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group).with_child(
                TreeNode::new(id.clone(), NodeKind::Diagram)
                    .with_symbol(symbol)
                    .with_decorative(true),
            ),
        )
        .expect("tree");
        let mut realizer = realizer(mtm);
        realize(&mut realizer, &tree, "en");
        let nodes = resolve_tree(
            &tree,
            &DrawnValues::DEFAULT,
            &Localizer::with_locale("en"),
            Placement::Containers,
            false,
        )
        .expect("resolves");
        let node = nodes.iter().find(|node| node.id == id).expect("the node");
        let object = record(&realizer, &id).object.expect("stack");
        let first = object
            .downcast_ref::<NSStackView>()
            .expect("stack")
            .arrangedSubviews()
            .objectAtIndex(0);
        // An application's glyph stands in its brand tile.
        let view = first
            .downcast_ref::<NSBox>()
            .and_then(|tile| tile.contentView())
            .unwrap_or_else(|| first.clone());
        let image = view
            .downcast_ref::<NSImageView>()
            .and_then(|view| view.image())
            .unwrap_or_else(|| panic!("{symbol:?} draws nothing"));

        assert_neutral(&image, node, symbol, false, 1.0);
        assert!(!view.isAccessibilityElement(), "{symbol:?} is decoration");

        // Retina: the picture follows the backing scale of the window its view is in.
        let window = retina_window(mtm);
        window.contentView().expect("content").addSubview(&view);
        assert_neutral(&image, node, symbol, false, 2.0);
    }
}

/// In a right-to-left view the disclosure arrow is the neutral mirrored raster.
pub(super) fn a_right_to_left_view_draws_the_mirrored_symbol(mtm: MainThreadMarker) {
    use objc2_app_kit::{NSImageView, NSStackView, NSUserInterfaceLayoutDirection};
    use tessera_ui::toolkit::component::Symbol;
    use tessera_ui::toolkit::realize::resolve_tree;

    let page = NodeId::root(Surface::Preferences).child("page");
    let id = page.child("sign");
    let tree = |symbol| {
        Tree::new(
            TreeNode::new(page.clone(), NodeKind::Group).with_child(
                TreeNode::new(id.clone(), NodeKind::Diagram)
                    .with_symbol(symbol)
                    .with_decorative(true),
            ),
        )
        .expect("tree")
    };
    let mut realizer = realizer(mtm);
    realize(&mut realizer, &tree(Symbol::Copy), "en");
    let view = record(&realizer, &id)
        .object
        .expect("stack")
        .downcast_ref::<NSStackView>()
        .expect("stack")
        .arrangedSubviews()
        .objectAtIndex(0)
        .downcast::<NSImageView>()
        .expect("image view");
    view.setUserInterfaceLayoutDirection(NSUserInterfaceLayoutDirection::RightToLeft);
    let tree = tree(Symbol::Disclosure);
    realize(&mut realizer, &tree, "en");
    let nodes = resolve_tree(
        &tree,
        &DrawnValues::DEFAULT,
        &Localizer::with_locale("en"),
        Placement::Containers,
        false,
    )
    .expect("resolves");
    let node = nodes.iter().find(|node| node.id == id).expect("the node");
    let image = view.image().expect("a picture");
    assert_neutral(&image, node, Symbol::Disclosure, true, 1.0);
}

/// A symbol button keeps the name its node gives it; the picture adds none of its own.
pub(super) fn a_symbol_button_keeps_its_accessible_name(mtm: MainThreadMarker) {
    use tessera_ui::toolkit::component::Symbol;

    let page = NodeId::root(Surface::Preferences).child("page");
    let id = page.child("remove");
    let tree = Tree::new(
        TreeNode::new(page, NodeKind::Group).with_child(
            TreeNode::new(id.clone(), NodeKind::Button)
                .with_symbol(Symbol::Remove)
                .with_accessible_name(TextRef::verbatim("Remove Firefox")),
        ),
    )
    .expect("tree");
    let mut realizer = realizer(mtm);
    realize(&mut realizer, &tree, "en");
    let object = record(&realizer, &id).object.expect("a button");
    let button = object.downcast_ref::<NSButton>().expect("a button");
    assert!(button.image().is_some(), "the symbol is drawn");
    assert_eq!(
        button.accessibilityLabel().expect("a name").to_string(),
        "Remove Firefox"
    );
}
