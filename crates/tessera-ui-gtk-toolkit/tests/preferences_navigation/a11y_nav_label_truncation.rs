// SPDX-License-Identifier: GPL-3.0-or-later
use crate::support;

use std::rc::Rc;
use std::time::Duration;
use support::{settle_for, wait_until};

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::{SectionId, build_search_index};
use tessera_ui_gtk_toolkit::preferences::{NavigationShell, SIDEBAR_WIDTH};

/// The text label inside the section row at `index`.
fn section_label(shell: &NavigationShell, index: i32) -> gtk4::Label {
    let row = shell.list.row_at_index(index).expect("the row exists");
    row.child()
        .and_then(|row_box| row_box.last_child())
        .and_then(|pill| pill.prev_sibling())
        .and_downcast::<gtk4::Label>()
        .expect("the row holds the name label before its badge pill")
}

/// The shell in a sidebar as wide as the chrome makes it, localized to `locale`.
fn shell(locale: &str) -> (gtk4::Window, NavigationShell) {
    gtk4::init().expect("GTK display is available");
    let localizer = Rc::new(Localizer::with_locale(locale));
    let shell = NavigationShell::build(
        localizer,
        build_search_index(&Localizer::with_locale(locale)),
        SectionId::all()[0],
        |_| {},
        |_| {},
    );

    let scrolled = gtk4::ScrolledWindow::builder()
        .hscrollbar_policy(gtk4::PolicyType::Never)
        .vscrollbar_policy(gtk4::PolicyType::Never)
        .build();
    scrolled.set_propagate_natural_width(false);
    scrolled.set_child(Some(&shell.root));
    scrolled.set_size_request(SIDEBAR_WIDTH, -1);

    // The search bar and its results span the window above the sidebar, like the chrome's.
    let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
    column.append(&shell.search_bar);
    column.append(&scrolled);
    let window = gtk4::Window::builder()
        .title(format!("a11y nav truncation - {locale}"))
        .child(&column)
        .build();
    window.present();
    assert!(wait_until(|| window.is_visible()));
    support::settle_layout();

    (window, shell)
}

/// A section name stays on one line of the `NavRowHeight` row the XFCE look pins
/// (`.nav-row`): it ends in an ellipsis when the sidebar is narrower, and the label keeps the
/// whole name for the pointer and the screen reader (WCAG 1.4.4).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn section_names_stay_on_one_line_and_keep_their_whole_name() {
    gtk4::test_synced(|| {
        for locale in tessera_i18n::shipped_locales() {
            let (window, shell) = shell(locale);
            for index in 0..SectionId::all().len() as i32 {
                let label = section_label(&shell, index);
                assert!(
                    label.ellipsize() == gtk4::pango::EllipsizeMode::End && !label.wraps(),
                    "section {index} in locale '{locale}' must end in an ellipsis on one line"
                );
                assert_eq!(
                    label.tooltip_text().as_deref(),
                    Some(label.text().as_str()),
                    "section {index} in locale '{locale}' must offer its whole name"
                );
            }
            window.destroy();
        }
    });
}

/// A section name the sidebar cuts at twice the text scale (WCAG 1.4.4) is still offered whole,
/// in any shipped locale or stock theme: the row keeps its one line.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_cut_section_name_is_offered_whole_at_twice_the_text_scale() {
    gtk4::test_synced(|| {
        let settings = gtk4::Settings::default().expect("GTK settings");
        let normal = settings.gtk_xft_dpi();
        let theme = settings.gtk_theme_name();
        let _restore = support::RestoreDpi::set(&settings, normal * 2);

        // Theme names that GTK lacks fall back to its default, so the loop never fails on a bare host.
        for theme_name in ["Adwaita", "HighContrast"] {
            settings.set_gtk_theme_name(Some(theme_name));
            for locale in tessera_i18n::shipped_locales() {
                let (window, shell) = shell(locale);

                let unnamed: Vec<String> = (0..SectionId::all().len() as i32)
                    .map(|index| section_label(&shell, index))
                    .filter(|label| {
                        label.layout().is_ellipsized()
                            && label.tooltip_text().as_deref() != Some(label.text().as_str())
                    })
                    .map(|label| label.text().to_string())
                    .collect();
                window.destroy();

                assert!(
                    unnamed.is_empty(),
                    "sections {unnamed:?} in locale '{locale}' and theme '{theme_name}' are cut without offering their whole name at twice the text scale (WCAG 1.4.4)"
                );
            }
        }
        settings.set_gtk_theme_name(theme.as_deref());
    });
}

/// The result labels of the open search: the label inside each result button.
fn result_labels(shell: &NavigationShell) -> Vec<gtk4::Label> {
    let mut labels = Vec::new();
    support::walk(shell.results.upcast_ref(), &mut |widget| {
        if let Some(button) = widget.downcast_ref::<gtk4::Button>() {
            support::walk(button.upcast_ref(), &mut |inner| {
                if let Some(label) = inner.downcast_ref::<gtk4::Label>() {
                    labels.push(label.clone());
                }
            });
        }
    });
    labels
}

/// Searches for the longest label of the locale's index, which is the result most likely to be cut.
fn search_longest(shell: &NavigationShell, locale: &str) -> String {
    let index = build_search_index(&Localizer::with_locale(locale));
    let longest = index
        .entries()
        .iter()
        .map(|entry| entry.label.clone())
        .max_by_key(|label| label.chars().count())
        .expect("the index has entries");
    shell.search.set_text(&longest);
    settle_for(25, Duration::from_millis(10));
    longest
}

/// Result labels wrap instead of being ellipsized in every shipped locale (WCAG 1.4.4, 2.4.6).
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_result_labels_wrap_instead_of_being_cut_short() {
    gtk4::test_synced(|| {
        for locale in tessera_i18n::shipped_locales() {
            let (window, shell) = shell(locale);
            let longest = search_longest(&shell, locale);
            let labels = result_labels(&shell);
            assert!(
                labels.iter().any(|label| label.text() == longest),
                "[{locale}] the result for {longest:?} is listed"
            );
            for label in &labels {
                assert!(
                    label.ellipsize() == gtk4::pango::EllipsizeMode::None,
                    "[{locale}] result {:?} must not be ellipsized",
                    label.text()
                );
                assert!(
                    label.wraps(),
                    "[{locale}] result {:?} must wrap",
                    label.text()
                );
            }
            window.destroy();
        }
    });
}

/// No result is cut short at twice the text scale in any locale (WCAG 1.4.4):
/// no label's layout is ellipsized, and, as extras, each label gets at least its
/// minimum width and a height that fits the wrapped text, with the sidebar
/// within the window bounds.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn search_results_are_not_cut_short_at_twice_the_text_scale() {
    gtk4::test_synced(|| {
        let settings = gtk4::Settings::default().expect("GTK settings");
        let normal = settings.gtk_xft_dpi();
        let _restore = support::RestoreDpi::set(&settings, normal * 2);
        for locale in tessera_i18n::shipped_locales() {
            let (window, shell) = shell(locale);
            search_longest(&shell, locale);
            support::settle_layout();

            let labels = result_labels(&shell);
            assert!(
                !labels.is_empty(),
                "[{locale}] longest query must produce results"
            );
            for label in &labels {
                assert!(
                    !label.layout().is_ellipsized(),
                    "[{locale}] result {:?} is ellipsized at twice the text scale",
                    label.text()
                );
                let alloc_w = label.width();
                let alloc_h = label.height();
                let (min_w, _nat_w, _, _) = label.measure(gtk4::Orientation::Horizontal, -1);
                assert!(
                    alloc_w >= min_w,
                    "[{locale}] label {:?} allocated width {alloc_w} < min width {min_w}",
                    label.text()
                );
                let (min_h, _nat_h, _, _) = label.measure(gtk4::Orientation::Vertical, alloc_w);
                assert!(
                    alloc_h >= min_h,
                    "[{locale}] label {:?} allocated height {alloc_h} < measured height {min_h} at width {alloc_w}",
                    label.text()
                );
            }

            // The sidebar width must not exceed the window width (no horizontal clipping).
            assert!(
                shell.root.width() <= window.width(),
                "[{locale}] sidebar width {} exceeds window width {}",
                shell.root.width(),
                window.width()
            );
            window.destroy();
        }
    });
}
