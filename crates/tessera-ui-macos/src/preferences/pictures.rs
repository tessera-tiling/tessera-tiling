// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! Layout, spacing and monitor pictures rendered from neutral artwork in the current appearance.

use std::cell::RefCell;
#[cfg(test)]
use std::rc::Rc;
use std::time::Duration;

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
use tessera_ui::preview::fluid_preview_size;
#[cfg(test)]
use tessera_ui::preview::{
    PicturePlan, PreviewColor, PreviewPalette, RoundRect, ScreenPlan, extent,
};
#[cfg(not(test))]
use tessera_ui::preview::{PicturePlan, PreviewPalette, extent};
use tessera_ui::toolkit::component::PreviewFrame;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};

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

pub(crate) struct PreparedPicture {
    ticket: u64,
    size: (f64, f64),
    frame: Option<(
        tessera_ui::thumbnail::Thumbnail,
        tessera_ui::preview::artwork::PictureReservation,
        u32,
        u32,
        u32,
        bool,
    )>,
}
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
pub(crate) fn bitmap_image(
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

/// The sizes, in points, the player of `view` was told, oldest first.
#[cfg(debug_assertions)]
pub fn picture_sizes_told_for_native_test(view: &NSImageView) -> Vec<(f64, f64)> {
    view.downcast_ref::<crate::peers::picture::PictureView>()
        .map(|picture| picture.ivars().told_log.borrow().clone())
        .unwrap_or_default()
}

pub fn picture_timer_is_scheduled_for_native_test(view: &NSImageView) -> bool {
    view.downcast_ref::<crate::peers::picture::PictureView>()
        .is_some_and(|picture| picture.ivars().timer.borrow().is_some())
}

#[cfg(debug_assertions)]
pub fn set_picture_scale_for_native_test(view: &NSImageView, scale: f64) {
    if let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>() {
        picture.ivars().scale_override.set(Some(scale));
        picture_input_changed(
            picture,
            tessera_ui::preview::artwork::PictureEvent::ScaleChanged,
        );
    }
}

#[cfg(debug_assertions)]
pub fn set_picture_time_for_native_test(view: &NSImageView, now_ms: u64) {
    if let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>() {
        picture.ivars().clock_override.set(Some(now_ms));
    }
}

#[cfg(debug_assertions)]
pub fn set_picture_visibility_for_native_test(
    view: &NSImageView,
    detached: bool,
    unoccluded: bool,
) {
    if let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>() {
        picture
            .ivars()
            .visibility_override
            .set(Some((detached, unoccluded)));
        picture_occlusion_changed(picture);
        picture_visibility_changed(picture);
    }
}

#[cfg(debug_assertions)]
pub fn set_picture_occlusion_for_native_test(view: &NSImageView, visible: bool) {
    if let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>() {
        picture_input_changed(
            picture,
            tessera_ui::preview::artwork::PictureEvent::Occlusion { visible },
        );
    }
}

fn picture_scale(view: &NSImageView) -> f64 {
    #[cfg(debug_assertions)]
    if let Some(scale) = view
        .downcast_ref::<crate::peers::picture::PictureView>()
        .and_then(|picture| picture.ivars().scale_override.get())
    {
        return scale;
    }
    view.window()
        .map_or(1.0, |window| window.backingScaleFactor())
}

pub(crate) fn picture_visibility_changed(view: &crate::peers::picture::PictureView) {
    let window = view.window();
    #[cfg(debug_assertions)]
    if window.is_some() {
        view.ivars().entered.set(true);
    }
    #[cfg(debug_assertions)]
    let simulated = !view.ivars().entered.get()
        && view
            .ivars()
            .visibility_override
            .get()
            .is_some_and(|(detached, _)| detached);
    #[cfg(not(debug_assertions))]
    let simulated = false;
    let attached = window.is_some() || simulated;
    let visible = attached
        && !view.isHiddenOrHasHiddenAncestor()
        && window.as_ref().is_none_or(|window| window.isVisible());
    picture_input_changed(
        view,
        tessera_ui::preview::artwork::PictureEvent::Visibility { visible, attached },
    );
}

pub(crate) fn picture_occlusion_changed(view: &crate::peers::picture::PictureView) {
    #[cfg(debug_assertions)]
    let override_visible = view
        .ivars()
        .visibility_override
        .get()
        .map(|(_, visible)| visible);
    #[cfg(not(debug_assertions))]
    let override_visible: Option<bool> = None;
    let visible = override_visible.unwrap_or_else(|| {
        view.window().is_some_and(|window| {
            window
                .occlusionState()
                .contains(objc2_app_kit::NSWindowOcclusionState::Visible)
        })
    });
    picture_input_changed(
        view,
        tessera_ui::preview::artwork::PictureEvent::Occlusion { visible },
    );
}

pub(crate) fn picture_input_changed(
    view: &crate::peers::picture::PictureView,
    event: tessera_ui::preview::artwork::PictureEvent,
) {
    use tessera_ui::preview::artwork::PictureEvent;
    if matches!(
        event,
        PictureEvent::SourceChanged | PictureEvent::ScaleChanged | PictureEvent::ThemeChanged
    ) {
        let node = view.ivars().node.borrow().clone();
        if let Some(node) = node {
            show_picture(view, &node);
        }
        return;
    }
    let action = view.ivars().player.borrow_mut().event(view.now_ms(), event);
    apply_picture_action(view, action);
}

/// Shows the prepared picture when the worker has sent it; never waits for the worker.
fn take_ready_picture(view: &crate::peers::picture::PictureView) -> bool {
    use tessera_ui::preview::artwork::PictureEvent;
    let ivars = view.ivars();
    let result = ivars
        .receiver
        .borrow()
        .as_ref()
        .and_then(|receiver| receiver.try_recv().ok());
    let Some(prepared) = result else {
        return false;
    };
    ivars.receiver.borrow_mut().take();
    let rendered = prepared.frame.and_then(
        |(pixels, reservation, duration_ms, loop_ms, frame_ms, letters_pending)| {
            Some((
                bitmap_image(pixels, prepared.size)?,
                reservation,
                duration_ms,
                loop_ms,
                frame_ms,
                letters_pending,
            ))
        },
    );
    let event = match &rendered {
        Some((_, _, duration_ms, loop_ms, frame_ms, letters_pending)) => PictureEvent::Prepared {
            ticket: prepared.ticket,
            duration_ms: *duration_ms,
            loop_ms: *loop_ms,
            frame_ms: *frame_ms,
            letters_pending: *letters_pending,
        },
        None => PictureEvent::Failed {
            ticket: prepared.ticket,
        },
    };
    let next = ivars.player.borrow_mut().event(view.now_ms(), event);
    if next.show.is_some() {
        if let Some((image, _reservation, _, _, _, _)) = rendered {
            view.setImage(Some(&image));
        }
    } else {
        drop(rendered);
    }
    apply_picture_action(view, next);
    true
}

/// An empty place takes its picture with the draw it is about to make: the timer that fetches it
/// runs only after the main thread has drawn the page.
pub(crate) fn picture_will_draw(view: &crate::peers::picture::PictureView) {
    if view.image().is_none() {
        take_ready_picture(view);
    }
}

fn apply_picture_action(
    view: &crate::peers::picture::PictureView,
    action: tessera_ui::preview::artwork::PictureAction,
) {
    use tessera_ui::preview::artwork::{
        PictureBudget, PictureBudgetRequest, PictureEvent, PictureQueue,
    };
    let ivars = view.ivars();
    if action.clear {
        view.setImage(None);
    }
    if action.drop {
        if let Some(timer) = ivars.timer.borrow_mut().take() {
            timer.cancel();
        }
        ivars.budget_wait.borrow_mut().take();
        ivars.budget_wake.borrow_mut().take();
    }
    if action.drop || action.discard_non_visible {
        ivars.receiver.borrow_mut().take();
    }
    if let Some((ticket, playback)) = action.prepare {
        let (spec, cancel) = {
            let player = ivars.player.borrow();
            (
                player
                    .spec()
                    .expect("preparation requires picture input")
                    .clone(),
                player.cancellation(),
            )
        };
        let bytes = match playback {
            tessera_ui::preview::artwork::Playback::Still => spec.still_bytes,
            tessera_ui::preview::artwork::Playback::At(_) => spec.frame_bytes,
        }
        .expect("player checked picture size");
        let budget = PictureBudget::shared();
        let reservation = if let Some(reservation) = budget.reserve(bytes) {
            reservation
        } else {
            let weak = Weak::from_retained(&view.retain());
            let registration = crate::platform::runloop::register_wake(
                &crate::platform::fault::NoFaults,
                Box::new(move || {
                    if let Some(view) = weak.load() {
                        view.ivars().budget_wait.borrow_mut().take();
                        view.ivars().budget_wake.borrow_mut().take();
                        picture_input_changed(&view, PictureEvent::BudgetAvailable { ticket });
                    }
                    false
                }),
            );
            let Ok((registration, trigger)) = registration else {
                let next = ivars
                    .player
                    .borrow_mut()
                    .event(view.now_ms(), PictureEvent::Failed { ticket });
                apply_picture_action(view, next);
                return;
            };
            match budget.reserve_or_wait(bytes, move || trigger.trigger()) {
                Some(PictureBudgetRequest::Reserved(reservation)) => reservation,
                Some(PictureBudgetRequest::Waiting(wait)) => {
                    *ivars.budget_wait.borrow_mut() = Some(wait);
                    *ivars.budget_wake.borrow_mut() = Some(registration);
                    let next = ivars
                        .player
                        .borrow_mut()
                        .event(view.now_ms(), PictureEvent::BudgetBlocked { ticket });
                    apply_picture_action(view, next);
                    return;
                }
                None => {
                    let next = ivars
                        .player
                        .borrow_mut()
                        .event(view.now_ms(), PictureEvent::Failed { ticket });
                    apply_picture_action(view, next);
                    return;
                }
            }
        };
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        *ivars.receiver.borrow_mut() = Some(receive);
        let work_cancel = cancel.clone();
        #[cfg(debug_assertions)]
        let gate = TEST_GATE.with_borrow_mut(Option::take);
        let submitted = PictureQueue::shared()
            .submit(
                cancel,
                move || {
                    let frame = (|| {
                        let frame =
                            spec.source
                                .artwork(tessera_ui::preview::artwork::PictureContext {
                                    playback,
                                    ..spec.context
                                })?;
                        if work_cancel.is_cancelled() {
                            return None;
                        }
                        let mut pixels = frame.raster(spec.pixels.0, spec.pixels.1)?;
                        for [r, g, b, a] in pixels.rgba.as_chunks_mut::<4>().0 {
                            for channel in [r, g, b] {
                                *channel =
                                    ((u16::from(*channel) * u16::from(*a) + 127) / 255) as u8;
                            }
                        }
                        Some((
                            pixels,
                            reservation,
                            frame.duration_ms,
                            frame.loop_ms,
                            frame.frame_ms,
                            frame.letters_pending,
                        ))
                    })();
                    #[cfg(debug_assertions)]
                    if let Some((started, release)) = gate {
                        let _ = started.send(());
                        let _ = release.recv();
                    }
                    PreparedPicture {
                        ticket,
                        size: spec.context.size,
                        frame,
                    }
                },
                move |prepared| {
                    let _ = send.try_send(prepared.unwrap_or(PreparedPicture {
                        ticket,
                        size: (0.0, 0.0),
                        frame: None,
                    }));
                },
            )
            .is_ok();
        let event = if submitted {
            PictureEvent::Queued { ticket }
        } else {
            PictureEvent::Busy { ticket }
        };
        let next = ivars.player.borrow_mut().event(view.now_ms(), event);
        apply_picture_action(view, next);
    }
    if let Some(delay) = action.wake_ms {
        if let Some(timer) = ivars.timer.borrow_mut().take() {
            timer.cancel();
        }
        let weak = Weak::from_retained(&view.retain());
        let timer = crate::platform::runloop::once_after(
            Duration::from_millis(delay),
            Box::new(move || {
                let Some(view) = weak.load() else {
                    return;
                };
                view.ivars().timer.borrow_mut().take();
                if !take_ready_picture(&view) {
                    picture_input_changed(&view, PictureEvent::Wake);
                }
            }),
        );
        *ivars.timer.borrow_mut() = Some(timer);
    }
}

/// The size, in points, at which `picture` draws `node` in the frame it has now.
fn picture_size(picture: &crate::peers::picture::PictureView, node: &ResolvedNode) -> (f64, f64) {
    let frame = if node.monitor_topology.is_some() {
        None
    } else {
        node.preview
    };
    let drawn = *node.drawn;
    let fixed_size = if let Some(topology) = &node.monitor_topology {
        let aspect = node
            .preview
            .as_ref()
            .map_or_else(|| topology.aspect(), |frame| frame.aspect);
        tessera_ui::toolkit::design_values::DesignValues::monitor_topology_size(aspect)
    } else {
        node.diagram.as_ref().map_or_else(
            // A miniature takes the frame the core resolved for it, else the notice's box.
            || match node.position {
                Position::Frame(frame) => (f64::from(frame.width), f64::from(frame.height)),
                Position::Container(_) => (
                    f64::from(drawn.hud.thumbnail_width),
                    f64::from(drawn.hud.thumbnail_height()),
                ),
            },
            |diagram| (f64::from(diagram.width), f64::from(diagram.height)),
        )
    };
    frame
        .as_ref()
        .map_or(fixed_size, |frame| size_in(picture, frame, &drawn))
}

/// `picture` has another frame. It answers a layout with the height it needs there; its player
/// hears of it only when the frame is one to draw in, and only if the picture has another size.
pub(crate) fn picture_resized(picture: &crate::peers::picture::PictureView) {
    let Some(node) = picture.ivars().node.borrow().clone() else {
        return;
    };
    let size = picture_size(picture, &node);
    if crate::peers::picture::measuring() || picture.ivars().told.get() == Some(size) {
        picture.set_picture_size(size);
        return;
    }
    show_picture(picture, &node);
}

pub fn show_picture(view: &NSImageView, node: &ResolvedNode) {
    use tessera_ui::preview::artwork::{
        PictureContext, PictureEvent, PictureSource, PictureSpec, Playback,
    };
    let Some(picture) = view.downcast_ref::<crate::peers::picture::PictureView>() else {
        return;
    };
    let size = picture_size(picture, node);
    *picture.ivars().node.borrow_mut() = Some(node.clone());
    picture.set_picture_size(size);
    if picture.ivars().told.replace(Some(size)) != Some(size) {
        #[cfg(debug_assertions)]
        picture.ivars().told_log.borrow_mut().push(size);
    }
    let scale = picture_scale(view);
    let pixels = (
        (size.0 * scale).round() as u32,
        (size.1 * scale).round() as u32,
    );
    let bytes = tessera_ui::preview::artwork::picture_preparation_bytes(pixels.0, pixels.1, false);
    view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
    picture_input_changed(
        picture,
        PictureEvent::Input(Box::new(PictureSpec {
            source: PictureSource::of(node),
            context: PictureContext {
                dark: is_dark(&view.effectiveAppearance()),
                high_contrast: objc2_app_kit::NSWorkspace::sharedWorkspace()
                    .accessibilityDisplayShouldIncreaseContrast(),
                size,
                playback: Playback::Still,
            },
            pixels,
            reduced_motion: reduce_motion(),
            still_bytes: bytes,
            frame_bytes: bytes,
        })),
    );
    picture_visibility_changed(picture);
}

#[cfg(test)]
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

#[cfg(test)]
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
