// SPDX-License-Identifier: GPL-3.0-or-later
//! GTK and Adwaita share this guide window.
use gtk4::{self as gtk, prelude::*};
use std::{cell::Cell, rc::Rc};
use tessera_ui::panel::{Panel, PanelEvent, PanelSurface};

pub struct Guide {
    window: gtk::Window,
    event: Rc<Cell<Option<PanelEvent>>>,
}
impl Guide {
    pub fn new(app: &gtk::Application) -> Self {
        let window = gtk::Window::builder()
            .application(app)
            .decorated(false)
            .resizable(true)
            .accessible_role(gtk::AccessibleRole::Dialog)
            .build();
        let event = Rc::new(Cell::new(None));
        let out = event.clone();
        window.connect_is_active_notify(move |w| {
            if !w.is_active() && w.is_visible() {
                w.set_visible(false);
                out.set(Some(match out.take() {
                    Some(PanelEvent::Change) => PanelEvent::Change,
                    _ => PanelEvent::Closed,
                }));
            }
        });
        let keys = gtk::EventControllerKey::new();
        let out = event.clone();
        keys.connect_key_pressed(move |k, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                out.set(Some(PanelEvent::Closed));
                if let Some(w) = k.widget() {
                    w.set_visible(false);
                }
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
        let out = event.clone();
        keys.connect_modifiers(move |_, mods| {
            use gtk::gdk::ModifierType as M;
            let held = tessera_ui::panel::Held {
                ctrl: mods.contains(M::CONTROL_MASK),
                alt: mods.contains(M::ALT_MASK),
                shift: mods.contains(M::SHIFT_MASK),
                meta: mods.contains(M::SUPER_MASK),
            };
            out.set(Some(PanelEvent::Held(held)));
            gtk::glib::Propagation::Proceed
        });
        window.add_controller(keys);
        Self { window, event }
    }
}
fn hex(color: [u8; 3]) -> String {
    tessera_ui::accent::to_hex(color)
}
impl PanelSurface for Guide {
    fn show(&mut self, panel: &Panel) {
        let scene = panel.scene(&[]);
        self.window.set_title(Some(&panel.title));
        let canvas = gtk::Fixed::new();
        canvas.set_size_request(scene.width, scene.height);
        for c in scene.cells {
            let widget: gtk::Widget = if c.edit {
                let button = gtk::Button::with_label(&c.text);
                let event = self.event.clone();
                button.connect_clicked(move |b| {
                    event.set(Some(PanelEvent::Change));
                    if let Some(w) = b.root().and_downcast::<gtk::Window>() {
                        w.set_visible(false);
                    }
                });
                button.upcast()
            } else {
                let label = gtk::Label::new(Some(&c.text));
                label.set_xalign(if c.fill.is_some() { 0.5 } else { 0. });
                label.set_wrap(true);
                label.set_lines(c.lines());
                label.set_ellipsize(gtk::pango::EllipsizeMode::End);
                label.set_max_width_chars(1);
                label.upcast()
            };
            widget.set_size_request(c.width, c.height);
            widget.update_property(&[gtk::accessible::Property::Label(&c.name)]);
            let provider = gtk::CssProvider::new();
            provider.load_from_string(&format!("* {{ color: {}; background: {}; border-radius: {}px; font-size: {}px; border:0; padding:0; min-width:0; min-height:0; }}",hex(c.ink),c.fill.map_or_else(||"transparent".into(),hex),c.radius,c.size));
            #[allow(deprecated)]
            widget
                .style_context()
                .add_provider(&provider, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION + 1);
            canvas.put(&widget, f64::from(c.x), f64::from(c.y));
        }
        let scroll = gtk::ScrolledWindow::builder().child(&canvas).build();
        self.window.set_child(Some(&scroll));
        self.window.set_default_size(scene.width, scene.height);
        self.window.present();
    }
    fn close(&mut self) {
        self.window.destroy();
    }
    fn event(&mut self) -> Option<PanelEvent> {
        self.event.take()
    }
}
