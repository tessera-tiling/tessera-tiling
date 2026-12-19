// SPDX-License-Identifier: GPL-3.0-or-later
//! The core derives the form of the window from the width a library reports, and declares the
//! final size of the window from the screen: a library only reports a width and applies a size.

use std::cell::RefCell;
use std::rc::Rc;
use tessera_i18n::Localizer;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Size, WindowSpec};
use tessera_ui::view_model::UiModel;

fn context() -> WindowSession {
    let model = UiModel::for_locale("en").preferences;
    let window = NodeId::root(Surface::Preferences).child("window");
    WindowSession::new(
        Rc::new(Localizer::with_locale("en")),
        Rc::new(|_| Ok(())),
        Rc::new(move || model.clone()),
        NoticesState::new(window.clone(), window.child("content"), false, false),
    )
}

const BREAKPOINT: u32 = WindowSpec::PREFERENCES.compact_width();

#[test]
fn the_window_starts_in_the_stacked_form() {
    assert!(context().is_window_narrow());
}

#[test]
fn a_width_at_or_below_the_breakpoint_is_stacked_and_above_it_is_wide() {
    let ctx = context();
    ctx.set_window_width(BREAKPOINT + 1);
    assert!(!ctx.is_window_narrow(), "above the breakpoint");
    ctx.set_window_width(BREAKPOINT);
    assert!(ctx.is_window_narrow(), "at the breakpoint");
    ctx.set_window_width(WindowSpec::PREFERENCES.width());
    assert!(!ctx.is_window_narrow(), "the width a window opens with");
    ctx.set_window_width(1);
    assert!(ctx.is_window_narrow(), "far below the breakpoint");
}

#[test]
fn each_fitter_hears_the_form_once_per_change_of_form_not_of_width() {
    let ctx = context();
    let told = Rc::new(RefCell::new(Vec::new()));
    for _ in 0..2 {
        let told = Rc::clone(&told);
        ctx.on_window_narrow(move |narrow| told.borrow_mut().push(narrow));
    }
    ctx.set_window_width(BREAKPOINT - 100);
    ctx.set_window_width(BREAKPOINT);
    assert!(told.borrow().is_empty(), "the form did not change");
    ctx.set_window_width(BREAKPOINT + 1);
    ctx.set_window_width(BREAKPOINT + 200);
    assert_eq!(*told.borrow(), [false, false], "two fitters, one change");
    ctx.set_window_width(BREAKPOINT);
    assert_eq!(*told.borrow(), [false, false, true, true]);
}

#[test]
fn the_window_size_is_the_spec_size_capped_to_the_screen() {
    let spec = WindowSpec::PREFERENCES;
    let big = Size {
        width: spec.width() + 400,
        height: spec.height() + 400,
    };
    assert_eq!(
        spec.fit(big),
        Size {
            width: spec.width(),
            height: spec.height()
        }
    );
    let small = Size {
        width: BREAKPOINT - 80,
        height: spec.min_height(),
    };
    assert_eq!(spec.fit(small), small);
    let mixed = Size {
        width: spec.width() + 1,
        height: 500,
    };
    assert_eq!(
        spec.fit(mixed),
        Size {
            width: spec.width(),
            height: 500
        }
    );
}

#[test]
fn the_page_column_maximum_is_the_prototype_column() {
    use tessera_ui::toolkit::design_values::DesignValues;
    use tessera_ui::toolkit::names::Measure;
    assert_eq!(DesignValues::metric(Measure::PageColumnMaxWidth), Some(704));
}
