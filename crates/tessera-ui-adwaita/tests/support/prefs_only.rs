// SPDX-License-Identifier: GPL-3.0-or-later
//! What only the preferences binary needs: plural catalog text, the section shown in a window,
//! and a body run per look and locale.

use std::rc::Rc;
use std::time::Duration;

use tessera_ui_gtk_toolkit::preferences::GtkLook;

use super::{OpenPreferences, PreferencesBuilder, looks, section_stack, settle, wait_until_within};

/// Shows `section` in `window` and returns its mapped, allocated page once the window is active.
/// Geometry callers need its width; a mapped page can still be zero-sized.
pub fn show_section(
    window: &gtk4::ApplicationWindow,
    section: tessera_ui::preferences::navigation::SectionId,
    style: &str,
) -> gtk4::Widget {
    use gtk4::prelude::*;
    let stack = section_stack(window.upcast_ref());
    stack.set_visible_child_name(section.id());
    let page = stack
        .child_by_name(section.id())
        .unwrap_or_else(|| panic!("{style}: the window has a {} page", section.id()));
    // Wayland grants activation and the first configure on the compositor's clock, so the
    // request stays fresh and the shared 5s bound does not decide a loaded session.
    window.present();
    assert!(
        wait_until_within(Duration::from_secs(30), || {
            window.is_active() && stack.is_mapped() && page.is_mapped() && page.width() > 0
        }),
        "{style}: {} mapped and allocated (active={}, stack={}, page={}, width={})",
        section.id(),
        window.is_active(),
        stack.is_mapped(),
        page.is_mapped(),
        page.width()
    );
    settle();
    page
}

/// Opens the window `builder` describes with `section` shown, and returns it with that page.
pub fn open_on_section(
    builder: PreferencesBuilder,
    section: tessera_ui::preferences::navigation::SectionId,
    style: &str,
) -> (OpenPreferences, gtk4::Widget) {
    let open = builder.open();
    let page = show_section(&open.window, section, style);
    (open, page)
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
