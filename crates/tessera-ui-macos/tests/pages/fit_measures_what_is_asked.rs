// SPDX-License-Identifier: GPL-3.0-or-later
//! Fitting a page measures only the views the core asks for. AppKit solves the whole subtree of a
//! view for each size, on the thread that draws the pictures.
//!
//! No window: the page is a view of a fixed width.
//! `harness = false`: the views only exist on the process main thread.

use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy, NSFont, NSTextField, NSView};
use objc2_foundation::NSSize;
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::{ArrangementChoice, PreferencesModel, WorkspaceLayoutRow};
use tessera_ui_macos::{PageForTest, page_for_test};

use crate::common::{finish, run_case, shown_windows};

/// A session with a layout for each area on each of two monitors, so the Layouts page has the
/// table that changes form with the width.
fn model() -> PreferencesModel {
    let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.per_workspace_layouts = true;
    model.arrangement = ArrangementChoice::IndependentPerOutput;
    model.outputs = vec!["Left".to_owned(), "Right".to_owned()];
    model.workspace_layout_rows = vec![WorkspaceLayoutRow {
        workspace: 1,
        name: String::new(),
        layout: LayoutId::Column,
    }];
    model
}

/// The page of `section` fitted at a width.
fn fitted(mtm: MainThreadMarker, section: SectionId) -> PageForTest {
    let mut page = page_for_test(model(), section, false, mtm);
    page.view.setFrameSize(NSSize::new(890.0, 700.0));
    page.view.layoutSubtreeIfNeeded();
    page.fit();
    page
}

/// Draws every label under `view` with a larger font.
fn enlarge(view: &NSView) {
    if let Some(label) = view.downcast_ref::<NSTextField>()
        && let Some(font) = label.font()
    {
        label.setFont(Some(&NSFont::systemFontOfSize(font.pointSize() * 2.0)));
    }
    for child in &view.subviews() {
        enlarge(&child);
    }
}

/// The size `view` asks for now, in the whole points a fit uses.
fn asked(view: &NSView) -> NSSize {
    let size = view.fittingSize();
    NSSize::new(size.width.ceil(), size.height.ceil())
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    NSApplication::sharedApplication(mtm)
        .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
    let results = [
        run_case(
            mtm,
            "a_page_without_a_folding_table_measures_no_view",
            || {
                for section in [SectionId::Session, SectionId::Rules, SectionId::Shortcuts] {
                    let (viewed, measured) = fitted(mtm, section).viewed_and_measured();
                    assert!(viewed > 0, "{section:?}: no view");
                    assert_eq!(measured, 0, "{section:?}: measured of {viewed} views");
                }
            },
        ),
        run_case(
            mtm,
            "a_page_with_a_folding_table_measures_some_views",
            || {
                let (viewed, measured) = fitted(mtm, SectionId::Layouts).viewed_and_measured();
                assert!(
                    0 < measured && measured < viewed,
                    "measured {measured} of {viewed} views"
                );
            },
        ),
        run_case(
            mtm,
            "a_view_that_changed_is_measured_again_by_the_next_fit",
            || {
                let mut page = fitted(mtm, SectionId::Layouts);
                let before = page.measured();
                enlarge(&page.view);
                page.view.layoutSubtreeIfNeeded();
                let grown: Vec<_> = before
                    .iter()
                    .map(|(view, size)| (view, size.height, asked(view)))
                    .filter(|(_, height, now)| now.height > *height)
                    .collect();
                assert!(!grown.is_empty(), "no measured view grew with its font");
                page.fit();
                let after = page.measured();
                let mut compared = 0;
                for (view, height, now) in grown {
                    // A table that takes its other form drops some of its views.
                    let Some((_, used)) = after.iter().find(|(other, _)| other == view) else {
                        continue;
                    };
                    assert_eq!(*used, now, "the fit used an old size, {height} high before");
                    compared += 1;
                }
                assert!(compared > 0, "no view that grew was measured again");
            },
        ),
    ];
    assert!(shown_windows(mtm).is_empty(), "a window was ordered in");
    finish(&results);
}
