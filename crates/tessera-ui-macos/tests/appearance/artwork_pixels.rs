// SPDX-License-Identifier: GPL-3.0-or-later
//! Compare the product's AppKit diagram peer with the neutral picture.

use std::rc::Rc;
use std::sync::Arc;

use objc2::{AnyThread, MainThreadMarker};
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua,
    NSAppearanceNameDarkAqua, NSApplication, NSApplicationActivationPolicy, NSBitmapImageRep,
    NSDeviceRGBColorSpace, NSGraphicsContext, NSImage, NSImageView, NSStackView, NSView,
};
use objc2_foundation::{NSData, NSPoint, NSRect, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::UnsupportedOpener;
use tessera_ui::preferences::diagram::RowDiagram;
use tessera_ui::preview::PreviewColor;
use tessera_ui::preview::artwork::{PictureContext, Playback};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::component::{NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_macos::peers::{AppKitFactory, AppKitPeer};
use tessera_ui_test_support::conformance::{
    ArtworkCase, RealizedStillArtwork, assert_artwork_pixels, assert_still_artwork_conforms,
    compare_artwork_pixels,
};

fn bitmap_pixels(bitmap: &NSBitmapImageRep) -> Thumbnail {
    let (width, height) = (bitmap.pixelsWide() as usize, bitmap.pixelsHigh() as usize);
    let mut rgba = Vec::with_capacity(width * height * 4);
    for y in 0..height {
        for x in 0..width {
            let color = bitmap
                .colorAtX_y(x as isize, y as isize)
                .expect("pixel")
                .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace())
                .expect("sRGB pixel");
            for channel in [
                color.redComponent(),
                color.greenComponent(),
                color.blueComponent(),
                color.alphaComponent(),
            ] {
                rgba.push((channel * 255.0).round() as u8);
            }
        }
    }
    Thumbnail {
        width,
        height,
        rgba,
    }
}

fn capture(view: &NSView) -> Thumbnail {
    let bitmap = view
        .bitmapImageRepForCachingDisplayInRect(view.bounds())
        .expect("bitmap");
    view.cacheDisplayInRect_toBitmapImageRep(view.bounds(), &bitmap);
    bitmap_pixels(&bitmap)
}

fn wait_image(view: &NSView, previous: Option<objc2::rc::Retained<NSImage>>) {
    let image = view.downcast_ref::<NSImageView>().expect("image view");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        if image.image().is_some_and(|current| {
            previous
                .as_ref()
                .is_none_or(|old| !std::ptr::eq(&*current, &**old))
        }) {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "native picture preparation timed out"
        );
        crate::common::spin();
    }
}

struct MacPicture {
    factory: AppKitFactory,
    peer: Option<AppKitPeer>,
    view: Option<objc2::rc::Retained<NSView>>,
    case: Option<ArtworkCase>,
    scale: u32,
}

impl RealizedStillArtwork for MacPicture {
    fn show(&mut self, case: &ArtworkCase) {
        let unchanged = self.case.as_ref().is_some_and(|old| {
            tessera_ui::preview::artwork::PictureSource::of(&old.node)
                == tessera_ui::preview::artwork::PictureSource::of(&case.node)
                && old.dark == case.dark
                && old.size == case.size
                && old.scale == case.scale
                && (old.motion == tessera_ui_test_support::conformance::ArtworkMotion::Normal)
                    == (case.motion == tessera_ui_test_support::conformance::ArtworkMotion::Normal)
        });
        tessera_ui_macos::set_reduce_motion_for_test(Some(
            case.motion != tessera_ui_test_support::conformance::ArtworkMotion::Normal,
        ));
        if self
            .case
            .as_ref()
            .is_some_and(|old| old.node.id != case.node.id)
        {
            self.peer.take();
            self.view.take();
        }
        // SAFETY: AppKit appearance name constants are valid on macOS.
        let name = unsafe {
            if case.dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        if self.peer.is_none() {
            self.peer = Some(if case.node.kind == NodeKind::Preview {
                self.factory.preview(&case.node)
            } else {
                self.factory.diagram(&case.node)
            });
            let root = self.factory.view_of(&case.node.id).expect("picture peer");
            self.view = Some(if let Some(stack) = root.downcast_ref::<NSStackView>() {
                stack
                    .arrangedSubviews()
                    .iter()
                    .find(|child| child.downcast_ref::<NSImageView>().is_some())
                    .expect("preview image")
            } else {
                root
            });
        }
        let view = self.view.as_ref().expect("native diagram view");
        #[cfg(debug_assertions)]
        tessera_ui_macos::preferences::pictures::set_picture_time_for_native_test(
            view.downcast_ref::<NSImageView>().unwrap(),
            0,
        );
        #[cfg(debug_assertions)]
        tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test(
            view.downcast_ref::<NSImageView>().unwrap(),
            true,
            true,
        );
        view.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        view.setFrame(NSRect::new(
            NSPoint::new(0.0, 0.0),
            NSSize::new(f64::from(case.size.0), f64::from(case.size.1)),
        ));
        tessera_ui_macos::preferences::pictures::set_picture_scale_for_native_test(
            view.downcast_ref::<NSImageView>().unwrap(),
            f64::from(case.scale),
        );
        let previous = view.downcast_ref::<NSImageView>().unwrap().image();
        self.peer.as_mut().unwrap().update(&case.node);
        if !unchanged || previous.is_none() {
            wait_image(view, previous);
        }
        view.layoutSubtreeIfNeeded();
        self.scale = case.scale;
        self.case = Some(case.clone());
    }

    fn capture(&mut self) -> Thumbnail {
        let view = self.view.as_ref().unwrap();
        let size = view.bounds().size;
        let width = (size.width * f64::from(self.scale)) as isize;
        let height = (size.height * f64::from(self.scale)) as isize;
        // SAFETY: null planes ask AppKit to allocate the declared bitmap dimensions.
        let bitmap = unsafe {
            NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
                NSBitmapImageRep::alloc(), std::ptr::null_mut(), width, height, 8, 4, true, false,
                NSDeviceRGBColorSpace, width * 4, 32,
            )
        }.expect("capture bitmap");
        bitmap.setSize(size);
        let context =
            NSGraphicsContext::graphicsContextWithBitmapImageRep(&bitmap).expect("bitmap context");
        view.effectiveAppearance()
            .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                view.displayRectIgnoringOpacity_inContext(view.bounds(), &context);
            }));
        bitmap_pixels(&bitmap)
    }

    fn decoration_exposed(&self) -> bool {
        let view = self.view.as_ref().unwrap();
        view.isAccessibilityElement() || view.acceptsFirstResponder()
    }

    fn close(&mut self) {
        self.peer.take();
        self.view.take();
        self.case = None;
    }
}

#[cfg(debug_assertions)]
impl tessera_ui_test_support::conformance::RealizedArtwork for MacPicture {
    fn show(&mut self, case: &ArtworkCase) {
        RealizedStillArtwork::show(self, case);
    }
    fn advance(&mut self, elapsed_ms: u32) {
        use tessera_ui::preview::artwork::PictureSource;
        let case = self.case.as_ref().unwrap().clone();
        let source = PictureSource::of(&case.node);
        let context = PictureContext {
            dark: case.dark,
            high_contrast: false,
            size: (f64::from(case.size.0), f64::from(case.size.1)),
            playback: Playback::At(0),
        };
        let duration = source.artwork(context).unwrap().duration_ms;
        let playback = if case.motion != tessera_ui_test_support::conformance::ArtworkMotion::Normal
            || elapsed_ms >= duration
        {
            Playback::Still
        } else {
            Playback::At(elapsed_ms)
        };
        let expected = source
            .artwork(PictureContext {
                playback,
                ..context
            })
            .unwrap()
            .raster(case.size.0 * case.scale, case.size.1 * case.scale)
            .unwrap();
        let view = self
            .view
            .as_ref()
            .unwrap()
            .downcast_ref::<NSImageView>()
            .unwrap();
        tessera_ui_macos::preferences::pictures::set_picture_time_for_native_test(
            view,
            u64::from(elapsed_ms),
        );
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let actual = RealizedStillArtwork::capture(self);
            if compare_artwork_pixels(&actual, &expected).is_ok() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "AppKit frame {elapsed_ms} did not arrive: {:?}, size {:?}, scale {}, dark {}, motion {:?}",
                compare_artwork_pixels(&actual, &expected),
                case.size,
                case.scale,
                case.dark,
                case.motion
            );
            crate::common::spin_for(0.01);
        }
    }
    fn capture(&mut self) -> Thumbnail {
        RealizedStillArtwork::capture(self)
    }
    fn decoration_exposed(&self) -> bool {
        RealizedStillArtwork::decoration_exposed(self)
    }
    fn close(&mut self) {
        RealizedStillArtwork::close(self);
    }
}

#[cfg(debug_assertions)]
pub fn appkit_artwork_full_conformance() {
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let mut surface = MacPicture {
        factory: AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {})),
        peer: None,
        view: None,
        case: None,
        scale: 1,
    };
    tessera_ui_test_support::conformance::assert_artwork_conforms(&mut surface);
    tessera_ui_macos::set_reduce_motion_for_test(None);
}

pub fn open_window_repaints_artwork_on_appearance_change() {
    tessera_backend_test_support::live_session::needs_disposable_desktop(
        "open_window_repaints_artwork_on_appearance_change",
    );
    use objc2::MainThreadOnly;
    use objc2_app_kit::{NSBackingStoreType, NSWindow, NSWindowStyleMask, NSWorkspace};

    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    let app = NSApplication::sharedApplication(mtm);
    let original_appearance = app.appearance();
    app.setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    tessera_ui_macos::set_reduce_motion_for_test(Some(true));
    let id = NodeId::root(Surface::Preferences).child("appearance-change");
    let tree = TreeNode::new(id.clone(), NodeKind::Diagram)
        .with_diagram(RowDiagram::SwapOnDrag.geometry());
    let node = ResolvedNode::of(
        &tree,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut factory = AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {}));
    let _peer = factory.diagram(&node);
    let view = factory.view_of(&id).expect("picture view");
    view.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(72.0, 48.0)));
    // SAFETY: the window is created on AppKit's main thread.
    let window = unsafe {
        NSWindow::initWithContentRect_styleMask_backing_defer(
            NSWindow::alloc(mtm),
            NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(72.0, 48.0)),
            NSWindowStyleMask::Titled,
            NSBackingStoreType::Buffered,
            false,
        )
    };
    crate::common::make_invisible(&window);
    // SAFETY: this is an immutable AppKit appearance constant.
    app.setAppearance(NSAppearance::appearanceNamed(unsafe { NSAppearanceNameAqua }).as_deref());
    window.setContentView(Some(&view));
    window.orderFront(None);
    let image = view.downcast_ref::<NSImageView>().unwrap();
    for (index, dark) in [false, true, false].into_iter().enumerate() {
        // SAFETY: these are immutable AppKit appearance constants.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        let previous = image.image();
        if index > 0 {
            app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        }
        wait_image(&view, if index == 0 { None } else { previous });
        let high_contrast =
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        let first = capture(&view);
        let reference = |dark| {
            node.picture_artwork(PictureContext {
                dark,
                high_contrast,
                size: (72.0, 48.0),
                playback: Playback::Still,
            })
            .expect("neutral picture")
            .raster(first.width as u32, first.height as u32)
            .unwrap()
        };
        let expected = reference(dark);
        let opposite = reference(!dark);
        let anchor = expected
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(opposite.rgba.as_chunks::<4>().0)
            .enumerate()
            .filter(|(_, (a, b))| a[3] == 255 && b[3] == 255)
            .max_by_key(|(_, (a, b))| (0..3).map(|c| u16::from(a[c].abs_diff(b[c]))).sum::<u16>())
            .map(|(index, _)| index)
            .expect("an opaque appearance-sensitive pixel");
        let wanted = &expected.rgba[anchor * 4..anchor * 4 + 4];
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        let mut actual = first;
        loop {
            let pixel = &actual.rgba[anchor * 4..anchor * 4 + 4];
            if pixel.iter().zip(wanted).all(|(a, b)| a.abs_diff(*b) <= 24) {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "appearance dark={dark} effective={} did not reach neutral pixel: actual={pixel:?} expected={wanted:?}",
                view.effectiveAppearance().name()
            );
            crate::common::spin_for(0.01);
            actual = capture(&view);
        }
        assert_artwork_pixels(&actual, &expected);
    }
    window.orderOut(None);
    app.setAppearance(original_appearance.as_deref());
    tessera_ui_macos::set_reduce_motion_for_test(None);
}

pub fn artwork_appearance_changes_offscreen() {
    use tessera_ui_test_support::conformance::ArtworkMotion;
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    tessera_ui_macos::set_reduce_motion_for_test(Some(true));
    let tree = TreeNode::new(
        NodeId::root(Surface::Preferences).child("offscreen-appearance"),
        NodeKind::Diagram,
    )
    .with_diagram(RowDiagram::SwapOnDrag.geometry())
    .with_decorative(true);
    let node = ResolvedNode::of(
        &tree,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut picture = MacPicture {
        factory: AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {})),
        peer: None,
        view: None,
        case: None,
        scale: 2,
    };
    let case = ArtworkCase {
        node,
        dark: false,
        size: (72, 48),
        scale: 2,
        motion: ArtworkMotion::Reduced,
        fallback: false,
    };
    picture.show(&case);
    for (index, dark) in [false, true, false].into_iter().enumerate() {
        if index > 0 {
            let view = picture.view.as_ref().unwrap();
            let previous = view.downcast_ref::<NSImageView>().unwrap().image();
            // SAFETY: these are immutable AppKit appearance constants.
            let name = unsafe {
                if dark {
                    NSAppearanceNameDarkAqua
                } else {
                    NSAppearanceNameAqua
                }
            };
            view.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
            wait_image(view, previous);
        }
        let actual = picture.capture();
        let frame = |dark| {
            case.node
                .picture_artwork(PictureContext {
                    dark,
                    high_contrast: false,
                    size: (72.0, 48.0),
                    playback: Playback::Still,
                })
                .unwrap()
                .raster(144, 96)
                .unwrap()
        };
        let expected = frame(dark);
        assert_artwork_pixels(&actual, &expected);
    }
    picture.close();
    tessera_ui_macos::set_reduce_motion_for_test(None);
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    tessera_ui_macos::set_reduce_motion_for_test(Some(true));
    let id = NodeId::root(Surface::Preferences).child("artwork-pixel-test");
    let tree = TreeNode::new(id.clone(), NodeKind::Diagram)
        .with_diagram(RowDiagram::SwapOnDrag.geometry());
    let node = ResolvedNode::of(
        &tree,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 72,
            height: 48,
        }),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    let mut factory = AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {}));
    let mut peer = factory.diagram(&node);
    let view = factory.view_of(&id).expect("diagram view");
    #[cfg(debug_assertions)]
    tessera_ui_macos::preferences::pictures::set_picture_visibility_for_native_test(
        view.downcast_ref::<NSImageView>().unwrap(),
        true,
        true,
    );
    // SAFETY: AppKit appearance name constants are valid on macOS.
    let aqua = unsafe { NSAppearanceNameAqua };
    view.setAppearance(NSAppearance::appearanceNamed(aqua).as_deref());
    view.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(72.0, 48.0)));
    view.layoutSubtreeIfNeeded();
    let scale = view
        .bitmapImageRepForCachingDisplayInRect(view.bounds())
        .unwrap()
        .pixelsWide() as f64
        / view.bounds().size.width;
    let previous = view.downcast_ref::<NSImageView>().unwrap().image();
    tessera_ui_macos::preferences::pictures::set_picture_scale_for_native_test(
        view.downcast_ref::<NSImageView>().unwrap(),
        scale,
    );
    wait_image(&view, previous);
    let correct = capture(&view);
    let frame = node
        .picture_artwork(PictureContext {
            dark: false,
            high_contrast: false,
            size: (72.0, 48.0),
            playback: Playback::Still,
        })
        .expect("neutral diagram");
    let expected = frame
        .raster(correct.width as u32, correct.height as u32)
        .expect("neutral pixels");
    let mut changed = node.clone();
    let mut drawn = *node.drawn;
    drawn.light.preview = drawn.light.preview.with_accent(PreviewColor(122, 53, 190));
    changed.drawn = Rc::new(drawn);
    let previous = view.downcast_ref::<NSImageView>().unwrap().image();
    peer.update(&changed);
    wait_image(&view, previous);
    let changed_expected = changed
        .picture_artwork(PictureContext {
            dark: false,
            high_contrast: false,
            size: (72.0, 48.0),
            playback: Playback::Still,
        })
        .unwrap()
        .raster(correct.width as u32, correct.height as u32)
        .unwrap();
    assert_artwork_pixels(&capture(&view), &changed_expected);
    let svg = frame.svg();
    let start = svg.find("<path fill=\"#5d6e84\"").expect("outer stroke");
    let end = start + svg[start..].find("</path>").expect("stroke end") + "</path>".len();
    let missing_stroke = format!("{}{}", &svg[..start], &svg[end..]);
    let gap = svg.replacen("translate(38 3)", "translate(39 3)", 1);
    assert_ne!(gap, svg);
    let shifted = svg
        .replacen("</defs>", "</defs><g transform=\"translate(0.5 0)\">", 1)
        .replacen("</svg>", "</g></svg>", 1);
    let image_view = view.downcast_ref::<NSImageView>().expect("image view");
    let mutated = |source: &str| {
        let image = NSImage::initWithData(NSImage::alloc(), &NSData::with_bytes(source.as_bytes()))
            .expect("mutated SVG");
        image_view.setImage(Some(&image));
        capture(&view)
    };
    let shifted = mutated(&shifted);
    let missing_stroke = mutated(&missing_stroke);
    let gap = mutated(&gap);
    assert_artwork_pixels(&correct, &expected);
    for image in [&shifted, &missing_stroke, &gap] {
        assert!(
            compare_artwork_pixels(image, &expected).is_err(),
            "the deliberately wrong drawing must fail"
        );
    }
    assert_still_artwork_conforms(&mut MacPicture {
        factory: AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {})),
        peer: None,
        view: None,
        case: None,
        scale: 1,
    });
    tessera_ui_macos::set_reduce_motion_for_test(None);
}
