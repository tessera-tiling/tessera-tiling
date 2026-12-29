// SPDX-License-Identifier: GPL-3.0-or-later
//! The drawing area for a node's picture. Playback is controlled by `tessera-ui`.

use std::cell::RefCell;
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use tessera_ui::EnvironmentAppearance;
use tessera_ui::preferences::diagram::DiagramGeometry;
use tessera_ui::preview::artwork::{
    PictureContext, PictureEvent, PictureSource, PictureSpec, Playback,
};
use tessera_ui::preview::{effective_preview_cap, screen_frame_height};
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
    pub animations: bool,
    /// Whether the window is in its compact form: a capped picture then fills the page.
    pub compact: bool,
    cache: Rc<RefCell<super::cache::Driver>>,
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

#[cfg(test)]
impl Held {
    pub(super) fn has_prepared_frame(&self) -> bool {
        self.cache.borrow().surface().is_some()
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

fn refresh(held: &Held, area: &gtk4::DrawingArea, width: f64, height: f64) {
    let Some(node) = &held.node else {
        super::cache::event(&held.cache, area, PictureEvent::Empty);
        return;
    };
    let mut node = node.clone();
    node.compact = held.compact;
    let scale = area.scale_factor().max(1) as u32;
    let pixels = (
        (width.round() as u32).saturating_mul(scale),
        (height.round() as u32).saturating_mul(scale),
    );
    let bytes = tessera_ui::preview::artwork::picture_preparation_bytes(pixels.0, pixels.1, false);
    super::cache::input(
        &held.cache,
        area,
        PictureSpec {
            source: PictureSource::of(&node),
            context: PictureContext {
                dark: crate::preferences::style::is_dark(area),
                high_contrast: crate::preferences::GtkEnvironmentAppearance.prefers_high_contrast(),
                size: (width, height),
                playback: Playback::Still,
            },
            pixels,
            reduced_motion: !held.animations,
            still_bytes: bytes,
            frame_bytes: bytes,
        },
    );
}

pub fn paint(
    held: &Held,
    area: &gtk4::DrawingArea,
    cr: &gtk4::cairo::Context,
    width: f64,
    height: f64,
) {
    refresh(held, area, width, height);
    if let Some(surface) = held.cache.borrow().surface() {
        super::layout_preview::draw_artwork_surface(cr, surface, width, height);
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
            animations: are_animations_enabled(),
            compact: false,
            cache: Rc::new(RefCell::new(super::cache::Driver::default())),
            node: None,
        }));
        {
            let held = Rc::clone(&held);
            area.set_draw_func(move |area, cr, width, height| {
                if width > 0 && height > 0 {
                    tracing::trace!(target: "tessera_ui_gtk_toolkit::picture_draw", "picture draw");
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
            area.connect_resize(move |area, width, height| {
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
                if width > 0 && height > 0 {
                    refresh(&current, area, f64::from(width), f64::from(height));
                }
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_notify_local(Some("scale-factor"), move |area, _| {
                if area.width() > 0 && area.height() > 0 {
                    refresh(
                        &held.borrow(),
                        area,
                        f64::from(area.width()),
                        f64::from(area.height()),
                    );
                }
                area.queue_draw();
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_map(move |area| {
                super::cache::event(
                    &held.borrow().cache,
                    area,
                    PictureEvent::Visibility {
                        visible: true,
                        attached: true,
                    },
                );
                area.queue_draw();
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_unmap(move |area| {
                super::cache::event(
                    &held.borrow().cache,
                    area,
                    PictureEvent::Visibility {
                        visible: false,
                        attached: false,
                    },
                );
            });
        }
        {
            let held = Rc::clone(&held);
            area.connect_destroy(move |area| {
                super::cache::event(
                    &held.borrow().cache,
                    area,
                    PictureEvent::Visibility {
                        visible: false,
                        attached: false,
                    },
                );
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
                    super::cache::event(
                        &held.borrow().cache,
                        &area,
                        PictureEvent::MotionChanged(!enabled),
                    );
                    if area.width() > 0 && area.height() > 0 {
                        refresh(
                            &held.borrow(),
                            &area,
                            f64::from(area.width()),
                            f64::from(area.height()),
                        );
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

    #[cfg(feature = "test-support")]
    pub(crate) fn set_test_time(&self, now: u64) {
        super::cache::set_test_time(&self.held.borrow().cache, &self.area, now);
    }

    /// Moves the picture to the compact form of its window, or back to the wide one.
    pub fn set_compact(&self, compact: bool) {
        let changed = self.held.borrow().compact != compact;
        self.held.borrow_mut().compact = compact;
        cap_width(&self.area, &self.held.borrow());
        if changed {
            if self.area.width() > 0 && self.area.height() > 0 {
                refresh(
                    &self.held.borrow(),
                    &self.area,
                    f64::from(self.area.width()),
                    f64::from(self.area.height()),
                );
            }
            self.area.queue_draw();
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
        {
            let mut held = self.held.borrow_mut();
            held.drawn = Some(Rc::clone(&node.drawn));
            held.diagram.clone_from(&node.diagram);
            held.frame.clone_from(&node.preview);
            held.miniature.clone_from(&node.miniature);
            held.node = Some(node.clone());
            if self.area.width() > 0 && self.area.height() > 0 {
                refresh(
                    &held,
                    &self.area,
                    f64::from(self.area.width()),
                    f64::from(self.area.height()),
                );
            }
        }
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
