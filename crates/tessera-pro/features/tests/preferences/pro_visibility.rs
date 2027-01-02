// SPDX-License-Identifier: Elastic-2.0
//! The window consults the same grant snapshot for navigation and page data.
use tessera_app::wiring::{App, StartupEnv, SystemClock, preferences_model, tray_model};
use tessera_app_test_support::ISOLATED_FACTORY;
use tessera_backend::BackendRegistry;
use tessera_pro::access::{FeatureAccess, FreeReason, ProFeature, ProStatus};
use tessera_pro::license::{LicenseSource, ProLicense};
use tessera_pro::preferences::{SECTIONS, pro, window_sessions};

#[rstest::rstest]
#[case::with_folder(true)]
#[case::without_folder(false)]
fn pro_pages_follow_grants_and_the_sessions_folder(#[case] folder: bool) {
    crate::registered();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("settings.yml");
    std::fs::write(&path, "layouts: [tall]\n").unwrap();
    let sessions = dir.path().join("sessions");
    std::fs::create_dir(&sessions).unwrap();
    let (mut app, _) = App::load_with_registry_and_env(
        path,
        "en",
        &BackendRegistry::new().register(&ISOLATED_FACTORY),
        Box::new(SystemClock),
        StartupEnv {
            sessions_dir: folder.then_some(sessions),
            extensions: tessera_pro::extensions()
                .with_license(ProLicense::new(LicenseSource::of(None))),
            ..StartupEnv::hermetic()
        },
    )
    .unwrap();
    for active in [false, true, false, true] {
        let status = if active {
            ProStatus::Licensed { holder: None }
        } else {
            ProStatus::Free(FreeReason::Absent)
        };
        app.with_feature_access(FeatureAccess::offered(status).state());
        let mut model = preferences_model(&app);
        assert!(pro::SECTION.offered(&model));
        let count = if !active {
            0
        } else if folder {
            4
        } else {
            3
        };
        assert_eq!(model.pages.len(), count);
        assert_eq!(
            SECTIONS.iter().filter(|s| s.id.offered(&model)).count(),
            count + 1
        );
        assert_eq!(tray_model(&app).entries.is_empty(), !active || !folder);
        for &feature in ProFeature::ALL {
            assert_eq!(model.features.shows(Some(feature.feature())), active);
        }
        let index = tessera_ui::build_search_index(&tessera_i18n::Localizer::with_locale("en"))
            .offered(&model);
        for section in SECTIONS {
            assert_eq!(
                !index.entries_for(section.id).is_empty(),
                section.id.offered(&model),
                "{:?}",
                section.id
            );
        }
        if !active {
            continue;
        }
        for missing in ProFeature::ALL {
            model.features = ProFeature::ALL
                .iter()
                .filter(|f| *f != missing)
                .map(|f| f.feature())
                .collect();
            for section in SECTIONS {
                let expected = section.requires != Some(missing.feature())
                    && (folder || section.id != window_sessions::SECTION);
                assert_eq!(
                    section.id.offered(&model),
                    expected,
                    "{:?} without {missing:?}",
                    section.id
                );
            }
        }
    }
}

/// The heading a toolkit draws itself is the one of the page tree, and only the page has it: the
/// navigation keeps the short name.
#[test]
fn every_page_is_headed_the_same_by_its_tree_and_for_the_toolkits() {
    use std::rc::Rc;
    use tessera_pro::preferences::sync;
    use tessera_ui::extension::set_page_state;
    use tessera_ui::preferences::sections::section_header_title;
    use tessera_ui::preferences::window_controller::WindowInput;
    use tessera_ui::toolkit::component::HeadingLevel;
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    crate::registered();
    tessera_pro::i18n::register();
    for locale in ["en", "de"] {
        let words = Rc::new(tessera_i18n::Localizer::with_locale(locale));
        let mut model = super::window_sessions::pro();
        set_page_state(&mut model, sync::SECTION, &super::sync::pro_with_conflict());
        let mut ui = UiModel::for_locale(locale);
        ui.preferences = model.clone();
        let pages = PreferencesDraft::from_model(ui).pages(&words);
        let mut window =
            super::sync_folder::controller(words.clone(), Rc::new(move || model.clone()));
        for section in pages.iter().map(|page| page.section) {
            let heading = section_header_title(section, &words);
            window.handle(
                WindowInput::Open {
                    page: Some(section.id().into()),
                },
                &mut Vec::new(),
            );
            assert_eq!(window.shown(), section);
            let tree = window.page().unwrap().tree();
            let title = tree
                .nodes()
                .find(|node| node.heading == Some(HeadingLevel::One))
                .and_then(|node| node.text.as_ref())
                .map(|text| text.resolve(&words));
            assert_eq!(title.as_ref(), Some(&heading), "{locale} {section:?}");
        }
        for page in &pages {
            assert_eq!(
                page.header_title,
                section_header_title(page.section, &words)
            );
            assert_eq!(page.title, page.section.title(&words));
        }
        let sync = pages.iter().find(|page| page.section == sync::SECTION);
        assert!(sync.is_some_and(|page| page.header_title != page.title));
    }
}

/// Keep page data in both snapshots so only the grant can hide a result.
#[test]
fn every_granted_search_result_focuses_its_control_and_disappears_on_loss() {
    use std::rc::Rc;
    use tessera_pro::preferences::{
        agents, profiles,
        profiles_pane::{ProfileRow, ProfilesPaneModel},
        set_access, sync,
    };
    use tessera_ui::extension::set_page_state;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::window_controller::{WindowCommand, WindowInput};
    use tessera_ui::toolkit::component::NodeKind;

    crate::registered();
    tessera_pro::i18n::register();
    let words = Rc::new(tessera_i18n::Localizer::with_locale("en"));
    let mut model = super::window_sessions::pro();
    model.general = super::agents::model("en", tessera_settings::McpMode::Control, &[]).general;
    set_page_state(&mut model, sync::SECTION, &super::sync::pro_with_conflict());
    set_page_state(
        &mut model,
        profiles::SECTION,
        &ProfilesPaneModel {
            rows: vec![ProfileRow {
                name: "desk".into(),
                priority: 1,
                changes: vec!["layouts".into()],
                error: None,
            }],
            ..Default::default()
        },
    );
    let entries = tessera_ui::build_search_index(&words);
    let folder = "layouts.custom-layouts-folder";
    let groups: &[(SectionId, &[&str])] = &[
        (SectionId::Layouts, &["layouts.custom", folder]),
        (
            sync::SECTION,
            &["sync.folder", "sync.now", "sync.conflicts"],
        ),
        (
            agents::SECTION,
            &["application.mcp-enabled", "agents.tools", "agents.connect"],
        ),
        (
            window_sessions::SECTION,
            &["window-sessions.save", "window-sessions.restore"],
        ),
        (
            profiles::SECTION,
            &["profiles.new", "profiles.automatic", "profiles.use"],
        ),
    ];
    for active in [true, false] {
        if !active {
            set_access(
                &mut model,
                &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
            );
        }
        let snapshot = model.clone();
        let mut window =
            super::sync_folder::controller(words.clone(), Rc::new(move || snapshot.clone()));
        let index = entries.clone().offered(&model);
        let mut host = Vec::new();
        for &(section, keys) in groups {
            let layouts = section == SectionId::Layouts;
            assert_eq!(section.offered(&model), layouts || active, "{section:?}");
            window.handle(
                WindowInput::Open {
                    page: Some(section.id().into()),
                },
                &mut host,
            );
            assert_eq!(
                window.shown(),
                if layouts || active {
                    section
                } else {
                    pro::SECTION
                }
            );
            if layouts {
                let tree = window.page().unwrap().tree();
                for kind in [NodeKind::ListRow, NodeKind::Button] {
                    assert_eq!(
                        tree.nodes()
                            .any(|n| n.id.key("row") == Some(folder) && n.kind == kind),
                        active
                    );
                }
            }
            for &key in keys {
                let entry = entries
                    .entries_for(section)
                    .into_iter()
                    .find(|e| e.key == key)
                    .unwrap_or_else(|| panic!("missing {key}"));
                assert_eq!(index.entries().contains(entry), active, "{key}");
                // A short label such as Save can otherwise fall past the hit limit.
                let query = format!("{} {}", section.title(&words), entry.label);
                let hit = index
                    .search(&query)
                    .into_iter()
                    .find(|hit| hit.entry.key == key);
                assert_eq!(hit.is_some(), active, "{key}");
                if !active {
                    assert!(
                        window
                            .page()
                            .unwrap()
                            .tree()
                            .node_of_anchor(&entry.anchor)
                            .is_none(),
                        "{key}"
                    );
                    continue;
                }
                let hit = hit.unwrap();
                if layouts {
                    assert_eq!(hit.entry.anchor, folder);
                }
                host.clear();
                window.handle(
                    WindowInput::SearchHit {
                        section: hit.entry.section,
                        anchor: hit.entry.anchor,
                    },
                    &mut host,
                );
                let node = window
                    .page()
                    .unwrap()
                    .tree()
                    .node_of_anchor(&entry.anchor)
                    .unwrap_or_else(|| panic!("no target for {key}"));
                if layouts {
                    assert_eq!(node.kind, NodeKind::Button);
                }
                assert!(
                    host.contains(&WindowCommand::Focus(node.id.clone())),
                    "{key}"
                );
            }
        }
    }
}
