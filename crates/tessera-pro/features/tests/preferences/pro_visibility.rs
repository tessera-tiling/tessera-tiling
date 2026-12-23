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
