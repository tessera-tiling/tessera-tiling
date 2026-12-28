// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The two pictures of the preferences pages: the layout preview of the Layouts
//! page and the spacing preview of the Spacing page (the layout in use). Both draw the plan
//! `tessera_ui::preview` computes (the very scene the GTK window animates, here at the moments
//! its clock declares) with `NSBezierPath`: the library converts the plan's unit and picks no
//! geometry or colour role; the palette of the window's appearance gives the colours.
#[allow(unsafe_code)]
pub(crate) mod diagram;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use block2::RcBlock;
#[cfg(not(test))]
use objc2::Message;
use objc2::rc::{Retained, Weak};
use objc2::runtime::{AnyObject, ProtocolObject};
#[cfg(test)]
use objc2::{AnyThread, Message};
#[cfg(test)]
use objc2_app_kit::{
    NSAppearance, NSBezierPath, NSColor, NSGradient, NSImageScaling, NSImageView,
    NSViewFrameDidChangeNotification,
};
#[cfg(not(test))]
use objc2_app_kit::{NSAppearance, NSImageScaling, NSImageView, NSViewFrameDidChangeNotification};
#[cfg(test)]
use objc2_core_foundation::CGRect as NSRect;
use objc2_foundation::{NSNotification, NSNotificationCenter, NSObjectProtocol};
use tessera_ui::preferences::pages::previews::picture_plan_settled;
#[cfg(test)]
use tessera_ui::preview::{
    PicturePlan, PreviewColor, PreviewPalette, RoundRect, ScreenPlan, extent, miniature_cells,
    thumbnail_plan,
};
#[cfg(not(test))]
use tessera_ui::preview::{PicturePlan, PreviewPalette, extent, miniature_cells, thumbnail_plan};
use tessera_ui::preview::{fluid_preview_size, preview_is_fluid, preview_width_changed};
use tessera_ui::toolkit::component::{Miniature, MonitorTopology, PreviewFrame};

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

/// What a fluid picture needs from its view: a new picture, the one `plan` gives for a size, each
/// time its width changes (its height follows from the intrinsic size of the picture). The newest
/// call of each view replaces the one before.
fn follow_width(
    view: &NSImageView,
    frame: PreviewFrame,
    drawn: DrawnValues,
    image: impl Fn((f64, f64)) -> Retained<objc2_app_kit::NSImage> + 'static,
) {
    view.setImageScaling(NSImageScaling::ScaleAxesIndependently);
    view.setPostsFrameChangedNotifications(true);
    let weak = Weak::from_retained(&view.retain());
    let drawn_at = Cell::new(0.0);
    let block = RcBlock::new(move |_notification: NonNull<NSNotification>| {
        let Some(view) = weak.load() else { return };
        let width = view.frame().size.width;
        if !preview_width_changed(drawn_at.replace(width), width) {
            return;
        }
        let size = size_in(&view, &frame, &drawn);
        view.setImage(Some(&image(size)));
    });
    // SAFETY: `NSViewFrameDidChangeNotification` is an AppKit constant; the block is `'static`
    // and touches only the main-thread view it holds weakly, on the thread that posts.
    let observer = unsafe {
        NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(
            Some(NSViewFrameDidChangeNotification),
            Some(AsRef::<AnyObject>::as_ref(view)),
            None,
            &block,
        )
    };
    let key = std::ptr::from_ref(view) as usize;
    if let Some(old) = FLUID.with_borrow_mut(|fluid| fluid.insert(key, observer)) {
        // SAFETY: `old` came from `addObserverForName:...` on the default center.
        unsafe {
            NSNotificationCenter::defaultCenter().removeObserver(AsRef::<AnyObject>::as_ref(&*old));
        }
    }
}

/// Shows in `view` the thumbnail of an area's card: the cells of `miniature` with their letters
/// and the badge of the windows left out, as large as the frame declares. A picture that takes the
/// width of its card is drawn again each time that width changes.
pub fn show_miniature(
    view: &NSImageView,
    frame: &PreviewFrame,
    miniature: &Miniature,
    drawn: DrawnValues,
) {
    let cells = miniature_cells(miniature);
    let (hidden, aspect) = (miniature.hidden, miniature.picture_aspect);
    let plan = move |(width, height): (f64, f64)| {
        thumbnail_plan(&cells, hidden, &drawn, width, height, aspect)
    };
    let size = size_in(view, frame, &drawn);
    view.setImage(Some(&thumbnail_image(plan(size), size, drawn)));
    if preview_is_fluid(frame) {
        follow_width(view, *frame, drawn, move |size| {
            thumbnail_image(plan(size), size, drawn)
        });
    }
}

/// Shows in `view` the picture `frame` declares: the settled one at once, and, while the core's
/// clock for it animates (Reduce Motion is read each frame, so the system setting stops it),
/// the picture at the clock's moment on a main-thread timer, one tick each `frame_ms` the clock
/// declares. The timer stops when the view leaves its window, when Reduce Motion turns on, or
/// when the next `show_preview` of the same view takes over.
pub fn show_preview(view: &NSImageView, frame: PreviewFrame, drawn: DrawnValues) {
    if frame.layout.is_none() && frame.spacing.is_none() {
        view.setImage(None);
        return;
    }
    if preview_is_fluid(&frame) {
        follow_width(view, frame, drawn, move |size| {
            preview_image(
                frame,
                size,
                drawn,
                tessera_ui::preview::artwork::Playback::Still,
            )
        });
    }
    let size = size_in(view, &frame, &drawn);
    let settled = picture_plan_settled(&frame, &drawn, size.0, size.1);
    let clock = settled.as_ref().and_then(|plan| plan.clock);
    view.setImage(Some(&preview_image(
        frame,
        size,
        drawn,
        tessera_ui::preview::artwork::Playback::Still,
    )));
    let Some(clock) = clock.filter(|clock| clock.animates(reduce_motion())) else {
        return;
    };

    let key = std::ptr::from_ref(view) as usize;
    let token = TICKING.with_borrow_mut(|ticking| {
        let next = ticking.get(&key).map_or(0, |token| token + 1);
        ticking.insert(key, next);
        next
    });
    // Seen now, not only by a tick: a busy main thread can delay every tick until it has left.
    let mut entered = view.window().is_some();
    let view = Weak::from_retained(&view.retain());
    let start = Instant::now();
    crate::platform::runloop::every(
        Duration::from_millis(u64::from(clock.frame_ms)),
        Box::new(move || {
            let Some(view) = view.load() else {
                return false;
            };
            // A later `show_preview` owns the view now.
            if TICKING.with_borrow(|ticking| ticking.get(&key) != Some(&token)) {
                return false;
            }
            entered |= view.window().is_some();
            let reduced = reduce_motion();
            let left = entered && view.window().is_none();
            let size = size_in(&view, &frame, &drawn);
            if left || !clock.animates(reduced) {
                TICKING.with_borrow_mut(|ticking| ticking.remove(&key));
                if !left {
                    view.setImage(Some(&preview_image(
                        frame,
                        size,
                        drawn,
                        tessera_ui::preview::artwork::Playback::Still,
                    )));
                }
                return false;
            }
            let elapsed = u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX);
            view.setImage(Some(&preview_image(
                frame,
                size,
                drawn,
                tessera_ui::preview::artwork::Playback::At(clock.time_ms(reduced, elapsed)),
            )));
            true
        }),
    );
}

thread_local! {
    /// The newest `show_preview` of each view (by address): the only one whose timer keeps
    /// running.
    static TICKING: RefCell<HashMap<usize, u64>> = RefCell::new(HashMap::new());
    /// The observer of the width of each fluid picture (by address of its view).
    static FLUID: RefCell<HashMap<usize, Retained<ProtocolObject<dyn NSObjectProtocol>>>> =
        RefCell::new(HashMap::new());
}

fn preview_image(
    frame: PreviewFrame,
    size: (f64, f64),
    drawn: DrawnValues,
    playback: tessera_ui::preview::artwork::Playback,
) -> Retained<objc2_app_kit::NSImage> {
    crate::thumbnail::drawn(size, false, move |_| {
        use objc2::AnyThread;
        use objc2_app_kit::{NSImage, NSWorkspace};
        use objc2_foundation::NSData;
        let dark = is_dark(&NSAppearance::currentDrawingAppearance());
        let high_contrast =
            NSWorkspace::sharedWorkspace().accessibilityDisplayShouldIncreaseContrast();
        if let Some(artwork) = frame.artwork(&drawn, dark, high_contrast, size.0, size.1, playback)
        {
            let image = NSImage::initWithData(
                NSImage::alloc(),
                &NSData::with_bytes(artwork.svg().as_bytes()),
            )
            .expect("AppKit must decode the approved artwork");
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
    crate::thumbnail::drawn(size, false, move |_| {
        use objc2::AnyThread;
        use objc2_app_kit::NSImage;
        use objc2_foundation::NSData;

        let Some(plan) = &plan else { return };
        let dark = is_dark(&NSAppearance::currentDrawingAppearance());
        let frame = plan.artwork(&palette_of(dark, &drawn));
        if let Some(image) = NSImage::initWithData(
            NSImage::alloc(),
            &NSData::with_bytes(frame.svg().as_bytes()),
        ) {
            image.drawInRect(objc2_core_foundation::CGRect::new(
                objc2_core_foundation::CGPoint::new(0.0, 0.0),
                objc2_core_foundation::CGSize::new(size.0, size.1),
            ));
        }
    })
}

/// The core's proportional monitor diagram as a vector-backed AppKit image.
pub(crate) fn topology_image(
    topology: MonitorTopology,
    aspect: f64,
) -> Retained<objc2_app_kit::NSImage> {
    let size = tessera_ui::toolkit::design_values::DesignValues::monitor_topology_size(aspect);
    crate::thumbnail::drawn(size, false, move |rect| {
        use tessera_ui::toolkit::names::ColorScheme;
        use tessera_ui::toolkit::paint::paint_monitor_topology;

        let dark = is_dark(&NSAppearance::currentDrawingAppearance());
        let scheme = if dark {
            ColorScheme::Dark
        } else {
            ColorScheme::Light
        };
        let mut painter = crate::hud::AppKitVectorPainter::new();
        paint_monitor_topology(
            &mut painter,
            &topology,
            rect.size.width,
            rect.size.height,
            &crate::preferences::style::AppKitThemePalette,
            scheme,
        );
    })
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
