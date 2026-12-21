// SPDX-License-Identifier: GPL-3.0-or-later
//! How the window keeps its size and sections: the sidebar width, held widths, forbidden states and the section list.

use super::*;

/// Minimum width of the section list beside the sections. Together with the sections' own
/// minimum the side-by-side form fits the fixed window width, so the content never widens the
/// window. Above this floor the list takes the natural width of its names (capped by their
/// `max-width-chars`), so a long name in German, Russian or Japanese widens the list instead of
/// wrapping.
pub const SIDEBAR_WIDTH: i32 = tessera_ui::toolkit::names::Measure::SIDEBAR_WIDTH as i32;
/// The widget name of the compact section selector, set by `connect_section_selector` so both
/// chromes name it alike and a model follow can find it.
pub const COMPACT_SELECTOR_NAME: &str = "compact-section-selector";

/// Runs `release` once, when `window` is destroyed.
///
/// The `destroy` signal is no use here: the realization holds the window, so the window is not
/// disposed while the realization lives, and `destroy()` alone emits nothing then. What
/// event: the release breaks the cycle between the window and its realization, and the window
/// goes when the last holder lets go.
pub(super) fn when_destroyed(window: &gtk4::ApplicationWindow, release: impl Fn() + 'static) {
    let toplevels = gtk4::Window::toplevels();
    let window = window.downgrade();
    let handler = Rc::new(Cell::new(None));
    handler.set(Some(toplevels.connect_items_changed({
        let handler = Rc::clone(&handler);
        move |toplevels, _, removed, _| {
            if removed == 0 {
                return;
            }
            let listed = window.upgrade().is_some_and(|window| {
                toplevels
                    .iter::<gtk4::glib::Object>()
                    .flatten()
                    .any(|listed| listed == *window.upcast_ref::<gtk4::glib::Object>())
            });
            if !listed && let Some(handler) = handler.take() {
                toplevels.disconnect(handler);
                release();
            }
        }
    })));
}

/// Rejects the states [`WindowSpec::PREFERENCES`] forbids: the window manager may still ask for
/// one (title bar, shortcut), and GTK reports the state here, so the window undoes it at once.
/// This rejects the state; it does not remove the control that asks and does not cap a maximum
/// size, which GTK 4 exposes neither as a maximizable hint nor as a size request.
pub(super) fn deny_forbidden_states(window: &gtk4::ApplicationWindow) {
    let spec = WindowSpec::PREFERENCES;
    if !spec.maximizable() {
        window.connect_maximized_notify(|window| {
            if window.is_maximized() {
                window.unmaximize();
            }
        });
    }
    if !spec.fullscreenable() {
        window.connect_fullscreened_notify(|window| {
            if window.is_fullscreen() {
                window.unfullscreen();
            }
        });
    }
}

/// What a window is held to. The asked sizes are the content's, without the chrome.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Held {
    pub(super) width: i32,
    height: i32,
    /// The chrome the default size holds so far.
    chrome: i32,
    /// The default height while the work area is shorter than the asked height.
    cut: Option<i32>,
    /// Whether [`watch_work_area`] runs.
    watched: bool,
}

impl Held {
    pub(super) fn at_width(width: i32) -> Self {
        Self {
            width,
            ..Self::default()
        }
    }

    /// The default height to set, from the one GTK reports in a work area of height `room`.
    ///
    /// GTK cuts the default height to the work area and writes the result back as the default
    /// (`toplevel_compute_size`), so a height equal to that cut is not a new ask. Any other height
    /// is one the reader or the program chose.
    pub(super) fn follow_height(&mut self, default: i32, chrome: i32, room: i32) -> i32 {
        let before = std::mem::replace(&mut self.chrome, chrome);
        if default <= 0 {
            return default;
        }
        let cut = self.cut == Some(default) || (default == room && self.height + before > default);
        if !cut {
            self.height = default - before;
            self.cut = None;
            return self.height + chrome;
        }
        let asked = self.height + chrome;
        self.cut = (asked > room).then_some(room);
        asked.min(room)
    }
}

/// A window with what it is held to.
type HeldWindow = (gtk4::glib::WeakRef<gtk4::ApplicationWindow>, Rc<Cell<Held>>);

thread_local! {
    static HELD: RefCell<Vec<HeldWindow>> = const { RefCell::new(Vec::new()) };
}

fn held_of(window: &gtk4::ApplicationWindow) -> Option<Rc<Cell<Held>>> {
    HELD.with_borrow_mut(|all| {
        all.retain(|(window, _)| window.upgrade().is_some());
        all.iter()
            .find(|(held, _)| held.upgrade().as_ref() == Some(window))
            .map(|(_, held)| held.clone())
    })
}

/// The content height asked for `window`, also while a shorter work area cuts it.
pub(crate) fn asked_height(window: &gtk4::ApplicationWindow) -> i32 {
    held_of(window)
        .map(|held| held.get())
        .filter(|held| held.cut.is_some() && held.cut == Some(window.default_height()))
        .map_or_else(
            || window.default_height() - default_chrome(window),
            |held| held.height,
        )
}

/// Holds `window` at the `width` asked for, or at the width of its monitor's work area when
/// that is narrower, with a free height from the minimum of [`WindowSpec::PREFERENCES`] up,
/// itself fitted to the work area by the core ([`WindowSpec::fit_min_height`]). Set before the
/// window is shown and again once it is realized, on the monitor it opens on.
///
/// The states [`WindowSpec::PREFERENCES`] forbids are rejected here too ([`deny_forbidden_states`]).
///
/// GTK sets no maximum size on a resizable window (X11 gets only `PMinSize`), so the window
/// manager may still widen it; nothing inside asks for more than this width.
pub fn hold_width(window: &gtk4::ApplicationWindow, width: i32) {
    deny_forbidden_states(window);
    // One set of handlers per window: a later call only changes the width they hold.
    if let Some(held) = held_of(window) {
        held.set(Held {
            width,
            ..held.get()
        });
        apply_held_width(window, &held);
        return;
    }
    let held = Rc::new(Cell::new(Held::at_width(width)));
    HELD.with_borrow_mut(|all| all.push((window.downgrade(), held.clone())));
    apply_held_width(window, &held);
    window.connect_realize(move |window| {
        apply_held_width(window, &held);
        // The shadow margin settles once the compositor configures the surface.
        if let Some(surface) = window.surface() {
            let window = window.downgrade();
            let held = held.clone();
            let retried = Cell::new(0);
            surface.connect_layout(move |surface, _, _| {
                if let Some(window) = window.upgrade() {
                    apply_held_width(&window, &held);
                    watch_work_area(&window, &held);
                    // A configure that repeats the surface size (Mutter sends one when focus
                    // arrives) and lands between a new default width and the next layout sizes
                    // the window instead: GTK keeps the default, as the surface did not change,
                    // and lays out nothing more. One more layout per default width applies it.
                    let default = window.default_width();
                    if default > 0
                        && retried.get() != default
                        && follows_default_size(&window, surface)
                        && content_width(&window, surface) != default - default_chrome(&window)
                    {
                        retried.set(default);
                        window.queue_resize();
                    }
                }
            });
        }
    });
}

/// Applies the hold again each second while the work area cuts the asked height of `window`, so
/// the height comes back when a panel leaves.
// shortcut: polls, because GDK tells of a new work area only through the `xevent` signal, which
// needs unsafe code; upgrade when GDK notifies the work area.
fn watch_work_area(window: &gtk4::ApplicationWindow, held: &Rc<Cell<Held>>) {
    let now = held.get();
    if now.watched || now.cut.is_none() {
        return;
    }
    held.set(Held {
        watched: true,
        ..now
    });
    let window = window.downgrade();
    let held = held.clone();
    gtk4::glib::timeout_add_seconds_local(1, move || {
        if let Some(window) = window.upgrade().filter(|window| window.is_mapped()) {
            apply_held_width(&window, &held);
            if held.get().cut.is_some() {
                return gtk4::glib::ControlFlow::Continue;
            }
        }
        held.set(Held {
            watched: false,
            ..held.get()
        });
        gtk4::glib::ControlFlow::Break
    });
}

pub(super) fn apply_held_width(window: &gtk4::ApplicationWindow, held: &Cell<Held>) {
    let mut now = held.get();
    let asked = now.width;
    let monitor = window
        .surface()
        .and_then(|surface| gtk4::prelude::WidgetExt::display(window).monitor_at_surface(&surface));
    let spec = WindowSpec::PREFERENCES;
    // The shadow is outside the requested content size, but still uses work-area space.
    let surface_margin = 2 * client_shadow(window);
    let unbounded = (asked, px(spec.min_height()), i32::MAX);
    let (width, min_height, room_height) = monitor.map_or(unbounded, |monitor| {
        let area = work_area(&monitor);
        let room = Size {
            width: u32::try_from(area.width()).unwrap_or(0),
            height: u32::try_from(area.height() - surface_margin).unwrap_or(0),
        };
        (
            asked.min((area.width() - surface_margin).max(0)),
            px(spec.fit_min_height(room)),
            area.height(),
        )
    });
    let chrome = default_chrome(window);
    // Without a compositor GDK takes the shadow off the surface the minimum asks for too.
    let width_request_changed = window.width_request() != width + chrome;
    window.set_size_request(width + chrome, min_height + chrome);
    // The height is free, but its default holds the same chrome as the width.
    let height = now.follow_height(window.default_height(), chrome, room_height);
    // The clamp is per apply. The asked width stays: a monitor that is narrower for a moment
    // must not erase it, or the next apply asks for the clamp and the window never grows back.
    held.set(now);
    if width_request_changed {
        // Let the width notification choose the matching form before measuring its minimum.
        window.set_default_size(width + chrome, height);
    }
    let default = window.measure(gtk4::Orientation::Horizontal, -1).0;
    if (window.default_width(), window.default_height()) != (default, height) {
        window.set_default_size(default, height);
    }
}

/// Whether GTK sizes `window` from its default size: a resizable window in no state whose size
/// the compositor fixes (GTK's own rule for remembering the size).
fn follows_default_size(window: &gtk4::ApplicationWindow, surface: &gtk4::gdk::Surface) -> bool {
    use gtk4::gdk::ToplevelState as State;
    let fixed = State::MAXIMIZED
        | State::FULLSCREEN
        | State::TILED
        | State::TOP_TILED
        | State::RIGHT_TILED
        | State::BOTTOM_TILED
        | State::LEFT_TILED
        | State::MINIMIZED;
    window.is_resizable()
        && surface
            .dynamic_cast_ref::<gtk4::gdk::Toplevel>()
            .is_some_and(|toplevel| !toplevel.state().intersects(fixed))
}

/// The width of `window` inside its `surface`: the surface also holds the client-side shadow.
pub(super) fn content_width(window: &gtk4::ApplicationWindow, surface: &gtk4::gdk::Surface) -> i32 {
    surface.width() - 2 * client_shadow(window)
}

/// The client-side shadow margin GTK reserves inside the surface around the window: it also
/// holds without a compositor, where GTK keeps a resize-handle border.
pub(super) fn client_shadow(window: &gtk4::ApplicationWindow) -> i32 {
    window.surface_transform().0 as i32
}

/// What the default width holds besides the content: with a compositor the shadow lies outside
/// it, without one the surface is the default size and the border is inside.
pub(crate) fn default_chrome(window: &gtk4::ApplicationWindow) -> i32 {
    if gtk4::prelude::WidgetExt::display(window).is_composited() {
        0
    } else {
        2 * client_shadow(window)
    }
}

/// The first descendant of `root` of type `T` that `accept` takes.
pub(super) fn find_descendant<T: IsA<gtk4::Widget>>(
    root: &gtk4::Widget,
    accept: &dyn Fn(&T) -> bool,
) -> Option<T> {
    children(root).find_map(|current| match current.downcast_ref::<T>() {
        Some(found) if accept(found) => Some(found.clone()),
        _ => find_descendant(&current, accept),
    })
}

/// The row of `list` that opens the section named `slug`.
pub(super) fn section_row(list: &gtk4::ListBox, slug: &str) -> Option<gtk4::ListBoxRow> {
    children(list.upcast_ref()).find_map(|current| {
        current
            .downcast::<gtk4::ListBoxRow>()
            .ok()
            .filter(|row| row.is_activatable() && row.widget_name() == slug)
    })
}

/// Makes `selector` the compact form of the section list in `navigation`: it lists the rows of the
/// list with the same labels and opens a section through the row's own activation, so the page,
/// the header and the list follow like after a click. Shared by the plain and the libadwaita
/// chrome, which differ only in where the drop-down sits.
///
/// The search is left alone: the section rows stay while the reader searches, and the row is
/// looked up again on each choice, so a query and its results survive the choice like they survive
/// a click in the wide list.
pub fn connect_section_selector(
    selector: &gtk4::DropDown,
    navigation: &gtk4::Widget,
    localizer: &Localizer,
) {
    selector.set_widget_name(COMPACT_SELECTOR_NAME);
    // GTK links a drop-down to its internal label by relation; only the property names it, or the
    // reader hears the section list name twice (WCAG 4.1.2).
    selector.reset_relation(gtk4::AccessibleRelation::LabelledBy);
    selector.update_property(&[gtk4::accessible::Property::Label(
        &localizer.text(tessera_i18n::ids::UI_NAV_SECTIONS_LABEL),
    )]);

    let Some(list) = section_list(navigation) else {
        return;
    };
    // The navigation names each section row after its `SectionId`; a result row has no such name.
    // Only the names and titles are kept, and the live rows are looked up again on each choice.
    let mut slugs = Vec::new();
    let mut titles = Vec::new();
    for current in children(list.upcast_ref()) {
        if let Some(row) = current.downcast_ref::<gtk4::ListBoxRow>()
            && row.is_activatable()
            && let Some(label) = find_descendant::<gtk4::Label>(row.upcast_ref(), &|_| true)
        {
            slugs.push(row.widget_name().to_string());
            titles.push(label.text().to_string());
        }
    }
    let choices: Vec<&str> = titles.iter().map(String::as_str).collect();
    selector.set_model(Some(&gtk4::StringList::new(&choices)));
    if let Some(selected) = list.selected_row() {
        selector.set_selected(selected.index() as u32);
    }

    // Weak: the list already reaches the selector through its own handler.
    let list_ref = list.downgrade();
    let row_slugs = slugs.clone();
    // Set while the list's selection is mirrored here: only a choice made in the selector navigates.
    let mirroring = Rc::new(Cell::new(false));
    let mirrored = Rc::clone(&mirroring);
    selector.connect_selected_notify(move |selector| {
        if mirrored.get() {
            return;
        }
        let Some(slug) = slugs.get(selector.selected() as usize) else {
            return;
        };
        if let Some(list) = list_ref.upgrade()
            && let Some(row) = section_row(&list, slug)
        {
            row.emit_activate();
            // The choice happened in the selector: focus stays there, not on a row that the
            // narrow form hides (WCAG 2.4.3).
            if selector.is_mapped() {
                selector.grab_focus();
            }
        }
    });
    let mirror = selector.clone();
    list.connect_row_selected(move |_, row| {
        if let Some(position) = row.and_then(|row| {
            row_slugs
                .iter()
                .position(|slug| row.widget_name() == slug.as_str())
        }) {
            mirroring.set(true);
            mirror.set_selected(position as u32);
            mirroring.set(false);
        }
    });
}

/// Brings the selector's labels back to the sidebar rows: each choice reads its row. Runs on
/// every model follow, so a change of the offered rows lands without rebuilding the window.
/// Only changed rows are spliced in place, so the selection — and what it activates — never
/// moves.
pub fn refresh_section_selector(selector: &gtk4::DropDown, list: &gtk4::ListBox) {
    let mut slugs = Vec::new();
    let mut titles = Vec::new();
    for current in children(list.upcast_ref()) {
        if let Some(row) = current.downcast_ref::<gtk4::ListBoxRow>()
            && row.is_activatable()
            && let Some(label) = find_descendant::<gtk4::Label>(row.upcast_ref(), &|_| true)
        {
            slugs.push(row.widget_name().to_string());
            titles.push(label.text().to_string());
        }
    }
    let Some(model) = selector.model().and_downcast::<gtk4::StringList>() else {
        return;
    };
    let mut count = 0u32;
    while model.string(count).is_some() {
        count += 1;
    }
    if count == titles.len() as u32 {
        for (at, title) in titles.iter().enumerate() {
            let at = at as u32;
            if model.string(at).as_deref() != Some(title.as_str()) {
                model.splice(at, 1, &[title.as_str()]);
            }
        }
    } else {
        let choices: Vec<&str> = titles.iter().map(String::as_str).collect();
        model.splice(0, count, &choices);
    }
    // A rebuilt shorter list may have lost the selection; it follows the list again.
    let wanted = list.selected_row().and_then(|row| {
        slugs
            .iter()
            .position(|slug| row.widget_name() == slug.as_str())
    });
    if let Some(wanted) = wanted
        && selector.selected() != wanted as u32
    {
        selector.set_selected(wanted as u32);
    }
}

/// Moves the keyboard focus to the selected row of the section list in `navigation`, or to its
/// first row when none is selected.
pub fn focus_section_row(navigation: &gtk4::Widget) {
    let Some(list) = section_list(navigation) else {
        return;
    };
    let first = list.first_child().and_downcast::<gtk4::ListBoxRow>();
    if let Some(row) = list.selected_row().or(first) {
        row.grab_focus();
    }
}

/// The section list in `navigation`: it holds two lists, the results of the search first and the
/// section list after them.
pub(super) fn section_list(navigation: &gtk4::Widget) -> Option<gtk4::ListBox> {
    find_descendant::<gtk4::ListBox>(navigation, &|list| list.widget_name() != "search-results")
}
