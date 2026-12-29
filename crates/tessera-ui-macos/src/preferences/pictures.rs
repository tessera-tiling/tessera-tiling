// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! Layout, spacing and monitor pictures rendered from neutral artwork in the current appearance.
#[allow(unsafe_code)]
pub(crate) mod diagram;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[cfg(not(test))]
use objc2::Message;
use objc2::rc::{Retained, Weak};
#[cfg(test)]
use objc2::{AnyThread, Message};
use objc2::{DefinedClass, MainThreadMarker};
use objc2_app_kit::NSAppearanceCustomization;
#[cfg(test)]
use objc2_app_kit::{NSAppearance, NSBezierPath, NSColor, NSGradient, NSImageScaling, NSImageView};
#[cfg(not(test))]
use objc2_app_kit::{NSAppearance, NSImageScaling, NSImageView};
#[cfg(test)]
use objc2_core_foundation::CGRect as NSRect;
use tessera_ui::preferences::pages::previews::picture_plan_settled;
use tessera_ui::preview::fluid_preview_size;
#[cfg(test)]
use tessera_ui::preview::{
    PicturePlan, PreviewColor, PreviewPalette, RoundRect, ScreenPlan, extent,
};
#[cfg(not(test))]
use tessera_ui::preview::{PicturePlan, PreviewPalette, extent};
use tessera_ui::toolkit::component::PreviewFrame;
use tessera_ui::toolkit::factory::ResolvedNode;

use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(test)]
use tessera_ui::toolkit::names::Color;

#[cfg(test)]
use crate::peers::system_color;
use crate::preferences::widgets::motion::reduce_motion;
#[cfg(not(test))]
use crate::thumbnail::is_dark;
#[cfg(test)]
use crate::thumbnail::{is_dark, ns_rect, srgb_unit};

/// The palette of the preview in the scheme `dark` names.
fn palette_of(dark: bool, drawn: &DrawnValues) -> PreviewPalette {
    if dark {
        drawn.dark.preview
    } else {
        drawn.light.preview
    }
}

#[cfg(test)]
fn color(color: PreviewColor, opacity: f64) -> Retained<NSColor> {
    let (red, green, blue) = color.unit();
    srgb_unit(red, green, blue, opacity)
}

#[cfg(test)]
fn rounded(rect: NSRect, radius: f64) -> Retained<NSBezierPath> {
    let radius = radius
        .min(rect.size.width / 2.0)
        .min(rect.size.height / 2.0)
        .max(0.0);
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect, radius, radius)
}

/// The size of the picture of `frame` in `view`: a picture with no cap takes the width of the
/// card that holds it, as tall as that width times the aspect the
/// frame declares, until the view has a width; any other is the extent the core gives it.
fn size_in(view: &NSImageView, frame: &PreviewFrame, drawn: &DrawnValues) -> (f64, f64) {
    fluid_preview_size(frame, view.frame().size.width).unwrap_or_else(|| extent(frame, drawn))
}

thread_local! {
    static TICKING: RefCell<HashMap<usize, u64>> = RefCell::new(HashMap::new());
    static NEXT_TOKEN: Cell<u64> = const { Cell::new(0) };
    #[cfg(debug_assertions)]
    static TEST_GATE: RefCell<Option<(std::sync::mpsc::Sender<()>, std::sync::mpsc::Receiver<()>)>> = const { RefCell::new(None) };
}

#[cfg(debug_assertions)]
pub fn gate_next_picture_for_native_test(
    started: std::sync::mpsc::Sender<()>,
    release: std::sync::mpsc::Receiver<()>,
) {
    TEST_GATE.with_borrow_mut(|gate| *gate = Some((started, release)));
}

#[allow(unsafe_code)]
fn bitmap_image(
    pixels: tessera_ui::thumbnail::Thumbnail,
    size: (f64, f64),
) -> Option<Retained<objc2_app_kit::NSImage>> {
    use objc2::AnyThread;
    use objc2_app_kit::{NSBitmapImageRep, NSDeviceRGBColorSpace, NSImage};
    use objc2_core_foundation::CGSize;

    let width = isize::try_from(pixels.width).ok()?;
    let height = isize::try_from(pixels.height).ok()?;
    let stride = width.checked_mul(4)?;
    // SAFETY: null planes make AppKit allocate the declared RGBA buffer.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
        NSBitmapImageRep::alloc(), std::ptr::null_mut(), width, height, 8, 4, true, false,
        NSDeviceRGBColorSpace, stride, 32,
    )
    }?;
    let rgba = pixels.rgba;
    // SAFETY: AppKit allocated exactly height rows of stride bytes above.
    unsafe { std::ptr::copy_nonoverlapping(rgba.as_ptr(), bitmap.bitmapData(), rgba.len()) };
    bitmap.setSize(CGSize::new(size.0, size.1));
    let image = NSImage::initWithSize(NSImage::alloc(), CGSize::new(size.0, size.1));
    image.addRepresentation(&bitmap);
    Some(image)
}

pub fn picture_view_for_native_test(mtm: MainThreadMarker) -> Retained<NSImageView> {
    Retained::into_super(crate::peers::picture::PictureView::new(mtm))
}

pub(crate) fn picture_visibility_changed(view: &crate::peers::picture::PictureView) {
    let ivars = view.ivars();
    if view.window().is_some() {
        ivars.entered.set(true);
    }
    if view.isHiddenOrHasHiddenAncestor() || (ivars.entered.get() && view.window().is_none()) {
        if let Some(timer) = ivars.timer.borrow_mut().take() {
            timer.cancel();
        }
        let key = std::ptr::from_ref(&**view) as usize;
        TICKING.with_borrow_mut(|ticking| ticking.remove(&key));
    } else {
        let node = ivars.node.borrow().clone();
        if let Some(node) = node {
            show_picture(view, &node);
        }
    }
}

pub fn show_picture(view: &NSImageView, node: &ResolvedNode) {
    use std::sync::mpsc::sync_channel;
    use tessera_ui::preview::artwork::{
        PREPARED_BYTES_LIMIT, PictureCancellation, PictureContext, PictureQueue, PictureSource,
        Playback,
    };

    let key = std::ptr::from_ref(view) as usize;
    TICKING.with_borrow_mut(|ticking| ticking.remove(&key));
    if let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>() {
        let ivars = picture.ivars();
        *ivars.node.borrow_mut() = Some(node.clone());
        if let Some(timer) = ivars.timer.borrow_mut().take() {
            timer.cancel();
        }
        if view.window().is_some() {
            ivars.entered.set(true);
        }
        if view.isHiddenOrHasHiddenAncestor() || (ivars.entered.get() && view.window().is_none()) {
            return;
        }
    } else if view.isHiddenOrHasHiddenAncestor() {
        return;
    }
    let frame = node.preview;
    if node.miniature.is_none() && frame.is_none_or(|f| f.layout.is_none() && f.spacing.is_none()) {
        view.setImage(None);
        return;
    }
    let drawn = *node.drawn;
    let fixed_size = (
        f64::from(drawn.hud.thumbnail_width),
        f64::from(drawn.hud.thumbnail_height()),
    );
    let initial_size = frame
        .as_ref()
        .map_or(fixed_size, |frame| size_in(view, frame, &drawn));
    let dimensions = |size: (f64, f64)| {
        let width = (size.0 * 2.0).round() as u32;
        let height = (size.1 * 2.0).round() as u32;
        let bytes = (width as usize)
            .checked_mul(height as usize)?
            .checked_mul(4)?;
        (width > 0 && height > 0 && bytes <= PREPARED_BYTES_LIMIT).then_some((width, height))
    };
    if dimensions(initial_size).is_none() {
        view.setImage(None);
        return;
    }
    let clock = frame
        .as_ref()
        .and_then(|frame| picture_plan_settled(frame, &drawn, initial_size.0, initial_size.1))
        .and_then(|plan| plan.clock)
        .filter(|_| node.miniature.is_none());
    let token = NEXT_TOKEN.with(|next| {
        let token = next.get();
        next.set(token.wrapping_add(1));
        token
    });
    TICKING.with_borrow_mut(|ticking| ticking.insert(key, token));
    view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
    let source = PictureSource::of(node);
    let view = Weak::from_retained(&view.retain());
    let weak_for_timer = view.clone();
    let mut cancel = PictureCancellation::default();
    let (mut send, mut receive) = sync_channel::<(
        ((f64, f64), bool, bool, Playback),
        Option<tessera_ui::thumbnail::Thumbnail>,
    )>(1);
    let mut pending = false;
    let mut shown = None;
    let mut entered = view.load().is_some_and(|view| view.window().is_some());
    let mut was_visible = view
        .load()
        .and_then(|view| view.window())
        .is_some_and(|window| window.isVisible());
    let mut start = Instant::now();
    let mut suspended = false;
    #[cfg(debug_assertions)]
    let mut gate = TEST_GATE.with_borrow_mut(Option::take);
    let timer = crate::platform::runloop::every(
        Duration::from_millis(clock.map_or(50, |clock| u64::from(clock.frame_ms.max(1)))),
        Box::new(move || {
            let Some(view) = view.load() else {
                cancel.cancel();
                TICKING.with_borrow_mut(|ticking| {
                    if ticking.get(&key) == Some(&token) {
                        ticking.remove(&key);
                    }
                });
                return false;
            };
            if TICKING.with_borrow(|ticking| ticking.get(&key) != Some(&token)) {
                cancel.cancel();
                return false;
            }
            let window = view.window();
            entered |= window.is_some();
            let visible = window.as_ref().is_some_and(|window| window.isVisible());
            was_visible |= visible;
            if (entered && window.is_none())
                || (was_visible && !visible)
                || view.isHiddenOrHasHiddenAncestor()
            {
                if !suspended {
                    cancel.cancel();
                    suspended = true;
                }
                return true;
            }
            if suspended {
                cancel = PictureCancellation::default();
                (send, receive) = sync_channel(1);
                pending = false;
                shown = None;
                start = Instant::now();
                suspended = false;
            }
            let size = frame
                .as_ref()
                .map_or(fixed_size, |frame| size_in(&view, frame, &drawn));
            let Some((width, height)) = dimensions(size) else {
                view.setImage(None);
                return true;
            };
            let dark = is_dark(&view.effectiveAppearance());
            let high_contrast = objc2_app_kit::NSWorkspace::sharedWorkspace()
                .accessibilityDisplayShouldIncreaseContrast();
            let elapsed = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            let playback = clock
                .filter(|clock| clock.animates(reduce_motion()))
                .map_or(Playback::Still, |clock| {
                    let time = clock.time_ms(false, elapsed);
                    Playback::At(time / clock.frame_ms.max(1) * clock.frame_ms.max(1))
                });
            let desired = (size, dark, high_contrast, playback);
            if let Ok((completed, pixels)) = receive.try_recv() {
                pending = false;
                if !cancel.is_cancelled()
                    && (completed.0, completed.1, completed.2) == (desired.0, desired.1, desired.2)
                    && (!matches!(desired.3, Playback::Still)
                        || matches!(completed.3, Playback::Still))
                {
                    if let Some(image) = pixels.and_then(|pixels| bitmap_image(pixels, size)) {
                        view.setImage(Some(&image));
                    }
                    shown = Some(completed);
                    if matches!(desired.3, Playback::Still) {
                        return false;
                    }
                }
            }
            if !pending && shown != Some(desired) {
                let source = source.clone();
                let send = send.clone();
                let work_cancel = cancel.clone();
                #[cfg(debug_assertions)]
                let gate = gate.take();
                pending = PictureQueue::shared()
                    .submit(
                        cancel.clone(),
                        move || {
                            let mut pixels = source
                                .artwork(PictureContext {
                                    dark,
                                    high_contrast,
                                    size,
                                    playback,
                                })
                                .and_then(|frame| {
                                    if work_cancel.is_cancelled() {
                                        None
                                    } else {
                                        frame.raster(width, height)
                                    }
                                });
                            if let Some(pixels) = &mut pixels {
                                for [r, g, b, a] in pixels.rgba.as_chunks_mut::<4>().0 {
                                    for channel in [r, g, b] {
                                        *channel = ((u16::from(*channel) * u16::from(*a) + 127)
                                            / 255)
                                            as u8;
                                    }
                                }
                            }
                            #[cfg(debug_assertions)]
                            if let Some((started, release)) = gate {
                                let _ = started.send(());
                                let _ = release.recv();
                            }
                            pixels
                        },
                        move |pixels| {
                            let _ = send.try_send((desired, pixels.flatten()));
                        },
                    )
                    .is_ok();
            }
            true
        }),
    );
    if let Some(view) = weak_for_timer.load()
        && let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>()
    {
        *picture.ivars().timer.borrow_mut() = Some(timer);
    }
}

fn preview_image(
    node: Rc<ResolvedNode>,
    size: (f64, f64),
    playback: tessera_ui::preview::artwork::Playback,
) -> Retained<objc2_app_kit::NSImage> {
    use objc2::AnyThread;
    use objc2_app_kit::{NSImage, NSWorkspace};
    use objc2_foundation::NSData;
    let images = [false, true].map(|dark| {
        [false, true].map(|high_contrast| {
            let artwork = node.picture_artwork(tessera_ui::preview::artwork::PictureContext {
                dark,
                high_contrast,
                size,
                playback,
            })?;
            NSImage::initWithData(
                NSImage::alloc(),
                &NSData::with_bytes(artwork.svg().as_bytes()),
            )
        })
    });
    crate::thumbnail::drawn(size, false, move |_| {
        let dark = is_dark(&NSAppearance::currentDrawingAppearance());
        let high = NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        if let Some(image) = &images[usize::from(dark)][usize::from(high)] {
            image.drawInRect(objc2_core_foundation::CGRect::new(
                objc2_core_foundation::CGPoint::new(0.0, 0.0),
                objc2_core_foundation::CGSize::new(size.0, size.1),
            ));
        }
    })
}

/// `plan` as an image `size` points, in the palette of the appearance it is drawn in; the
/// spacing picture stands on the screen its plan declares.
pub fn thumbnail_image(
    plan: Option<PicturePlan>,
    size: (f64, f64),
    drawn: DrawnValues,
) -> Retained<objc2_app_kit::NSImage> {
    use objc2::AnyThread;
    use objc2_app_kit::NSImage;
    use objc2_foundation::NSData;
    let images = [false, true].map(|dark| {
        let frame = plan.as_ref()?.artwork(&palette_of(dark, &drawn));
        NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(frame.svg().as_bytes()),
        )
    });
    crate::thumbnail::drawn(size, false, move |_| {
        let dark = is_dark(&NSAppearance::currentDrawingAppearance());
        if let Some(image) = &images[usize::from(dark)] {
            image.drawInRect(objc2_core_foundation::CGRect::new(
                objc2_core_foundation::CGPoint::new(0.0, 0.0),
                objc2_core_foundation::CGSize::new(size.0, size.1),
            ));
        }
    })
}

/// The core's proportional monitor diagram as a vector-backed AppKit image.
pub(crate) fn topology_image(node: &ResolvedNode, aspect: f64) -> Retained<objc2_app_kit::NSImage> {
    let size = tessera_ui::toolkit::design_values::DesignValues::monitor_topology_size(aspect);
    preview_image(
        Rc::new(node.clone()),
        size,
        tessera_ui::preview::artwork::Playback::Still,
    )
}

/// The frame of the spacing picture as the plan gives it, in the flipped pixels of the image:
/// the gradient fills the path of the ring, the ring strokes it in the ink of the theme, and the
/// panel strip stands on top when the plan has one.
#[cfg(test)]
fn draw_screen(screen: &ScreenPlan, dark: bool, drawn: &DrawnValues) {
    let place = |shape: RoundRect| rounded(ns_rect(shape.rect), shape.radius);
    let path = place(screen.frame);
    let palette = palette_of(dark, drawn);
    let gradient = screen.gradient;
    let from = system_color(Color::Accent).colorWithAlphaComponent(gradient.start_opacity);
    let to = color(palette.color(gradient.end), gradient.end_opacity);
    if let Some(gradient) =
        NSGradient::initWithStartingColor_endingColor(NSGradient::alloc(), &from, &to)
    {
        // The plan's top left to bottom right diagonal, in the angle of a flipped AppKit view.
        let angle = screen
            .frame
            .rect
            .height
            .atan2(screen.frame.rect.width)
            .to_degrees();
        gradient.drawInBezierPath_angle(&path, angle);
    }
    // A width of 0 is no ring; AppKit would draw a hairline for it.
    if screen.ring_width > 0.0 {
        system_color(Color::Text)
            .colorWithAlphaComponent(screen.ring_opacity)
            .setStroke();
        path.setLineWidth(screen.ring_width);
        path.stroke();
    }
    if let Some(strip) = screen.strip {
        system_color(Color::Text)
            .colorWithAlphaComponent(strip.opacity)
            .setFill();
        place(strip.shape).fill();
    }
}

#[cfg(test)]
mod tests;
