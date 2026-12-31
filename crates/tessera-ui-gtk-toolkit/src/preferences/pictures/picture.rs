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

    pub(super) fn has_armed_timer(&self) -> bool {
        self.cache.borrow().has_armed_timer()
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
        super::draw_artwork_surface(cr, surface, width, height);
    }
}

/// Reports to the player whether the window of `area` can be seen, for as long as the area is
/// realized. X11 tells it of a minimized window, a Wayland compositor of a suspended one.
fn report_occlusion(area: &gtk4::DrawingArea, held: &Rc<RefCell<Held>>) {
    use gtk4::gdk::{Toplevel, ToplevelState};

    let watched: Rc<RefCell<Option<(Toplevel, glib::SignalHandlerId)>>> = Rc::default();
    {
        let held = Rc::downgrade(held);
        let watched = Rc::clone(&watched);
        area.connect_realize(move |area| {
            let Some(toplevel) = area
                .native()
                .and_then(|native| native.surface())
                .and_downcast::<Toplevel>()
            else {
                return;
            };
            let area = area.downgrade();
            let held = held.clone();
            let report = move |toplevel: &Toplevel| {
                let (Some(area), Some(held)) = (area.upgrade(), held.upgrade()) else {
                    return;
                };
                let hidden = ToplevelState::MINIMIZED | ToplevelState::SUSPENDED;
                super::cache::event(
                    &held.borrow().cache,
                    &area,
                    PictureEvent::Occlusion {
                        visible: !toplevel.state().intersects(hidden),
                    },
                );
                area.queue_draw();
            };
            report(&toplevel);
            let handler = toplevel.connect_state_notify(report);
            watched.replace(Some((toplevel, handler)));
        });
    }
    area.connect_unrealize(move |_| {
        if let Some((toplevel, handler)) = watched.take() {
            toplevel.disconnect(handler);
        }
    });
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
                if width > 0 && height > 0 {
                    refresh(&held.borrow(), area, f64::from(width), f64::from(height));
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
        report_occlusion(&area, &held);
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
        if let Some(frame) = &node.preview {
            let height = if let Some(spacing) = &frame.spacing {
                self.area.add_css_class("spacing-preview");
                frame_layout::Height::Screen(spacing.menu_bar, Rc::clone(&node.drawn))
            } else {
                self.area.remove_css_class("spacing-preview");
                frame_layout::Height::Aspect(frame.aspect, frame.cap_width.unwrap_or(0.0))
            };
            frame_layout::install(&self.area, height);
        } else if self
            .area
            .layout_manager()
            .is_some_and(|layout| layout.is::<frame_layout::FrameLayout>())
        {
            self.area.set_layout_manager(None::<gtk4::LayoutManager>);
            self.area.remove_css_class("spacing-preview");
        }
        cap_width(&self.area, &self.held.borrow());
        self.area.queue_draw();
    }
}

/// A framed picture's height follows its width, so GTK knows it before the first allocation and
/// nothing below the picture moves afterwards. `ColumnLayout` already caps the width.
mod frame_layout {
    use super::*;
    use gtk4::subclass::prelude::*;

    pub(super) enum Height {
        /// A drawn screen with its panel or menu bar.
        Screen(bool, Rc<DrawnValues>),
        /// Height over width, and the width to use where GTK gives none (the frame's cap).
        Aspect(f64, f64),
    }

    impl Height {
        fn same(&self, other: &Self) -> bool {
            match (self, other) {
                (Self::Screen(panel, drawn), Self::Screen(other_panel, other_drawn)) => {
                    panel == other_panel && Rc::ptr_eq(drawn, other_drawn)
                }
                (Self::Aspect(aspect, cap), Self::Aspect(other_aspect, other_cap)) => {
                    (aspect.to_bits(), cap.to_bits())
                        == (other_aspect.to_bits(), other_cap.to_bits())
                }
                _ => false,
            }
        }

        #[allow(clippy::cast_possible_truncation)]
        pub(super) fn at(&self, width: i32) -> i32 {
            match self {
                Self::Screen(panel, drawn) if width > 0 => {
                    screen_frame_height(width, *panel, drawn)
                }
                Self::Screen(..) => 0,
                Self::Aspect(aspect, cap) => {
                    let width = if width > 0 { f64::from(width) } else { *cap };
                    (width * aspect).round() as i32
                }
            }
        }
    }

    mod imp {
        use super::*;

        #[derive(Default)]
        pub struct FrameLayout {
            pub(super) height: std::cell::OnceCell<Height>,
        }

        #[glib::object_subclass]
        impl ObjectSubclass for FrameLayout {
            const NAME: &'static str = "TesseraFrameLayout";
            type Type = super::FrameLayout;
            type ParentType = gtk4::LayoutManager;
        }

        impl ObjectImpl for FrameLayout {}

        impl LayoutManagerImpl for FrameLayout {
            fn request_mode(&self, _: &gtk4::Widget) -> gtk4::SizeRequestMode {
                gtk4::SizeRequestMode::HeightForWidth
            }

            fn measure(
                &self,
                _: &gtk4::Widget,
                orientation: gtk4::Orientation,
                for_size: i32,
            ) -> (i32, i32, i32, i32) {
                let height = if orientation == gtk4::Orientation::Vertical {
                    self.height.get().expect("installed height").at(for_size)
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
        pub struct FrameLayout(ObjectSubclass<imp::FrameLayout>) @extends gtk4::LayoutManager;
    }

    pub(super) fn install(area: &gtk4::DrawingArea, height: Height) {
        if area
            .layout_manager()
            .and_downcast::<FrameLayout>()
            .is_some_and(|current| {
                current
                    .imp()
                    .height
                    .get()
                    .is_some_and(|old| old.same(&height))
            })
        {
            return;
        }
        let layout: FrameLayout = glib::Object::new();
        layout.imp().height.get_or_init(|| height);
        area.set_layout_manager(Some(layout));
    }
}
