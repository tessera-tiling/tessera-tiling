// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK and Adwaita share this guide window.
use crate::hud::{badge, badge_shadow, look_on, place_badge};
use crate::peers::px;
use crate::preferences::GtkEnvironmentAppearance;
use gtk4::gdk::{Key, ModifierType as Mask};
use gtk4::{self as gtk, prelude::*};
use std::{cell::Cell, rc::Rc};
use tessera_ui::hud::HudPlacement;
use tessera_ui::hud::{HUD_CARD, HudCard};
use tessera_ui::panel::{Contrast, Panel, PanelEvent, PanelSurface, Scene};

pub struct Guide {
    window: gtk::Window,
    event: Rc<Cell<Option<PanelEvent>>>,
    /// The scene on the window and the style of each of its cells.
    shown: Option<(Scene, Vec<gtk::CssProvider>)>,
    /// The pictures on the window and the places of their cells.
    pictures: Vec<(usize, gtk::DrawingArea)>,
}
fn put(cell: &Cell<Option<PanelEvent>>, event: PanelEvent) {
    cell.set(Some(event.after(cell.take())));
}
fn css(c: &tessera_ui::panel::Cell) -> String {
    // An inner shadow: a border needs room and would move the text.
    // The flat Edit button must also clear the theme's default drop shadow.
    let line = c.line.map_or_else(
        || " box-shadow: none;".to_owned(),
        |(width, color)| format!(" box-shadow: inset 0 0 0 {width}px {};", hex(color)),
    );
    format!(
        "* {{ color: {}; background: {}; border-radius: {}px; font-size: {}px; border:0; padding:0; min-width:0; min-height:0;{line} }}",
        hex(c.ink),
        c.fill.map_or_else(|| "transparent".into(), hex),
        c.radius,
        c.size
    )
}
/// Gives `widget` alone the rules of `css`.
#[allow(deprecated)]
fn style(widget: &impl IsA<gtk::Widget>, css: &str) -> gtk::CssProvider {
    let provider = gtk::CssProvider::new();
    provider.load_from_string(css);
    widget
        .style_context()
        .add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
    provider
}
/// The look of the edge of the panel on the display of `window`: the badge stands on it as on a card.
fn edge(window: &gtk::Window) -> HudCard {
    look_on(HUD_CARD, WidgetExt::display(window).is_composited())
}
impl Guide {
    pub fn new(app: &gtk::Application) -> Self {
        let window = gtk::Window::builder()
            .application(app)
            .decorated(false)
            .resizable(true)
            .accessible_role(gtk::AccessibleRole::Dialog)
            .build();
        window.connect_realize(|window| {
            if let Some(x11) = window.surface().and_downcast_ref() {
                crate::hud::keep_unlisted(x11);
            }
        });
        // Wayland gives a client no such request: the Shell extension of GNOME knows the panel by
        // this id. GTK names the application when it maps the window, so this one follows it.
        window.connect_map(|window| {
            if let Some(toplevel) = window
                .surface()
                .and_downcast::<gdk4_wayland::WaylandToplevel>()
            {
                toplevel.set_application_id(tessera_core::shell::PANEL_APPLICATION_ID);
            }
        });
        if WidgetExt::display(&window).is_composited() {
            style(&window, "* { background: transparent; box-shadow: none; }");
        }
        // The room for the badge takes no click: it belongs to the window below.
        window.connect_realize(|window| {
            let Some(surface) = window.surface() else {
                return;
            };
            let window = window.downgrade();
            surface.connect_layout(move |surface, width, height| {
                let Some(window) = window.upgrade() else {
                    return;
                };
                let room = px(edge(&window).badge_room());
                let panel = gtk::cairo::RectangleInt::new(0, room, width, height - 2 * room);
                surface.set_input_region(Some(&gtk::cairo::Region::create_rectangle(&panel)));
            });
        });
        let event = Rc::new(Cell::new(None));
        let out = event.clone();
        window.connect_is_active_notify(move |w| {
            if !w.is_active() && w.is_visible() {
                w.set_visible(false);
                put(&out, PanelEvent::Closed);
            }
        });
        let keys = gtk::EventControllerKey::new();
        let sides = Rc::new(std::cell::RefCell::new(std::collections::HashSet::new()));
        let reset = sides.clone();
        window.connect_hide(move |_| reset.borrow_mut().clear());
        let out = event.clone();
        let update = move |key: Key, mut mods: Mask, pressed: bool| {
            // X11 names the Alt key Meta while Shift is held.
            let key = match key {
                Key::Meta_L => Key::Alt_L,
                Key::Meta_R => Key::Alt_R,
                key => key,
            };
            // The event mask precedes this key and combines both sides of each pair.
            let pair = match key {
                Key::Control_L | Key::Control_R => {
                    Some((Key::Control_L, Key::Control_R, Mask::CONTROL_MASK))
                }
                Key::Alt_L | Key::Alt_R => Some((Key::Alt_L, Key::Alt_R, Mask::ALT_MASK)),
                Key::Shift_L | Key::Shift_R => Some((Key::Shift_L, Key::Shift_R, Mask::SHIFT_MASK)),
                Key::Super_L | Key::Super_R => Some((Key::Super_L, Key::Super_R, Mask::SUPER_MASK)),
                _ => None,
            };
            if let Some((left, right, mask)) = pair {
                let mut down = sides.borrow_mut();
                if pressed {
                    down.insert(key);
                } else {
                    down.remove(&key);
                }
                mods.set(mask, down.contains(&left) || down.contains(&right));
            }
            put(
                &out,
                PanelEvent::Held(tessera_ui::panel::Held {
                    ctrl: mods.contains(Mask::CONTROL_MASK),
                    alt: mods.contains(Mask::ALT_MASK),
                    shift: mods.contains(Mask::SHIFT_MASK),
                    meta: mods.contains(Mask::SUPER_MASK),
                }),
            );
        };
        let release = update.clone();
        keys.connect_key_released(move |_, key, _, mods| release(key, mods, false));
        let out = event.clone();
        keys.connect_key_pressed(move |k, key, _, mods| {
            if key == Key::Escape {
                put(&out, PanelEvent::Closed);
                if let Some(w) = k.widget() {
                    w.set_visible(false);
                }
                return gtk::glib::Propagation::Stop;
            }
            update(key, mods, true);
            gtk::glib::Propagation::Proceed
        });
        window.add_controller(keys);
        Self {
            window,
            event,
            shown: None,
            pictures: Vec::new(),
        }
    }
}
/// Shows the picture of `cell` on `area`.
fn draw(area: &gtk::DrawingArea, cell: &tessera_ui::panel::Cell) {
    let picture = cell.picture.clone();
    area.set_draw_func(move |_, cr, _, _| {
        if let Some(picture) = &picture {
            picture.paint(&mut crate::hud::CairoVectorPainter::new(cr));
        }
    });
}

fn hex(color: [u8; 3]) -> String {
    tessera_ui::accent::to_hex(color)
}

impl PanelSurface for Guide {
    fn show(&mut self, panel: &Panel) {
        let mut scene = panel.scene_in(&[], Contrast::asked_by(&GtkEnvironmentAppearance));
        let look = edge(&self.window);
        if look.badge_outside == 0 {
            scene = scene.without_clear_window(tessera_ui::Platform::Linux);
        }
        if let Some((earlier, styles)) = &mut self.shown
            && scene.recolors(earlier)
        {
            for ((cell, old), style) in scene.cells.iter().zip(&earlier.cells).zip(styles) {
                if cell != old {
                    style.load_from_string(&css(cell));
                }
            }
            for (at, area) in &self.pictures {
                draw(area, &scene.cells[*at]);
            }
            *earlier = scene;
            return;
        }
        self.pictures.clear();
        let mut styles = Vec::new();
        self.window.set_title(Some(&panel.title));
        let canvas = gtk::Fixed::new();
        canvas.set_size_request(scene.width, scene.height);
        for (at, c) in scene.cells.iter().enumerate() {
            let widget: gtk::Widget = if c.edit {
                let button = gtk::Button::with_label(&c.text);
                button.set_accessible_role(gtk::AccessibleRole::Link);
                button.set_has_frame(false);
                button.set_cursor_from_name(Some("pointer"));
                let event = self.event.clone();
                button.connect_clicked(move |b| {
                    put(&event, PanelEvent::Change);
                    if let Some(w) = b.root().and_downcast::<gtk::Window>() {
                        w.set_visible(false);
                    }
                });
                button.upcast()
            } else if c.picture.is_some() {
                let area = gtk::DrawingArea::builder()
                    .accessible_role(gtk::AccessibleRole::Presentation)
                    .build();
                draw(&area, c);
                self.pictures.push((at, area.clone()));
                area.upcast()
            } else if c.text.is_empty() {
                // Even an empty label reserves a line, taller than a divider.
                gtk::Box::new(gtk::Orientation::Horizontal, 0).upcast()
            } else {
                let label = gtk::Label::new(Some(&c.text));
                label.set_xalign(if c.centers() { 0.5 } else { 0. });
                label.set_wrap(true);
                label.set_lines(c.lines());
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(1);
                label.upcast()
            };
            widget.set_size_request(c.width, c.height);
            widget.update_property(&[gtk::accessible::Property::Label(&c.name)]);
            canvas.put(&widget, f64::from(c.x), f64::from(c.y));
            styles.push(style(&widget, &css(c)));
        }
        // The same room above and below keeps the panel in the middle of its window.
        let room = px(look.badge_room());
        let scroll = gtk::ScrolledWindow::builder()
            .child(&canvas)
            .margin_top(room)
            .margin_bottom(room)
            .build();
        let over = gtk::Overlay::builder().child(&scroll).build();
        let mark = badge();
        style(&mark, &format!("* {{ {} }}", badge_shadow()));
        over.add_overlay(&mark);
        place_badge(&over, move || look);
        self.window.set_child(Some(&over));
        self.window
            .set_default_size(scene.width, scene.height + 2 * room);
        self.window.present();
        self.shown = Some((scene, styles));
    }
    fn placement(&self) -> HudPlacement {
        crate::hud::placement(&self.window, self.window.default_size())
    }
    fn after_map(&self, place: Box<dyn FnOnce()>) {
        crate::hud::after_map(&self.window, place);
    }
    fn close(&mut self) {
        self.window.destroy();
    }
    fn event(&mut self) -> Option<PanelEvent> {
        self.event.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::{display_available, set_provider_high_contrast};

    /// The scroll position and the place of the screen reader live in the widgets.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_held_key_paints_the_widgets_that_stand() {
        if !display_available("a_held_key_paints_the_widgets_that_stand") {
            return;
        }
        gtk::init().expect("GTK display is available");
        let app = gtk::Application::new(None::<&str>, gtk::gio::ApplicationFlags::NON_UNIQUE);
        app.register(gtk::gio::Cancellable::NONE).unwrap();
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        let mut panel = Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255]);
        let mut guide = Guide::new(&app);
        guide.show(&panel);
        let first = guide.window.child();
        let (idle, styles) = guide.shown.as_ref().unwrap().clone();
        panel.held = panel.bands[0].chord;
        guide.show(&panel);
        assert_eq!(guide.window.child(), first);
        let held = if edge(&guide.window).badge_outside == 0 {
            panel
                .scene(&[])
                .without_clear_window(tessera_ui::Platform::Linux)
        } else {
            panel.scene(&[])
        };
        assert_eq!(guide.shown.as_ref().unwrap().0, held);
        let (lit, current) = guide.shown.as_ref().unwrap();
        assert_ne!(lit, &idle);
        assert_eq!(current, &styles);
        panel.held = Default::default();
        guide.show(&panel);
        assert_eq!(guide.window.child(), first);
        assert_eq!(guide.shown.as_ref().unwrap(), &(idle, styles));
        panel.bands.pop();
        guide.show(&panel);
        assert_ne!(guide.window.child(), first);

        let plain = guide.shown.as_ref().unwrap().0.clone();
        assert!(!css(&plain.cells[0]).contains("inset"));
        set_provider_high_contrast(true);
        guide.show(&panel);
        set_provider_high_contrast(false);
        let strong = &guide.shown.as_ref().unwrap().0;
        assert!(css(&strong.cells[0]).contains("box-shadow: inset 0 0 0 1px #ffffff;"));
        guide.show(&panel);
        assert_eq!(guide.shown.as_ref().unwrap().0, plain, "the request ended");
        guide.close();
    }
}

#[cfg(test)]
mod modifiers;

#[cfg(test)]
mod appearance;
