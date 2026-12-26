// SPDX-License-Identifier: GPL-3.0-or-later
//! Tests of the native preferences window.
use super::plan::header_switch;
#[cfg(target_os = "macos")]
use super::plan::{Listing, nav_symbol, shell_tree};
#[cfg(target_os = "macos")]
use crate::AppKitUiProvider;
use tessera_i18n::Localizer;
use tessera_ui::preferences::navigation::SECTIONS;
#[cfg(target_os = "macos")]
use tessera_ui::preferences::navigation::{NavRow, SectionId, navigation_rows};
#[cfg(target_os = "macos")]
use tessera_ui::preferences::pages::shell_state::ShellState;
#[cfg(target_os = "macos")]
use tessera_ui::toolkit::component::Symbol;
#[cfg(target_os = "macos")]
use tessera_ui::view_model::PreferencesPage;

#[cfg(target_os = "macos")]
fn pages(provider: &AppKitUiProvider) -> Vec<PreferencesPage> {
    let draft = provider.draft();
    draft.pages(&draft.model.localizer())
}

#[cfg(target_os = "macos")]
fn offered(provider: &AppKitUiProvider) -> impl Fn(SectionId) -> bool {
    let preferences = provider.draft().model.preferences.clone();
    move |section| section.offered(&preferences)
}

#[cfg(target_os = "macos")]
fn listing_with(shell: &ShellState, provider: &AppKitUiProvider, localizer: &Localizer) -> Listing {
    Listing::of(
        &shell_tree(shell, offered(provider), None, None),
        &pages(provider),
        localizer,
    )
}

#[cfg(target_os = "macos")]
fn plan(provider: &AppKitUiProvider, localizer: &Localizer) -> Listing {
    listing_with(&ShellState::default(), provider, localizer)
}

/// The title bar draws the organization switch the shell of the core declares: a switch with
/// the state the session has, named by the core.
#[test]
fn the_title_bar_switch_is_the_one_the_core_shell_declares() {
    for locale in ["en", "pt-BR", "de", "es"] {
        let localizer = Localizer::with_locale(locale);
        for tiling in [true, false] {
            let switch =
                header_switch(&localizer, tiling, false).expect("the shell has the switch");
            assert_eq!(switch.on, tiling, "{locale}");
            assert_eq!(
                switch.anchor,
                tessera_ui::preferences::edit::ControlId::Tiling.id()
            );
            assert_eq!(switch.caption, localizer.text("ui-header-tiling-switch"));
            assert!(switch.enabled && switch.reason.is_none(), "{locale}");

            let paused = header_switch(&localizer, tiling, true).expect("the shell has the switch");
            let reason = localizer.text("ui-header-tiling-switch-permission");
            assert!(!paused.on && !paused.enabled, "{locale}");
            assert_eq!(paused.caption, reason);
            assert_eq!(paused.reason, Some(reason));
        }
    }
}

#[cfg(target_os = "macos")]
fn captions(listing: &Listing) -> Vec<String> {
    use crate::preferences::widgets::SidebarRow;
    listing
        .rows
        .iter()
        .filter_map(|row| match row {
            SidebarRow::Group(title) => Some(title.clone()),
            SidebarRow::Page { .. } | SidebarRow::Separator => None,
        })
        .collect()
}

#[cfg(target_os = "macos")]
#[test]
fn sidebar_mirrors_the_shared_section_table() {
    let provider = AppKitUiProvider::for_locale("en");
    let localizer = Localizer::with_locale("en");
    let plan = plan(&provider, &localizer);

    let rows: Vec<&str> = plan.sections.iter().map(|section| section.slug).collect();
    let offered = offered(&provider);
    // Every section in this process, the contributed ones another test registered included.
    let sections: Vec<SectionId> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| offered(*section))
        .collect();
    let table: Vec<&str> = sections.iter().map(|section| section.id()).collect();
    // Grouped by NavGroup, but every offered section of the table appears exactly once.
    assert_eq!(rows.len(), table.len());
    for slug in &table {
        assert!(rows.contains(slug));
    }
    // A titled group shows its caption only when one of its sections is offered.
    let expected: Vec<String> = navigation_rows(&sections)
        .into_iter()
        .filter_map(|row| match row {
            NavRow::Caption(group) => Some(group.title(&localizer)),
            NavRow::Item(_) | NavRow::Separator => None,
        })
        .collect();
    assert_eq!(captions(&plan), expected);
    assert_eq!(plan.sections[0].slug, SectionId::all()[0].id());
    assert_eq!(provider.model().locale, "en");
}

/// A line sets the untitled About group apart, right above its row, and the Pro page shows
/// a key.
#[cfg(target_os = "macos")]
#[test]
fn the_sidebar_sets_about_apart_and_shows_a_key() {
    use crate::preferences::widgets::SidebarRow;
    use tessera_ui_test_support::conformance::{RealizedNavRow, assert_navigation_rows_match};
    let provider = AppKitUiProvider::for_locale("en");
    let localizer = Localizer::with_locale("en");
    let listing = plan(&provider, &localizer);
    let realized: Vec<RealizedNavRow> = listing
        .rows
        .iter()
        .map(|row| match row {
            SidebarRow::Group(title) => RealizedNavRow::Caption(title.clone()),
            SidebarRow::Page { page, .. } => RealizedNavRow::Item(
                SectionId::from_id(listing.sections[*page].slug).expect("a known section"),
            ),
            SidebarRow::Separator => RealizedNavRow::Separator,
        })
        .collect();
    let offered = offered(&provider);
    let sections: Vec<SectionId> = SectionId::all()
        .iter()
        .copied()
        .filter(|section| offered(*section))
        .collect();
    assert_navigation_rows_match(&sections, &localizer, &realized);
    assert!(realized.contains(&RealizedNavRow::Separator));
}

#[cfg(target_os = "macos")]
#[test]
fn a_contributed_section_shows_its_registered_symbol() {
    use tessera_ui_test_support::test_support::extension::{
        FAKE_ICONS, FAKE_SECTION, FAKE_SECTIONS,
    };

    // This check needs an empty icon registry and a different section set from navigation.
    use tessera_backend_test_support::live_session::{is_rerun, rerun_with_env};
    if !is_rerun() {
        let thread = std::thread::current();
        let name = thread.name().expect("the test thread has the case name");
        let status = rerun_with_env(&["--exact", name], &[], &[]);
        assert!(status.success(), "{name} failed in the child: {status}");
        return;
    }

    tessera_ui::register_sections(&FAKE_SECTIONS).expect("the fake slug is free");
    assert_eq!(nav_symbol(Symbol::Section(FAKE_SECTION)), None);
    tessera_ui::extension::register_icons(FAKE_ICONS).expect("the icons register once");
    assert_eq!(
        nav_symbol(Symbol::Section(FAKE_SECTION)),
        Some(FAKE_SECTION.icon_name())
    );
    let image = crate::preferences::widgets::system_symbol(FAKE_SECTION.icon_name())
        .expect("registered SVG");
    assert!(image.isTemplate());
    assert!(image.size().width > 0.0);
}

/// The sidebar icons of three pages that the first build drew otherwise,
/// and every icon is a symbol the system has.
#[cfg(target_os = "macos")]
#[test]
fn every_sidebar_icon_is_a_system_symbol() {
    assert_eq!(
        nav_symbol(Symbol::Section(SectionId::Session)),
        Some("square.grid.2x2")
    );
    assert_eq!(
        nav_symbol(Symbol::Section(SectionId::Spacing)),
        Some("viewfinder")
    );
    assert_eq!(nav_symbol(Symbol::Disclosure), None);
    // A contributed section, which another test can register in this process, brings its own icon.
    let glyphs = SECTIONS
        .iter()
        .map(|section| Symbol::Section(section.id))
        .chain([Symbol::Permission]);
    for glyph in glyphs {
        let name = nav_symbol(glyph).expect("the table names every nav glyph");
        assert!(
            objc2_app_kit::NSImage::imageWithSystemSymbolName_accessibilityDescription(
                &objc2_foundation::NSString::from_str(name),
                None
            )
            .is_some(),
            "{name} is no system symbol"
        );
    }
}

#[cfg(target_os = "macos")]
#[test]
fn the_sidebar_follows_the_shared_section_order() {
    let mut ui = tessera_ui::view_model::UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let provider = AppKitUiProvider::new(ui);
    let localizer = Localizer::with_locale("en");
    let plan = plan(&provider, &localizer);

    let titles: Vec<&str> = plan
        .sections
        .iter()
        .map(|section| section.title.as_str())
        .collect();
    let offered = offered(&provider);
    let expected: Vec<String> = SectionId::all()
        .iter()
        .filter(|section| offered(**section))
        .map(|section| section.title(&localizer))
        .collect();
    assert_eq!(titles, expected);
}

#[cfg(target_os = "macos")]
#[test]
fn every_section_of_the_table_has_a_page_with_its_heading() {
    let mut ui = tessera_ui::view_model::UiModel::for_locale("en");
    ui.preferences.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    let provider = AppKitUiProvider::new(ui);
    let localizer = Localizer::with_locale("en");
    let pages = pages(&provider);
    let plan = plan(&provider, &localizer);
    for section in &plan.sections {
        // Matched by slug: the heading of the page, not the bare title.
        let page = pages
            .iter()
            .find(|page| page.slug == section.slug)
            .expect("every section has a page");
        assert_eq!(section.heading, page.header_title, "{}", section.slug);
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_section_without_a_page_shows_only_its_title() {
    let provider = AppKitUiProvider::for_locale("en");
    let localizer = Localizer::with_locale("en");
    let mut pages = pages(&provider);
    pages.retain(|page| page.slug != "spacing");
    let plan = Listing::of(
        &shell_tree(&ShellState::default(), offered(&provider), None, None),
        &pages,
        &localizer,
    );
    let general = plan
        .sections
        .iter()
        .find(|section| section.slug == "spacing")
        .expect("appearance section");
    assert_eq!(general.heading, general.title);
}

#[cfg(target_os = "macos")]
#[test]
fn a_section_opener_selects_the_sidebar_position_of_its_page() {
    let provider = AppKitUiProvider::for_locale("en");
    let localizer = Localizer::with_locale("en");
    let plan = plan(&provider, &localizer);

    let offered = offered(&provider);

    let mut seen = Vec::new();
    for section in SectionId::all()
        .iter()
        .copied()
        .filter(|section| offered(*section))
    {
        let index = plan
            .position(section.id())
            .expect("every offered section is in the sidebar");
        assert!(!seen.contains(&index), "{section:?} shares a position");
        seen.push(index);
    }
    assert_eq!(plan.position(SectionId::all()[0].id()), Some(0));
    let mouse = plan.position("mouse").expect("mouse section");
    assert_eq!(plan.sections[mouse].slug, "mouse");
}

/// The permissions page is in the sidebar only while the shell lists it; the core's state
/// says so, and its row leads the General group.
#[cfg(target_os = "macos")]
#[test]
fn the_permissions_page_is_listed_only_while_the_shell_lists_it() {
    use crate::preferences::widgets::SidebarRow;
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let provider = AppKitUiProvider::for_locale(locale);
        let shell = ShellState::default();
        let unlisted = listing_with(&shell, &provider, &localizer);
        assert!(
            !unlisted.rows.iter().any(|row| matches!(
                row,
                SidebarRow::Page { title, .. }
                    if *title == localizer.text("ui-permissions-title")
            )),
            "{locale}: unlisted shows nothing"
        );
        shell.set_permission_listed(true);
        let listed = listing_with(&shell, &provider, &localizer);
        let [
            SidebarRow::Group(caption),
            SidebarRow::Page {
                title,
                symbol,
                page,
                ..
            },
            ..,
        ] = listed.rows.as_slice()
        else {
            panic!("{locale}: the permissions row leads the General group");
        };
        assert_eq!(*caption, localizer.text("ui-nav-label-general"));
        assert_eq!(*title, localizer.text("ui-permissions-title"));
        assert_eq!((*symbol, *page), ("accessibility", listed.sections.len()));
    }
}

/// The sections of the shared table never include the permissions page, so a search over
/// them cannot find it.
#[test]
fn the_section_table_has_no_permissions_page() {
    assert!(
        SECTIONS
            .iter()
            .all(|descriptor| descriptor.slug != tessera_ui::PERMISSIONS_PAGE)
    );
}

#[cfg(target_os = "macos")]
#[test]
fn navigation_fixture_registers_twice_in_one_process() {
    use tessera_ui_test_support::test_support::extension::navigation_fixture::register;
    use tessera_ui_test_support::test_support::test_env::{is_rerun, rerun_with_env};
    // Another test of this library can register other sections first when `cargo test` runs it in
    // one process.
    if !is_rerun() {
        let (_, module) = module_path!()
            .split_once("::")
            .expect("a module of the crate");
        let name = format!("{module}::navigation_fixture_registers_twice_in_one_process");
        let status = rerun_with_env(&["--exact", &name], &[], &[]);
        assert!(
            status.success(),
            "{name} failed in its own process: {status}"
        );
        return;
    }

    let first = register();
    let second = register();
    assert!(!first.is_empty());
    assert_eq!(first.len(), second.len());
    for (left, right) in first.iter().zip(&second) {
        assert_eq!(left.section(), right.section());
        assert!(!std::sync::Arc::ptr_eq(left, right));
    }
}

#[cfg(target_os = "macos")]
#[test]
fn pro_pages_follow_the_license_in_an_open_window() {
    use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
    use tessera_ui_test_support::test_support::test_env::{is_rerun, rerun_with_env};
    // The registry of the sections serves a whole process, and `cargo test` runs this library in one.
    if !is_rerun() {
        let (_, module) = module_path!()
            .split_once("::")
            .expect("a module of the crate");
        let name = format!("{module}::pro_pages_follow_the_license_in_an_open_window");
        let status = rerun_with_env(&["--exact", &name], &[], &[]);
        assert!(
            status.success(),
            "{name} failed in its own process: {status}"
        );
        return;
    }
    let _pages = register();
    let words = tessera_i18n::Localizer::with_locale("en");
    let mut model = tessera_ui::PreferencesModel::new(&words);

    let shell = ShellState::default();
    for active in [false, true, false, true] {
        let expected = update(&mut model, active);
        let listing = super::plan::listing_of_model(&shell, &model, &words);
        for (section, visible) in expected {
            assert_eq!(
                listing.sections.iter().any(|row| row.slug == section.id()),
                visible
            );
            let index = crate::preferences::pages::search_index(&words, &model);
            assert_eq!(
                index
                    .search(&section.title(&words))
                    .iter()
                    .any(|hit| hit.entry.section == section),
                visible
            );
            assert_eq!(
                listing.positions().iter().any(|(id, _)| *id == section),
                visible
            );
        }
    }
}

#[test]
fn the_shown_page_follows_its_new_position_after_reload() {
    use super::plan::shown_index;
    use tessera_ui::SectionId::{About, Application, Layouts};
    let short = [(Application, 0), (About, 1)];
    let long = [(Application, 0), (Layouts, 1), (About, 2)];
    assert_eq!(shown_index(Some(About), &short), 1);
    assert_eq!(shown_index(Some(About), &long), 2);
    assert_eq!(shown_index(Some(Application), &short), 0);
    assert_eq!(shown_index(None, &short), 2);
}
