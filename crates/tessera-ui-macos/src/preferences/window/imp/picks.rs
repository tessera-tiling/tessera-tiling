// SPDX-License-Identifier: GPL-3.0-or-later
//! The window picker, search hits, closing and the size the window fits to.

use super::*;

/// Hands `input` to the window of the process, when it has one.
pub(in crate::preferences::window) fn post(input: WindowInput) {
    if let Some(app) = APP.with_borrow(Clone::clone) {
        app.post(input);
    }
}

/// Runs `f` on the shell state of the window's controller.
pub(in crate::preferences::window) fn with_shell<R>(f: impl FnOnce(&ShellState) -> R) -> Option<R> {
    let app = APP.with_borrow(Clone::clone)?;
    let controller = app.controller.try_borrow().ok()?;
    Some(f(controller.shell()))
}

/// The reader picked the page at `page` in the sidebar: the core decides what it opens.
pub(in crate::preferences::window) fn pick(page: usize) {
    let Some(app) = APP.with_borrow(Clone::clone) else {
        return;
    };
    let picked = PREFS.with_borrow(|prefs| {
        let prefs = prefs.as_ref()?;
        if page == prefs.shown_index() {
            return None;
        }
        Some(
            prefs
                .sections
                .borrow()
                .iter()
                .find(|&&(_, index)| index == page)
                .map(|&(section, _)| section),
        )
    });
    match picked {
        Some(Some(section)) => app.post(WindowInput::SectionPicked(section)),
        Some(None) => {
            let row = app.controller.borrow().shell().permission_nav_row();
            app.post(WindowInput::Edit(
                row,
                tessera_ui::preferences::edit::Edit::Press,
            ));
        }
        None => {}
    }
}

/// The compact pop-up chose a page.
pub(in crate::preferences::window) fn pick_from_picker() {
    let chosen = PREFS.with_borrow(|prefs| {
        let prefs = prefs.as_ref()?;
        selected_index(prefs.section_picker.as_ref()?.view())
    });
    if let Some(index) = chosen {
        pick(index);
    }
}

/// The reader opened the search hit `anchor` of `section`.
pub(in crate::preferences::window) fn search_hit(section: SectionId, anchor: &str) {
    post(WindowInput::SearchHit {
        section,
        anchor: anchor.to_owned(),
    });
    // The switch of the title bar is no node of a page: the window focuses it itself.
    PREFS.with_borrow(|prefs| {
        let target = prefs.as_ref().and_then(|prefs| {
            prefs
                .parts
                .anchors
                .iter()
                .find(|(id, _)| id == anchor)
                .map(|(_, view)| view.clone())
        });
        if let Some(target) = target {
            focus_view(&target);
        }
    });
}

/// The window was closed by the reader or the system.
pub(in crate::preferences::window) fn window_closed() {
    if let Some(app) = APP.with_borrow(Clone::clone) {
        app.cancel_timers();
    }
    post(WindowInput::Closed);
    release_closed_prefs();
}

/// Releases the preferences window after the user closed it, once the close is over: the
/// state is dropped outside the close, and only if no newer window took its place.
pub(in crate::preferences::window) fn release_closed_prefs() {
    crate::platform::runloop::once_after(
        tessera_core::timing::WINDOW_RELEASE_DELAY,
        Box::new(|| {
            // While the app is hidden `Window::is_open` is true for a closed window too.
            let reopened = APP.with_borrow(|app| app.as_ref().is_some_and(|app| app.is_open()));
            let closed = PREFS.with_borrow_mut(|slot| {
                if !reopened
                    && slot.as_ref().is_some_and(|open| {
                        !open.window.is_visible() && !open.window.is_miniaturized()
                    })
                {
                    slot.take()
                } else {
                    None
                }
            });
            drop(closed);
        }),
    );
}

/// The size the window opens with: what the core's [`WindowSpec::fit`] gives it on the
/// visible area of the main screen, or on one `work_area_width` wide when the host
/// reports its own.
pub(crate) fn fitted_size(mtm: MainThreadMarker, work_area_width: Option<u32>) -> Size {
    let mut available = crate::peers::visible_area(mtm);
    if let Some(width) = work_area_width {
        available.width = width;
    }
    WindowSpec::PREFERENCES.fit(available)
}

/// Content width of the window on the main screen, as the core fits it.
pub(crate) fn fixed_width(mtm: MainThreadMarker) -> f64 {
    f64::from(fitted_size(mtm, None).width)
}
