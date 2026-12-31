// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita frame of the preferences window (design §6): an
//! `AdwApplicationWindow` around an `AdwOverlaySplitView` with two header bars: the sidebar's own, titled with the product, over the search field and the
//! navigation, and the content's, which names the open section and carries the organization
//! switch. The section scrolls as one page (its header and its body); the window has no footer.
//!
//! The structure comes from `chrome.ui`, built by name like the rows; the
//! texts and the parts of the window are set here.
//! The compact breakpoint, the one window threshold, collapses the sidebar and reveals a compact section
//! selector under a "Section" label, while keeping the plain chrome's stacked controls. The search
//! field goes with the sidebar.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::glib;

use gtk4::prelude::*;
use tessera_ui::WINDOW_ICON_NAME;
use tessera_ui::preferences::PreferencesWindowPolicy;
use tessera_ui_gtk_toolkit::preferences::{
    ChromeParts, ChromeWindow, WindowChrome, connect_section_selector, focus_section_row,
    hold_width, present_window, use_system_accent,
};

use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::Spacing;

mod parity;

use parity::install_parity_style;

use crate::platform::loader::Adw;
use crate::preferences::widgets::find;
use tessera_ui_tables::adwaita::Libadwaita;

/// The libadwaita chrome; libadwaita must be initialized.
///
/// Pattern: Bridge (concrete implementor), §4.
#[derive(Clone, Debug)]
pub struct AdwChrome {
    adw: Adw,
}

impl AdwChrome {
    /// The chrome over the loaded `adw`, whose style manager the window's palette follows.
    pub fn new(adw: Adw) -> Self {
        Self { adw }
    }
}

/// The object `id` of `builder`, of type `T`.
fn object<T: IsA<glib::Object>>(builder: &gtk4::Builder, id: &str) -> T {
    builder
        .object(id)
        .unwrap_or_else(|| panic!("chrome.ui has no {id}"))
}

/// Keeps the window's dark palette and the contrast in step with the style manager (`dark` and
/// `high-contrast`), which the GTK settings do not mirror; the handlers go with the window.
fn follow_scheme(adw: &Adw, window: &gtk4::ApplicationWindow) {
    let Ok(manager) = adw.style_manager() else {
        return;
    };
    let sync = {
        let weak = window.downgrade();
        move |manager: &glib::Object| {
            if let Some(window) = weak.upgrade() {
                tessera_ui_gtk_toolkit::preferences::set_provider_dark(
                    &window,
                    manager.property::<bool>("dark"),
                );
                tessera_ui_gtk_toolkit::preferences::set_provider_high_contrast(
                    manager.property::<bool>("high-contrast"),
                );
            }
        }
    };
    sync(&manager);
    let handlers = ["dark", "high-contrast"].map(|property| {
        let sync = sync.clone();
        manager.connect_notify_local(Some(property), move |manager, _| sync(manager))
    });
    let handlers = RefCell::new(Some(handlers));
    window.connect_destroy(move |_| {
        for handler in handlers.take().into_iter().flatten() {
            manager.disconnect(handler);
        }
    });
}

impl WindowChrome for AdwChrome {
    fn build(&self, app: &gtk4::Application, parts: ChromeParts) -> ChromeWindow {
        let spec = WindowSpec::PREFERENCES;
        // The widths of the two breakpoints are the window's own, declared in `tessera-ui`.
        let structure = include_str!("chrome.ui")
            .replace("@compact@", &spec.compact_width().to_string())
            .replace("@tight@", &spec.tight_width().to_string());
        let builder = gtk4::Builder::from_string(&structure);
        let window = style_window(&self.adw, &builder, app, &parts);
        let state_label = bind_header(&builder, app, &parts);
        let (sidebar, compact_nav, compact_selector) = build_sidebar(&builder, &parts);
        let section = build_section(&builder, &parts);
        wire_search(&window, &builder, &parts, &section);
        let report = width_report(Rc::clone(&parts.report_width));
        let focus_navigation: Rc<dyn Fn() -> bool> = {
            let compact_nav = compact_nav.downgrade();
            let compact_selector = compact_selector.downgrade();
            Rc::new(move || {
                let shown = compact_nav.upgrade().is_some_and(|nav| nav.is_visible());
                if shown && let Some(selector) = compact_selector.upgrade() {
                    selector.grab_focus();
                }
                shown
            })
        };
        let hand_over = hand_over_focus(
            &window,
            sidebar,
            compact_nav,
            compact_selector,
            parts.navigation.clone(),
        );
        follow_breakpoint(&window, state_label.clone(), hand_over, Rc::clone(&report));
        present_window(&window, parts.forward);
        report_first_paint(&window, state_label, report);
        ChromeWindow {
            window,
            focus_navigation,
        }
    }
}
/// What every window of the libadwaita look carries: the palette of the style manager, the
/// system accent, which draws its switches and focus rings, and the sheet of the look.
pub(crate) fn dress(adw: &Adw, window: &gtk4::ApplicationWindow, drawn: &DrawnValues) {
    follow_scheme(adw, window);
    use_system_accent(window);
    install_parity_style(window, drawn);
}

/// The window of `builder` with the application, palette, title and size of the chrome.
fn style_window(
    adw: &Adw,
    builder: &gtk4::Builder,
    app: &gtk4::Application,
    parts: &ChromeParts,
) -> gtk4::ApplicationWindow {
    let window: gtk4::ApplicationWindow = object(builder, "window");
    window.set_application(Some(app));
    dress(adw, &window, &parts.drawn);
    window.set_icon_name(Some(WINDOW_ICON_NAME));
    window.set_title(Some(&parts.title));
    window.set_default_size(parts.size.0, parts.size.1);
    // Before the first map: a tiling session decides at map time.
    window.set_modal(parts.modal);
    // A window with breakpoints needs a minimum size: the fixed width and the minimum
    // height. At the fixed width no breakpoint applies, so the sidebar stays beside the
    // section; only a narrower monitor collapses it.
    hold_width(&window, parts.size.0);
    // The sidebar is at least as wide as the table says; the split view keeps its own bounds.
    let split: glib::Object = object(builder, "split");
    let layout = tessera_ui::toolkit::layout::LayoutSpec::of(
        tessera_ui::toolkit::component::NodeKind::Window,
    );
    let min_width = f64::from(tessera_ui::toolkit::layout::sidebar_width(
        &layout,
        &Libadwaita,
        0,
        0,
    ));
    let max_width = f64::from(tessera_ui::toolkit::layout::sidebar_width(
        &layout,
        &Libadwaita,
        u32::MAX,
        0,
    ));
    split.set_property("min-sidebar-width", min_width);
    split.set_property("max-sidebar-width", max_width);
    window
}

/// Two bars: the sidebar's names the product, the content's names the
/// open section; the window manager keeps the application title set on the window. Returns
/// the state text beside the organization switch, which the narrow form hides.
fn bind_header(
    builder: &gtk4::Builder,
    app: &gtk4::Application,
    parts: &ChromeParts,
) -> Option<glib::WeakRef<gtk4::Label>> {
    let brand: glib::Object = object(builder, "brand");
    brand.set_property("title", parts.localizer.text("ui-nav-brand"));
    // The bar shows the close button only: no minimize, no maximize.
    let header: glib::Object = object(builder, "header");
    header.set_property("decoration-layout", PreferencesWindowPolicy::GTK_CLOSE_ONLY);
    // The sidebar title sits at the left, not centred in the bar.
    let brand_widget: gtk4::Widget = object(builder, "brand");
    let sidebar_header: gtk4::Widget = object(builder, "sidebar-header");
    sidebar_header.set_property("decoration-layout", PreferencesWindowPolicy::GTK_CLOSE_ONLY);
    sidebar_header.add_css_class("tessera-sidebar-header");
    brand_widget.set_halign(gtk4::Align::Start);
    brand_widget.set_hexpand(true);
    let title: glib::Object = object(builder, "title");
    parts
        .section_title
        .bind_property("label", &title, "title")
        .sync_create()
        .build();
    // In a narrow window the title may end in an ellipsis; the tooltip keeps the whole text.
    let title_widget: gtk4::Widget = object(builder, "title");
    title_widget.set_accessible_role(gtk4::AccessibleRole::Heading);
    title_widget.update_property(&[
        gtk4::accessible::Property::Level(1),
        gtk4::accessible::Property::Label(&parts.section_title.label()),
    ]);
    title_widget.set_tooltip_text(Some(parts.section_title.label().as_str()));
    parts.section_title.connect_label_notify({
        let title = title_widget.downgrade();
        move |label| {
            if let Some(title) = title.upgrade() {
                title.update_property(&[gtk4::accessible::Property::Label(&label.label())]);
                title.set_tooltip_text(Some(label.label().as_str()));
            }
        }
    });
    let end = parts.header_end(app)?;
    let header_end = object::<gtk4::Box>(builder, "header-end");
    header_end.append(&end.widget);
    let label = end.state?;
    label.set_ellipsize(gtk4::pango::EllipsizeMode::None);
    label.set_wrap(false);
    // The state text is hidden in the whole narrow form (the breakpoint handler);
    // the switch keeps its name as tooltip and label.
    label.set_tooltip_text(Some(label.text().as_str()));
    label.connect_label_notify(|label| label.set_tooltip_text(Some(label.text().as_str())));
    Some(label.downgrade())
}

/// The sidebar with the search field over the navigation, and the compact form that replaces
/// them in a narrow window: its band and its section selector.
fn build_sidebar(
    builder: &gtk4::Builder,
    parts: &ChromeParts,
) -> (gtk4::Box, gtk4::Box, gtk4::DropDown) {
    let sidebar: gtk4::Box = object(builder, "sidebar");
    sidebar.add_css_class("tessera-sidebar");
    // The search field is the top of the sidebar: it goes
    // with the sidebar when that collapses, and its results float over the section
    // in a popover.
    sidebar.append(&parts.search);
    // Scrolled: the section list sets the sidebar's minimum height, and with
    // the group headers it outgrows a short window's allocation.
    sidebar.append(
        &gtk4::ScrolledWindow::builder()
            .hscrollbar_policy(gtk4::PolicyType::Never)
            .vexpand(true)
            .child(&parts.navigation)
            .build(),
    );

    let compact_nav: gtk4::Box = object(builder, "compact-nav");
    compact_nav.set_spacing(
        i32::try_from(Libadwaita.spacing(Spacing::Tight)).expect("a spacing fits an i32"),
    );
    compact_nav.add_css_class("tessera-compact-nav");
    let compact_label: gtk4::Label = object(builder, "compact-nav-label");
    compact_label.add_css_class("tessera-compact-nav-label");
    compact_label.set_text(&parts.localizer.text(tessera_i18n::ids::UI_NAV_SECTION));
    let compact_selector: gtk4::DropDown = object(builder, "compact-selector");
    // The selector joins the window in the compact form only.
    tessera_ui_gtk_toolkit::preferences::widgets::common::hold_input_method_while_realized(
        &compact_selector,
    );
    // No mnemonic link: it would make "Section" the row title of the selector, which a row
    // title names alone, yet `connect_section_selector` names the selector "Sections" once
    // by its property (the visible text is part of that name).
    connect_section_selector(&compact_selector, &parts.navigation, &parts.localizer);
    (sidebar, compact_nav, compact_selector)
}

/// The section: the band of the compact form stays in place; the header and the body scroll
/// together as one page, with one scrollbar (the pages hold none of their own). The failure band
/// is part of the page shown. The stack takes the height of the section on screen, not of the
/// tallest one.
fn build_section(builder: &gtk4::Builder, parts: &ChromeParts) -> gtk4::Box {
    let section: gtk4::Box = object(builder, "section");
    let page = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    page.append(&parts.section_header);
    parts.body.set_vexpand(true);
    if let Some(stack) = parts.body.downcast_ref::<gtk4::Stack>() {
        stack.set_hhomogeneous(false);
        stack.set_vhomogeneous(false);
    }
    page.append(&parts.body);
    // The scroller's own viewport asks for the minimum height of the page, which squeezes a
    // list that scrolls inside the page to one row; the natural height keeps its rows whole.
    let viewport = gtk4::Viewport::builder()
        .vscroll_policy(gtk4::ScrollablePolicy::Natural)
        .child(&page)
        .build();
    section.append(
        &gtk4::ScrolledWindow::builder()
            // The page's controls take the focus; the scroller itself would take it first
            // when the frame reappears after a breakpoint.
            .focusable(false)
            .hscrollbar_policy(gtk4::PolicyType::Automatic)
            .propagate_natural_width(false)
            .vexpand(true)
            .child(&viewport)
            .build(),
    );
    section
}

/// A narrow window collapses the sidebar, and the search field with it: Ctrl+K brings the sidebar back over the section, where the field takes the
/// focus once it is on screen, and it closes again when the focus returns to the
/// section, which is where a picked result or a chosen section hands it. Bubble, not
/// capture: the focused control sees the key first, so a shortcut recorder that claims
/// Ctrl+K keeps both the key and the focus.
fn wire_search(
    window: &gtk4::ApplicationWindow,
    builder: &gtk4::Builder,
    parts: &ChromeParts,
    section: &gtk4::Box,
) {
    use tessera_ui::preferences::navigation::SearchPresentation;
    let split: glib::Object = object(builder, "split");
    // Only a sidebar opened for the search closes by itself: one a reader opened to
    // walk the sections stays.
    let searching = Rc::new(Cell::new(false));
    if let Some(entry) = find::<gtk4::SearchEntry>(&parts.search) {
        entry.connect_map({
            let split = split.downgrade();
            let searching = Rc::clone(&searching);
            move |entry| {
                if SearchPresentation::open_sidebar(
                    split.upgrade().map(|split| split.property("collapsed")),
                ) {
                    searching.set(true);
                    let entry = entry.clone();
                    glib::idle_add_local_once(move || {
                        entry.grab_focus();
                    });
                }
            }
        });
    }
    let shortcut = gtk4::EventControllerKey::new();
    shortcut.connect_key_pressed({
        let split = split.downgrade();
        let window = window.downgrade();
        move |_, key, code, state| {
            if let Some(window) = window.upgrade()
                && tessera_ui_gtk_toolkit::preferences::starts_search(
                    window.upcast_ref(),
                    tessera_ui::Design::Gnome,
                    key,
                    code,
                    state,
                )
                && let Some(split) = split.upgrade()
                && split.property::<bool>("collapsed")
            {
                split.set_property("show-sidebar", true);
            }
            glib::Propagation::Proceed
        }
    });
    window.add_controller(shortcut);
    let close_sidebar = {
        let split = split.downgrade();
        Rc::new(move || {
            let opened = searching.take();
            if let Some(split) = split.upgrade()
                && SearchPresentation::close_sidebar(
                    opened,
                    split.property("collapsed"),
                    split.property("show-sidebar"),
                )
            {
                split.set_property("show-sidebar", false);
            }
        })
    };
    window.connect_notify_local(Some("focus-widget"), {
        let section = section.downgrade();
        let close = Rc::clone(&close_sidebar);
        move |window, _| {
            if let Some(section) = section.upgrade()
                && gtk4::prelude::RootExt::focus(window)
                    .is_some_and(|focus| focus.is_ancestor(&section))
            {
                close();
            }
        }
    });
    if let Some(stack) = find::<gtk4::Stack>(&parts.body) {
        stack.connect_visible_child_name_notify(move |_| close_sidebar());
    }
}

/// Reports the width of a window to the core, which answers whether it is the narrow form;
/// `None` while the window has no width yet.
type WidthReport = dyn Fn(&gtk4::ApplicationWindow) -> Option<bool>;

fn width_report(report_width: Rc<dyn Fn(u32) -> bool>) -> Rc<WidthReport> {
    Rc::new(move |window| {
        let width = u32::try_from(window.width())
            .ok()
            .filter(|width| *width > 0)?;
        Some(report_width(width))
    })
}

/// The hidden form loses the focus: it follows the reader to the form that replaces it,
/// in both directions (WCAG 2.4.3). No focus yet counts as the navigation: the window
/// starts there.
fn hand_over_focus(
    window: &gtk4::ApplicationWindow,
    sidebar: gtk4::Box,
    compact_nav: gtk4::Box,
    compact_selector: gtk4::DropDown,
    navigation: gtk4::Widget,
) -> impl Fn(bool) + 'static {
    let window = window.downgrade();
    move |narrow| {
        let Some(window) = window.upgrade() else {
            return;
        };
        let focus = gtk4::prelude::RootExt::focus(&window);
        let inside = |ancestor: &gtk4::Widget| {
            focus
                .as_ref()
                .is_none_or(|focus| focus == ancestor || focus.is_ancestor(ancestor))
        };
        if narrow && inside(sidebar.upcast_ref()) {
            compact_nav.set_visible(true);
            compact_selector.grab_focus();
        } else if !narrow && inside(compact_selector.upcast_ref()) {
            focus_section_row(&navigation);
        }
    }
}

/// Crossing the tight width makes libadwaita unapply "narrow" and apply "tight" (or back) in
/// one change; the per-breakpoint signals would report wide in between. The window's
/// current breakpoint is the one place that tells the layout changed, once per change; the
/// core answers which form holds.
fn follow_breakpoint(
    window: &gtk4::ApplicationWindow,
    state_label: Option<glib::WeakRef<gtk4::Label>>,
    hand_over: impl Fn(bool) + 'static,
    report: Rc<WidthReport>,
) {
    window.connect_notify_local(Some("current-breakpoint"), move |window, _| {
        let Some(narrow) = report(window) else {
            return;
        };
        // The state text beside the switch gives way in the whole narrow form
        // (`.master span { display: none }`).
        if let Some(label) = state_label.as_ref().and_then(glib::WeakRef::upgrade) {
            label.set_visible(PreferencesWindowPolicy::show_organization_status(
                narrow, false,
            ));
        }
        hand_over(narrow);
        // The breakpoint bin hides the whole frame for the transition, and GTK then
        // moves the focus to the first focusable widget (the header switch, then the
        // search field). Grabbing the focus again cancels that move while the focused
        // control stays visible, so the reader stays where they were (WCAG 2.4.3).
        if let Some(focus) = gtk4::prelude::RootExt::focus(window) {
            focus.grab_focus();
        }
    });
}

/// A window that opens wide applies no breakpoint, so its width is reported
/// once the first layout is painted.
fn report_first_paint(
    window: &gtk4::ApplicationWindow,
    state_label: Option<glib::WeakRef<gtk4::Label>>,
    report: Rc<WidthReport>,
) {
    let Some(clock) = window.frame_clock() else {
        return;
    };
    let handler = Rc::new(RefCell::new(None));
    let id = clock.connect_after_paint({
        let window = window.clone();
        let handler = Rc::clone(&handler);
        move |clock| {
            if let Some(narrow) = report(&window)
                && let Some(label) = state_label.as_ref().and_then(glib::WeakRef::upgrade)
            {
                label.set_visible(PreferencesWindowPolicy::show_organization_status(
                    narrow, false,
                ));
            }
            if let Some(id) = handler.borrow_mut().take() {
                clock.disconnect(id);
            }
        }
    });
    handler.replace(Some(id));
}

#[cfg(test)]
mod tests;
