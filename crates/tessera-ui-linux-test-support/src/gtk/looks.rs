// SPDX-License-Identifier: GPL-3.0-or-later
//! The provider looks the tests loop over.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui_gtk_toolkit::preferences::{GtkLook, PlainLook};

/// The looks this crate draws with: plain GTK. The libadwaita look lives in
/// `tessera-ui-adwaita`, whose tests add it. Probing registers GTK types, so call it on the
/// thread `test_synced` keeps.
pub fn looks() -> Vec<(&'static str, Rc<dyn GtkLook>)> {
    vec![("gtk", Rc::new(PlainLook))]
}

/// Runs `body` once per look on the `test_synced` thread.
pub fn each_look(
    body: impl Fn(&str, &Rc<dyn GtkLook>)
    + Send
    + std::panic::UnwindSafe
    + std::panic::RefUnwindSafe
    + 'static,
) {
    gtk4::test_synced(move || {
        let _exclusive = super::exclusive();
        gtk4::init().expect("GTK display is available");
        for (style, look) in looks() {
            body(style, &look);
        }
    });
}

/// Runs `body` once per (look, locale) pair; `style` names the look.
pub fn for_each_look_locale(
    locales: &[&'static str],
    mut body: impl FnMut(&'static str, &'static str, Rc<dyn GtkLook>),
) {
    for (style, look) in looks() {
        for locale in locales {
            body(style, locale, look.clone());
        }
    }
}

/// What the shared widget walkers ask of a look's own widget types. The plain look is always
/// probed; a provider's test support adds its own with [`install_probe`].
pub trait LookProbe: Sync {
    /// Whether `widget` is a row that names itself by its title.
    fn is_titled_row(&self, widget: &gtk4::Widget) -> bool;
    /// Presses the button of the banner under `root`; false when this look has no banner there.
    fn press_banner_button(&self, root: &gtk4::Widget) -> bool;
    /// Whether `widget` is the dialog a form opens in.
    fn is_dialog_root(&self, widget: &gtk4::Widget) -> bool;
    /// Whether `widget` is the box that frames a group of rows.
    fn is_group_frame(&self, widget: &gtk4::Widget) -> bool;
}

/// The plain GTK look: its groups are frames and it has no banner, titled row or dialog type.
struct PlainProbe;

impl LookProbe for PlainProbe {
    fn is_titled_row(&self, _: &gtk4::Widget) -> bool {
        false
    }
    fn press_banner_button(&self, _: &gtk4::Widget) -> bool {
        false
    }
    fn is_dialog_root(&self, _: &gtk4::Widget) -> bool {
        false
    }
    fn is_group_frame(&self, widget: &gtk4::Widget) -> bool {
        widget.is::<gtk4::Frame>()
    }
}

static PROVIDER_PROBES: std::sync::Mutex<Vec<&'static dyn LookProbe>> =
    std::sync::Mutex::new(Vec::new());

/// Adds a provider's probe to the ones the shared walkers ask; installing it again is a no-op.
pub fn install_probe(probe: &'static dyn LookProbe) {
    let mut probes = PROVIDER_PROBES.lock().expect("probe list lock");
    if !probes.iter().any(|known| std::ptr::addr_eq(*known, probe)) {
        probes.push(probe);
    }
}

fn any_probe(ask: impl Fn(&dyn LookProbe) -> bool) -> bool {
    ask(&PlainProbe)
        || PROVIDER_PROBES
            .lock()
            .expect("probe list lock")
            .iter()
            .any(|probe| ask(*probe))
}

/// Whether any probed look calls `widget` a titled row.
pub fn is_titled_row(widget: &gtk4::Widget) -> bool {
    any_probe(|probe| probe.is_titled_row(widget))
}

/// Presses the banner button under `root` in the first look that has one.
pub fn press_banner_button(root: &gtk4::Widget) -> bool {
    any_probe(|probe| probe.press_banner_button(root))
}

/// Whether any probed look calls `widget` a dialog root.
pub fn is_dialog_root(widget: &gtk4::Widget) -> bool {
    any_probe(|probe| probe.is_dialog_root(widget))
}

/// Whether any probed look calls `widget` the frame of a group.
pub fn is_group_frame(widget: &gtk4::Widget) -> bool {
    any_probe(|probe| probe.is_group_frame(widget))
}
