// SPDX-License-Identifier: GPL-3.0-or-later
//! What a drawing area of a diagram or a preview node paints. The node declares the picture
//! (the strokes of a diagram, the layout a preview shows, the spacing, the cells of a card).
//! This peer part holds that declaration, the picture clock, and the area size. The painters of
//! [`layout_preview`](super::layout_preview) and [`row_diagram`](super::row_diagram) turn it
//! into Cairo strokes.
//!
//! Respects desktop motion settings: when animations run, a timer ticks at the interval the
//! picture clock declares and queues a redraw. When motion is off, the settled arrangement is
//! drawn statically with no timer.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::EnvironmentAppearance;
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preferences::pages::previews::picture_plan;
use tessera_ui::preview::{PictureClock, effective_preview_cap, extent, screen_frame_height};
use tessera_ui::toolkit::component::{Miniature, PreviewFrame};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::ResolvedNode;

pub use crate::preferences::chrome::column::ColumnLayout;

/// What the node of the area declares now, and the animation clock from its plan.
pub struct Held {
    /// The drawn values of the realization, set by the first [`Picture::update`]; the painters
    /// read every size, stroke and colour from them.
    pub drawn: Option<Rc<DrawnValues>>,
    pub diagram: Option<DiagramGeometry>,
    pub frame: Option<PreviewFrame>,
    pub miniature: Option<Miniature>,
    /// The animation clock that [`picture_plan`] declares for the active frame.
    pub clock: Option<PictureClock>,
    pub started: Instant,
    pub time_ms: u32,
    pub animations: bool,
    pub tick: Option<glib::SourceId>,
    /// Whether the window is in its compact form: a capped picture then fills the page.
    pub compact: bool,
    cache: Rc<RefCell<Option<super::cache::PreviewCache>>>,
    node: Option<ResolvedNode>,
}

/// The drawing area of a diagram or a preview node and what it paints.
pub struct Picture {
    pub area: gtk4::DrawingArea,
    pub held: Rc<RefCell<Held>>,
}

/// A [`Picture`] the owner of the window holds without keeping it alive.
pub struct WeakPicture {
    pub area: glib::WeakRef<gtk4::DrawingArea>,
    pub held: std::rc::Weak<RefCell<Held>>,
}

impl WeakPicture {
    pub fn upgrade(&self) -> Option<Picture> {
        Some(Picture {
            area: self.area.upgrade()?,
            held: self.held.upgrade()?,
        })
    }
}

/// Decides whether preview animations may run.
///
/// `reduced_motion` is the nick of `gtk-interface-reduced-motion` when the running GTK
/// exposes it (GTK 4.22+). On older GTK the property is absent, so `gtk-enable-animations`
/// is the only signal and the fallback is applied.
pub fn animations_allowed(enable_animations: bool, reduced_motion: Option<&str>) -> bool {
    enable_animations && reduced_motion != Some("reduce")
}

/// Whether the animation tick may run for `clock` under the current motion setting.
pub fn tick_allowed(animations_enabled: bool, clock: Option<PictureClock>) -> bool {
    clock.is_some_and(|clock| clock.animates(!animations_enabled))
}

/// Reads the animation clock that [`picture_plan`] declares for `frame`.
pub fn frame_clock(frame: &PreviewFrame, drawn: &DrawnValues) -> Option<PictureClock> {
    let (width, height) = extent(frame, drawn);
    picture_plan(frame, drawn, width, height, 0).and_then(|plan| plan.clock)
}

/// Checks whether GTK animations are currently enabled in the system/settings.
pub fn are_animations_enabled() -> bool {
    gtk4::Settings::default().is_none_or(|settings| {
        let reduced_motion = settings
            .find_property("gtk-interface-reduced-motion")
            .and_then(|_| {
                glib::EnumValue::from_value(
                    &settings.property_value("gtk-interface-reduced-motion"),
                )
                .map(|(_, value)| value.nick().to_owned())
            });
        animations_allowed(
            settings.is_gtk_enable_animations(),
            reduced_motion.as_deref(),
        )
    })
}

impl Held {
    #[cfg(test)]
    pub(super) fn has_prepared_frame(&self) -> bool {
        self.cache
            .borrow()
            .as_ref()
            .is_some_and(|cache| cache.at(self.paint_time_ms()).is_some())
    }

    /// Returns the moment in milliseconds that the current frame paints.
    pub fn paint_time_ms(&self) -> u32 {
        self.clock.map_or(0, |clock| {
            clock.time_ms(!self.animations, u64::from(self.time_ms))
        })
    }
}

/// The frame's width cap limits the holder, without imposing a minimum on its parent.
#[allow(clippy::cast_possible_truncation)]
pub fn cap_width(area: &gtk4::DrawingArea, held: &Held) {
    let frame = held.frame.as_ref();
    let spacing = frame.is_some_and(|frame| frame.spacing.is_some());
    let cap = frame.and_then(|frame| effective_preview_cap(frame, held.compact));
    if let Some(layout) = area
        .parent()
        .and_then(|parent| parent.layout_manager())
        .and_downcast::<ColumnLayout>()
    {
        // Where a capped picture narrower than its holder sits is the node's (`centered`).
        layout.set_widest(cap.map_or(i32::MAX, |width| width.max(0.0).round() as i32));
        layout.set_relaxed(cap.is_some());
    }
    // A diagram has no frame: it keeps the width and the place its peer gave it.
    if frame.is_none() {
        return;
    }
    area.set_halign(gtk4::Align::Fill);
    area.set_content_width(0);
    if spacing {
        area.set_vexpand(false);
        area.set_valign(gtk4::Align::Start);
    }
}

pub fn paint(
    held: &Held,
    area: &gtk4::DrawingArea,
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
) {
    if held.drawn.is_none() {
        return;
    }
    let dark = crate::preferences::style::is_dark(area);
    if let Some(node) = &held.node {
        let scale = area.scale_factor().max(1) as u32;
        let size = (
            (width.round() as u32).saturating_mul(scale),
            (height.round() as u32).saturating_mul(scale),
        );
        let context = tessera_ui::preview::artwork::PictureContext {
            dark,
            high_contrast: crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast(),
            size: (width, height),
            playback: tessera_ui::preview::artwork::Playback::Still,
        };
        let animated = tick_allowed(held.animations, held.clock);
        let mut cache = held.cache.borrow_mut();
        if cache
            .as_ref()
            .is_none_or(|old| !old.matches(node, held.compact, context, size, animated))
        {
            *cache = Some(super::cache::PreviewCache::prepare(
                node,
                held.compact,
                context,
                size,
                animated,
                area,
                Rc::downgrade(&held.cache),
            ));
        }
        if let Some(surface) = cache
            .as_ref()
            .and_then(|prepared| prepared.at(held.paint_time_ms()))
        {
            super::layout_preview::draw_artwork_surface(cr, surface, width, height);
        }
    }
}

/// Starts the frame timer that drives the animation when the clock and settings allow it.
pub fn start_tick(held: &Rc<RefCell<Held>>, area: &gtk4::DrawingArea) {
    let mut now = held.borrow_mut();
    if now.tick.is_some() || !tick_allowed(now.animations, now.clock) {
        return;
    }
    let Some(clock) = now.clock else {
        return;
    };
    now.started = Instant::now();
    now.time_ms = clock.time_ms(!now.animations, 0);
    let weak = Rc::downgrade(held);
    let weak_area = area.downgrade();
    let interval = clock.frame_interval();
    let id = glib::timeout_add_local(interval, move || {
        let Some(held) = weak.upgrade() else {
            return glib::ControlFlow::Break;
        };
        let Some(area) = weak_area.upgrade() else {
            held.borrow_mut().tick = None;
            return glib::ControlFlow::Break;
        };
        let mut now = held.borrow_mut();
        let fallback = now
            .cache
            .borrow()
            .as_ref()
            .is_some_and(super::cache::PreviewCache::is_animation_fallback);
        if fallback {
            now.tick = None;
            return glib::ControlFlow::Break;
        }
        if now
            .cache
            .borrow()
            .as_ref()
            .is_none_or(super::cache::PreviewCache::is_preparing_animation)
        {
            now.started = Instant::now();
            return glib::ControlFlow::Continue;
        }
        let Some(current_clock) = now.clock.filter(|c| tick_allowed(now.animations, Some(*c)))
        else {
            now.tick = None;
            return glib::ControlFlow::Break;
        };
        let elapsed = u64::try_from(now.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        now.time_ms = current_clock.time_ms(!now.animations, elapsed);
        drop(now);
        area.queue_draw();
        glib::ControlFlow::Continue
    });
    now.tick = Some(id);
}

pub fn stop_tick(held: &Rc<RefCell<Held>>) {
    if let Some(id) = held.borrow_mut().tick.take() {
        id.remove();
    }
}

impl Picture {
    /// Dresses `area` to paint what its node declares; [`Picture::update`] hands it each
    /// state of the node.
    pub fn new(area: gtk4::DrawingArea) -> Self {
        area.add_css_class(tessera_ui_tables::gtk::PREVIEW_ACCENT_CLASS);
        let held = Rc::new(RefCell::new(Held {
            drawn: None,
            diagram: None,
            frame: None,
            miniature: None,
            clock: None,
            started: Instant::now(),
            time_ms: 0,
            animations: are_animations_enabled(),
            tick: None,
            compact: false,
            cache: Rc::new(RefCell::new(None)),
            node: None,
        }));
        {
            let held = Rc::clone(&held);
            area.set_draw_func(move |area, cr, width, height| {
                if width > 0 && height > 0 {
                    paint(
                        &held.borrow(),
                        area,
                        cr,
                        f64::from(width),
                        f64::from(height),
                    );
                }
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_resize(move |area, width, _| {
                let current = held.borrow();
                // Keep the picture's aspect as its allocated width changes.
                if let Some(frame) = current.frame.as_ref().filter(|f| f.spacing.is_none()) {
                    let wanted = (f64::from(width) * frame.aspect).round() as i32;
                    if area.content_height() != wanted {
                        // Set during the allocation, the new height is lost to a parent
                        // that already measured the stacked (compact) column.
                        let weak = area.downgrade();
                        glib::idle_add_local_once(move || {
                            if let Some(area) = weak.upgrade() {
                                area.set_content_height(wanted);
                            }
                        });
                    }
                }
                current.cache.borrow_mut().take();
                drop(current);
                if area.is_mapped() {
                    start_tick(&held, area);
                }
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_map(move |area| start_tick(&held, area));
        }
        {
            let held = Rc::clone(&held);
            area.connect_unmap(move |_| {
                stop_tick(&held);
                held.borrow().cache.borrow_mut().take();
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_destroy(move |_| {
                stop_tick(&held);
                held.borrow().cache.borrow_mut().take();
            });
        }
        if let Some(settings) = gtk4::Settings::default() {
            let mut listeners = Vec::new();
            for property in [
                "gtk-enable-animations",
                "gtk-interface-reduced-motion",
                "gtk-application-prefer-dark-theme",
                "gtk-interface-color-scheme",
                "gtk-theme-name",
            ] {
                if settings.find_property(property).is_none() {
                    continue;
                }
                let weak_area = area.downgrade();
                let weak_held = Rc::downgrade(&held);
                listeners.push(settings.connect_notify_local(Some(property), move |_, _| {
                    let (Some(area), Some(held)) = (weak_area.upgrade(), weak_held.upgrade())
                    else {
                        return;
                    };
                    let enabled = are_animations_enabled();
                    held.borrow_mut().animations = enabled;
                    held.borrow().cache.borrow_mut().take();
                    if enabled && area.is_mapped() {
                        start_tick(&held, &area);
                    } else {
                        stop_tick(&held);
                    }
                    area.queue_draw();
                }));
            }
            // The settings outlive the widget, so its listeners go with it.
            let listeners = RefCell::new(listeners);
            area.connect_destroy(move |_| {
                for listener in listeners.take() {
                    settings.disconnect(listener);
                }
            });
        }
        Self { area, held }
    }

    /// Moves the picture to the compact form of its window, or back to the wide one.
    pub fn set_compact(&self, compact: bool) {
        let changed = self.held.borrow().compact != compact;
        self.held.borrow_mut().compact = compact;
        cap_width(&self.area, &self.held.borrow());
        if changed {
            self.area.queue_resize();
        }
    }

    /// A handle that does not keep the picture alive.
    pub fn downgrade(&self) -> WeakPicture {
        WeakPicture {
            area: self.area.downgrade(),
            held: Rc::downgrade(&self.held),
        }
    }

    /// Takes what `node` declares now, sizes the area for it and draws it again.
    #[allow(clippy::cast_possible_truncation)]
    pub fn update(&self, node: &ResolvedNode) {
        // A picture the tree marks decorative (beside the name of its layout) and one that
        // declares nothing to draw are decoration, not unnamed images.
        let blank = node.diagram.is_none() && node.preview.is_none();
        self.area
            .update_state(&[gtk4::accessible::State::Hidden(blank || node.decorative)]);
        let restart_tick = {
            let mut held = self.held.borrow_mut();
            let frame_changed = held.frame.as_ref().map(|f| (f.layout, f.windows))
                != node.preview.as_ref().map(|f| (f.layout, f.windows));
            let next_clock = node
                .preview
                .as_ref()
                .and_then(|frame| frame_clock(frame, &node.drawn));
            let clock_changed = held.clock != next_clock;
            if frame_changed
                || clock_changed
                || held.drawn.as_deref() != Some(node.drawn.as_ref())
                || held.miniature != node.miniature
                || held.diagram != node.diagram
                || held
                    .cache
                    .borrow()
                    .as_ref()
                    .is_some_and(|cache| !cache.matches_node(node, held.compact))
            {
                held.cache.borrow_mut().take();
            }
            held.drawn = Some(Rc::clone(&node.drawn));
            held.diagram.clone_from(&node.diagram);
            held.frame.clone_from(&node.preview);
            held.miniature.clone_from(&node.miniature);
            held.node = Some(node.clone());
            if frame_changed || clock_changed {
                held.clock = next_clock;
                held.started = Instant::now();
                held.time_ms = next_clock.map_or(0, |clock| clock.time_ms(!held.animations, 0));
            }
            clock_changed
        };
        if let Some(spacing) = node
            .preview
            .as_ref()
            .and_then(|frame| frame.spacing.as_ref())
        {
            self.area.add_css_class("spacing-preview");
            spacing_layout::install(&self.area, spacing.menu_bar, &node.drawn);
        } else if self
            .area
            .layout_manager()
            .is_some_and(|layout| layout.is::<spacing_layout::SpacingLayout>())
        {
            self.area.set_layout_manager(None::<gtk4::LayoutManager>);
            self.area.remove_css_class("spacing-preview");
        }
        if let Some(frame) = node.preview.as_ref().filter(|f| f.spacing.is_none()) {
            // GtkDiagram::update resets height, and unchanged allocations do not resize.
            let width = if self.area.width() > 0 {
                f64::from(self.area.width())
            } else {
                frame.cap_width.unwrap_or(0.0)
            };
            if width > 0.0 {
                self.area
                    .set_content_height((width * frame.aspect).round() as i32);
            }
        }
        cap_width(&self.area, &self.held.borrow());
        if restart_tick {
            stop_tick(&self.held);
        }
        if self.area.is_mapped() {
            start_tick(&self.held, &self.area);
        } else {
            stop_tick(&self.held);
        }
        self.area.queue_draw();
    }
}

/// Measure the screen before the column places the following heading. Changing
/// content height on idle after allocation exposes an intermediate frame whose
/// text can survive GTK's incremental repaint. ColumnLayout already caps width.
mod spacing_layout {
    use super::*;
    use gtk4::subclass::prelude::*;

    mod imp {
        use super::*;

        #[derive(Default)]
        pub struct SpacingLayout {
            pub(super) screen: std::cell::OnceCell<(bool, Rc<DrawnValues>)>,
        }

        #[glib::object_subclass]
        impl ObjectSubclass for SpacingLayout {
            const NAME: &'static str = "TesseraSpacingLayout";
            type Type = super::SpacingLayout;
            type ParentType = gtk4::LayoutManager;
        }

        impl ObjectImpl for SpacingLayout {}

        impl LayoutManagerImpl for SpacingLayout {
            fn request_mode(&self, _: &gtk4::Widget) -> gtk4::SizeRequestMode {
                gtk4::SizeRequestMode::HeightForWidth
            }

            fn measure(
                &self,
                _: &gtk4::Widget,
                orientation: gtk4::Orientation,
                for_size: i32,
            ) -> (i32, i32, i32, i32) {
                let height = if orientation == gtk4::Orientation::Vertical && for_size > 0 {
                    let (panel, drawn) = self.screen.get().expect("installed screen");
                    screen_frame_height(for_size, *panel, drawn)
                } else {
                    0
                };
                (height, height, -1, -1)
            }

            // A drawing area has no children to allocate.
            fn allocate(&self, _: &gtk4::Widget, _: i32, _: i32, _: i32) {}
        }
    }

    glib::wrapper! {
        pub struct SpacingLayout(ObjectSubclass<imp::SpacingLayout>) @extends gtk4::LayoutManager;
    }

    pub(super) fn install(area: &gtk4::DrawingArea, panel: bool, drawn: &Rc<DrawnValues>) {
        if let Some(current) = area.layout_manager().and_downcast::<SpacingLayout>()
            && let Some((previous, values)) = current.imp().screen.get()
            && *previous == panel
            && Rc::ptr_eq(values, drawn)
        {
            return;
        }
        let layout: SpacingLayout = glib::Object::new();
        layout
            .imp()
            .screen
            .get_or_init(|| (panel, Rc::clone(drawn)));
        area.set_layout_manager(Some(layout));
    }
}
