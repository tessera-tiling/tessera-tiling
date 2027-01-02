// SPDX-License-Identifier: GPL-3.0-or-later
//! The plain GTK look: PlainLook, the Xfce look under xfwm4, and the plain page with its column.

use super::*;

/// The window a chrome built.
pub struct ChromeWindow {
    /// The presented toplevel.
    pub window: gtk4::ApplicationWindow,
    /// Moves the keyboard focus to the navigation when the chrome shows it in a form the section
    /// list cannot take the focus in (the compact selector of a narrow window); `false` when the
    /// chrome has nothing of the kind to focus and the window focuses its section list itself.
    pub focus_navigation: Rc<dyn Fn() -> bool>,
}

/// The plain GTK look: the scrolled column of the plain chrome; it follows the
/// desktop theme.
#[derive(Clone, Copy, Debug, Default)]
pub struct PlainLook;

impl GtkLook for PlainLook {
    fn chrome(&self) -> Rc<dyn WindowChrome> {
        Rc::new(PlainChrome(self.design()))
    }
}

impl PlainLook {
    /// The plain GTK look of the XFCE design: the same frame, drawn with the Greybird measures.
    pub fn xfce() -> impl GtkLook + 'static {
        XfceLook
    }
}

pub(super) struct XfceLook;

/// Whether `window` shows on X11 under xfwm4, which draws the frame itself.
#[allow(deprecated)] // the screen's window-manager name has no display-level successor
pub(super) fn under_xfwm4(window: &impl gtk4::prelude::IsA<gtk4::Widget>) -> bool {
    use gdk4_x11::prelude::*;
    gtk4::prelude::WidgetExt::display(window)
        .downcast::<gdk4_x11::X11Display>()
        .is_ok_and(|display| {
            PreferencesWindowPolicy::window_manager_draws_title(
                &display.screen().window_manager_name(),
            )
        })
}

impl GtkLook for XfceLook {
    fn dialogs(&self) -> Rc<dyn DialogHost> {
        Rc::new(XfceDialogs)
    }
    fn chrome(&self) -> Rc<dyn WindowChrome> {
        Rc::new(PlainChrome(self.design()))
    }

    fn design(&self) -> Design {
        Design::of(Platform::Linux, UiProviderId::GTK, Some(Desktop::Xfce))
    }
}

/// The plain page: a column that does not insist on the width its content would like (a narrow
/// window stacks the content instead of cutting it off). The page adds no scroller of its own:
/// the page node of the tree is the one scroller of the page, so nothing nests and clips. The
/// page has no margins of its own either: the page node pads it.
pub(super) struct PlainPage {
    pub(super) content: gtk4::Box,
}

impl PlainPage {
    pub(super) fn new(design: Design) -> Self {
        let content = gtk4::Box::new(
            gtk4::Orientation::Vertical,
            px(GnomeHig.spacing(Spacing::Group)),
        );
        // The page column of the shell tree (`Measure::PageColumnMaxWidth`, centered).
        let widest = px(LookTable::for_design(design).metric(Measure::PageColumnMaxWidth));
        let layout: column::ColumnLayout = gtk4::glib::Object::new();
        layout.set_widest(widest);
        content.set_layout_manager(Some(layout));
        Self { content }
    }
}

/// A layout that gives its one child the room of its parent up to a widest width and centers it:
/// the page column (`.page { max-width; margin: 0 auto }`).
// Native-Check: GTK 4 has no max-width clamp (AdwClamp is libadwaita; this profile has none).
// ABSENT, so the page lays its column out itself.
pub(crate) mod column {
    use std::cell::Cell;

    use gtk4::glib;
    use gtk4::prelude::*;
    use gtk4::subclass::prelude::*;

    mod imp {
        use super::*;

        #[derive(Default)]
        pub struct ColumnLayout {
            pub(super) widest: Cell<i32>,
            pub(super) relaxed: Cell<bool>,
            pub(super) start: Cell<bool>,
            pub(super) natural: Cell<bool>,
        }

        impl ColumnLayout {
            fn cap(&self, child: &gtk4::Widget) -> i32 {
                if self.natural.get() {
                    child.measure(gtk4::Orientation::Horizontal, -1).1
                } else {
                    self.widest.get()
                }
            }
        }

        #[glib::object_subclass]
        impl ObjectSubclass for ColumnLayout {
            const NAME: &'static str = "TesseraColumnLayout";
            type Type = super::ColumnLayout;
            type ParentType = gtk4::LayoutManager;
        }

        impl ObjectImpl for ColumnLayout {}

        impl LayoutManagerImpl for ColumnLayout {
            fn request_mode(&self, widget: &gtk4::Widget) -> gtk4::SizeRequestMode {
                widget
                    .first_child()
                    .map_or(gtk4::SizeRequestMode::ConstantSize, |c| c.request_mode())
            }

            fn measure(
                &self,
                widget: &gtk4::Widget,
                orientation: gtk4::Orientation,
                for_size: i32,
            ) -> (i32, i32, i32, i32) {
                let Some(child) = widget.first_child() else {
                    return (0, 0, -1, -1);
                };
                let for_size = if orientation == gtk4::Orientation::Vertical && for_size >= 0 {
                    for_size.min(self.cap(&child))
                } else if self.natural.get() {
                    -1
                } else {
                    for_size
                };
                let (min, nat, min_base, nat_base) = child.measure(orientation, for_size);
                if orientation == gtk4::Orientation::Horizontal && self.relaxed.get() {
                    (0, self.widest.get(), -1, -1)
                } else {
                    (min, nat, min_base, nat_base)
                }
            }

            fn allocate(&self, widget: &gtk4::Widget, width: i32, height: i32, baseline: i32) {
                let Some(child) = widget.first_child() else {
                    return;
                };
                let wide = width.min(self.cap(&child));
                let at = gtk4::gsk::Transform::new().translate(&gtk4::graphene::Point::new(
                    (if self.start.get() {
                        0
                    } else {
                        (width - wide) / 2
                    }) as f32,
                    0.0,
                ));
                child.allocate(wide, height, baseline, Some(at));
            }
        }
    }

    glib::wrapper! {
        pub struct ColumnLayout(ObjectSubclass<imp::ColumnLayout>) @extends gtk4::LayoutManager;
    }

    impl ColumnLayout {
        pub(crate) fn set_widest(&self, widest: i32) {
            self.imp().widest.set(widest);
        }

        pub(crate) fn set_relaxed(&self, capped: bool) {
            self.imp().relaxed.set(capped);
        }

        /// Caps the child at its own natural width, whatever height its parent asks for: a label
        /// answers a low height with one line of its whole text.
        pub(crate) fn set_natural(&self, natural: bool) {
            self.imp().natural.set(natural);
        }

        pub(crate) fn set_start(&self, start: bool) {
            self.imp().start.set(start);
        }
    }
}

impl PageFrame for PlainPage {
    fn append(&self, child: &gtk4::Widget) {
        self.content.append(child);
    }

    fn widget(&self) -> gtk4::Widget {
        self.content.clone().upcast()
    }
}
