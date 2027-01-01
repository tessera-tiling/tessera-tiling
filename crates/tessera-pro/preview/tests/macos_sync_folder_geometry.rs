// SPDX-License-Identifier: Elastic-2.0
//! The Pro pages on AppKit, one case after another on the main thread (`harness = false`). No case
//! orders a window in.

fn main() -> std::process::ExitCode {
    tessera_backend_test_support::runner::run_cases(
        "tessera-pro-preview",
        "macos_sync_folder_geometry",
        &[
            (
                "sync_folder_buttons_share_a_line_at_430px",
                sync_folder_buttons_share_a_line_at_430px,
            ),
            (
                "pro_pages_fit_in_every_language",
                pro_pages_fit_in_every_language,
            ),
            (
                "one_selected_row_with_its_icon_at_both_scales",
                one_selected_row_with_its_icon_at_both_scales,
            ),
            (
                "the_agents_page_keeps_the_focus_when_it_refreshes",
                the_agents_page_keeps_the_focus_when_it_refreshes,
            ),
        ],
    )
}

#[cfg(target_os = "macos")]
fn sync_folder_buttons_share_a_line_at_430px() {
    pages::in_background(sync_folder_buttons_share_a_line);
}

#[cfg(target_os = "macos")]
fn pro_pages_fit_in_every_language() {
    pages::in_background(pages::every_language_fits);
}

#[cfg(target_os = "macos")]
fn one_selected_row_with_its_icon_at_both_scales() {
    pages::in_background(pages::one_selected_row_with_its_icon);
}

#[cfg(target_os = "macos")]
fn the_agents_page_keeps_the_focus_when_it_refreshes() {
    pages::in_background(pages::a_refresh_keeps_the_focus);
}

#[cfg(target_os = "macos")]
#[path = "../../../tessera-ui-macos/tests/common/cut_text.rs"]
mod cut_text;
#[cfg(target_os = "macos")]
#[path = "macos_pro_pages/pages.rs"]
mod pages;

/// The two buttons of the sync folder share a line in the narrow window.
#[cfg(target_os = "macos")]
fn sync_folder_buttons_share_a_line() {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::NSView;
    use objc2_core_foundation::{CGPoint, CGRect, CGSize};
    use tessera_i18n::Localizer;
    use tessera_pro::preferences::{sync, sync_state::SyncPageState};
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::PreferencesModel;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_macos::peers::AppKitFactory;

    let mtm = MainThreadMarker::new().expect("runner must own the main thread");
    let _extension = tessera_pro_preview::for_capture_page("sync");
    let words = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&words);
    tessera_pro_preview::reference(&mut model);
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    let state = SyncPageState::new(content.clone(), Rc::new(move || model.clone()));
    let tree = state.tree();
    let page = sync::page_id(&content);
    let mut realizer = Realizer::new(AppKitFactory::new(
        mtm,
        Arc::new(UnsupportedOpener),
        Rc::new(|_| {}),
    ));
    realizer.set_compact(true);
    realizer
        .realize(tree, &DrawnValues::DEFAULT, &words, Placement::Containers)
        .expect("containers need no frame");
    let view = |id: &NodeId| {
        realizer
            .factory()
            .view_of(id)
            .unwrap_or_else(|| panic!("no view for {id}"))
    };

    let size = CGSize::new(430.0, 900.0);
    let host = NSView::initWithFrame(NSView::alloc(mtm), CGRect::new(CGPoint::ZERO, size));
    let root = view(&tree.root().id);
    host.addSubview(&root);
    root.widthAnchor()
        .constraintEqualToConstant(size.width)
        .setActive(true);
    root.setFrame(CGRect::new(CGPoint::ZERO, size));
    for _ in 0..2 {
        root.setNeedsLayout(true);
        host.layoutSubtreeIfNeeded();
    }
    let [choose, disable] = [sync::choose_id(&page), sync::disable_id(&page)].map(|id| {
        let view = view(&id);
        view.convertRect_toView(view.bounds(), Some(&host))
    });
    assert!(
        choose.size.width > 0.0
            && disable.size.width > 0.0
            && (choose.origin.y - disable.origin.y).abs() < 1.0
            && choose.origin.x + choose.size.width <= disable.origin.x
            && disable.origin.x + disable.size.width <= size.width,
        "folder buttons are not side by side: {choose:?}, {disable:?}"
    );
    println!("folder buttons at 430 px: {choose:?}, {disable:?}");
}

#[cfg(not(target_os = "macos"))]
fn sync_folder_buttons_share_a_line_at_430px() {
    tessera_backend_test_support::live_session::unrun(
        "sync_folder_buttons_share_a_line_at_430px",
        "macOS",
        "AppKit draws these pages",
    );
}

#[cfg(not(target_os = "macos"))]
fn pro_pages_fit_in_every_language() {
    tessera_backend_test_support::live_session::unrun(
        "pro_pages_fit_in_every_language",
        "macOS",
        "AppKit draws these pages",
    );
}

#[cfg(not(target_os = "macos"))]
fn one_selected_row_with_its_icon_at_both_scales() {
    tessera_backend_test_support::live_session::unrun(
        "one_selected_row_with_its_icon_at_both_scales",
        "macOS",
        "AppKit draws these pages",
    );
}

#[cfg(not(target_os = "macos"))]
fn the_agents_page_keeps_the_focus_when_it_refreshes() {
    tessera_backend_test_support::live_session::unrun(
        "the_agents_page_keeps_the_focus_when_it_refreshes",
        "macOS",
        "AppKit draws these pages",
    );
}
