// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::SectionId;
use tessera_ui_gtk_toolkit::preferences::GtkLook;

use super::{OpenPreferences, descendants, painted_pixels, pump_frames};

pub fn assert_cycle_drop_edge(look: Rc<dyn GtkLook>) {
    fn controller<T: IsA<gtk4::EventController> + IsA<gtk4::glib::Object>>(
        row: &gtk4::Widget,
    ) -> T {
        let controllers = row.observe_controllers();
        (0..controllers.n_items())
            .find_map(|index| controllers.item(index)?.downcast::<T>().ok())
            .expect("cycle row controller")
    }
    let open = OpenPreferences::builder(look)
        .id("cycleDropEdge")
        .size(1120, 900)
        .model(|model| {
            model.layouts.active_cycle = model
                .layouts
                .available()
                .iter()
                .take(3)
                .map(|layout| layout.id)
                .collect();
            model.selected_layout = model.layouts.active_cycle[0];
            model.active_tab = SectionId::Layouts;
        })
        .open();
    let window = &open.window;
    let page = open.page(SectionId::Layouts);
    let rows: Vec<_> = descendants(&page)
        .into_iter()
        .filter(|row| row.is_mapped() && row.has_css_class("tessera-cycle-row"))
        .collect();
    let [target, source, ..] = rows.as_slice() else {
        panic!("two mapped cycle rows")
    };
    assert!(target.has_css_class("tessera-area-current"));
    let source = controller::<gtk4::DragSource>(source);
    let drop_target = controller::<gtk4::DropTarget>(target);
    let bounds = target.compute_bounds(window).expect("laid-out target");
    let x = (bounds.x() + bounds.width() / 2.0).floor() as usize;
    let y = bounds.y().floor() as usize;
    let stride = window.width() as usize;
    let probe = || {
        let pixels = painted_pixels(window.upcast_ref());
        [0, 1, 2, 3].map(|dy| {
            let [b, g, r, _] = pixels.as_chunks::<4>().0[(y + dy) * stride + x];
            [r, g, b].map(f64::from)
        })
    };
    pump_frames(window, 30);
    let before = probe();
    assert!(
        source
            .emit_by_name::<Option<gtk4::gdk::ContentProvider>>("prepare", &[&1.0_f64, &1.0_f64])
            .is_some()
    );
    assert_eq!(
        drop_target.emit_by_name::<gtk4::gdk::DragAction>("motion", &[&1.0_f64, &1.0_f64]),
        gtk4::gdk::DragAction::MOVE
    );
    pump_frames(window, 30);
    let during = probe();
    drop_target.emit_by_name::<()>("leave", &[]);
    pump_frames(window, 30);
    assert_eq!(
        probe(),
        before,
        "the drop edge disappears when the pointer leaves"
    );
    assert!(
        before
            .into_iter()
            .zip(during)
            .any(|(ground, mark)| tessera_ui::wcag::contrast_ratio(ground, mark) >= 3.0),
        "drop edge {during:?} on {before:?}"
    );
    window.close();
}
