// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::style::{WINDOW_CLASS, XFCE_CLASS, stylesheet};

#[allow(deprecated)]
fn focus_width(widget: &gtk4::Widget) -> f32 {
    let snapshot = gtk4::Snapshot::new();
    let width = widget.measure(gtk4::Orientation::Horizontal, -1).1;
    let height = widget.measure(gtk4::Orientation::Vertical, width).1;
    assert!(width > 0 && height > 0);
    snapshot.render_focus(&widget.style_context(), 0., 0., width.into(), height.into());
    snapshot.to_node().map_or(0., |node| node.bounds().width())
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn xfce_search_paints_focus_only_around_the_entry() {
    gtk4::test_synced(|| {
        let window = gtk4::Window::new();
        window.add_css_class(WINDOW_CLASS);
        window.add_css_class(XFCE_CLASS);
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&stylesheet(&DrawnValues::for_design(Design::Xfce)));
        let display = gtk4::prelude::WidgetExt::display(&window);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let bar = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        bar.add_css_class("tessera-search-bar");
        window.set_child(Some(&bar));
        let search = gtk4::SearchEntry::new();
        bar.append(&search);
        search.set_text("Spacing");
        let text = std::iter::successors(search.first_child(), |child| child.next_sibling())
            .find(|child| child.is::<gtk4::Text>())
            .expect("editable search text");
        search.set_state_flags(gtk4::StateFlags::FOCUS_VISIBLE, false);
        text.set_state_flags(
            gtk4::StateFlags::FOCUS_VISIBLE | gtk4::StateFlags::FOCUSED,
            false,
        );
        let outer = focus_width(search.upcast_ref());
        let inner = focus_width(&text);
        gtk4::style_context_remove_provider_for_display(&display, &provider);
        assert!(outer > 0., "entry has no focus outline");
        assert_eq!(inner, 0., "editor paints a second focus outline");
    });
}
