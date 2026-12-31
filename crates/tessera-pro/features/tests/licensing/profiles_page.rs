// SPDX-License-Identifier: Elastic-2.0
//! The state of the Profiles page the session fills, and the choice the page sends back.

use tessera_app::FeatureGate;
use tessera_app::wiring::{App, Input, preferences_model};
use tessera_app_test_support::assert_eq;
use tessera_app_test_support::harness::pro;
use tessera_pro::preferences::profiles::SECTION;
use tessera_pro::preferences::profiles_pane::{ProfileChange, ProfilesPaneModel};
use tessera_ui::extension::{contributed_change, page_state};

use crate::session::session_with_access;

const PROFILES: &str = "\
profiles:
  - name: docked
    priority: 10
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
      window-margins: false
  - name: broken
    priority: 500
";

fn choose(session: &mut App, name: &str) -> tessera_app::AppError {
    let change = contributed_change(SECTION, &ProfileChange::Use(Some(name.to_owned())), false);
    session
        .handle(Input::Preferences(change))
        .result
        .expect_err("the choice is refused")
}

#[test]
fn the_page_lists_each_profile_with_what_it_changes_and_the_refused_ones() {
    tessera_pro::i18n::register();
    let (_dir, session) = session_with_access(PROFILES, pro());
    let model = page_state::<ProfilesPaneModel>(&preferences_model(&session), SECTION);
    let words = session.localizer();
    let set = |name: &str, value: String| {
        words.text_with_pairs(
            "ui-profiles-set",
            &[("name", words.text(name)), ("value", value)],
        )
    };
    assert_eq!(model.rows.len(), 2);
    assert_eq!(model.rows[0].name, "docked", "{:?}", model.rows[0].error);
    assert_eq!(model.rows[0].priority, 10, "{:?}", model.rows[0].error);
    assert_eq!(
        model.rows[0].changes,
        [
            set("ui-label-window-margins", words.text("ui-setting-off")),
            set("ui-pe-gap", "12".to_owned()),
        ]
    );
    assert_eq!(model.rows[0].error, None);
    assert_eq!(model.rows[1].name, "broken");
    assert!(model.rows[1].error.is_some());
    assert_eq!(model.active, None);
    assert!(!model.manual);
}

#[test]
fn without_pro_or_for_an_unknown_name_the_choice_is_refused() {
    let (_dir, mut session) =
        session_with_access(PROFILES, tessera_app::uniform_state(FeatureGate::Locked));
    assert_eq!(
        choose(&mut session, "docked").message_id(),
        tessera_i18n::ids::ERROR_PRO_REQUIRED
    );
    let (_dir, mut session) = session_with_access(PROFILES, pro());
    assert_eq!(
        choose(&mut session, "absent").message_id(),
        tessera_i18n::ids::ERROR_PROFILE_NOT_FOUND
    );
    assert_eq!(session.active_profile(), None);
}

#[test]
fn profiles_save_preserves_manual_identity_and_base_until_delete() {
    use tessera_app::PageHost;
    use tessera_config::ProfileEdit;
    let (_dir, mut session) = session_with_access(PROFILES, pro());
    session.install_context_profiles(Box::new(tessera_pro::profiles::ProfileFollower::new(
        std::sync::Arc::new(tessera_pro::profiles::SystemWallClock),
        None,
    )));
    PageHost::use_profile(&mut session, Some("docked")).unwrap();
    let rev = session.profile_facts().revision;
    session
        .save_profiles(
            &rev,
            &ProfileEdit::Save {
                index: Some(0),
                fields: serde_json::json!({"name":"desk"}),
            },
        )
        .unwrap();
    assert_eq!(session.manual_profile().unwrap().as_str(), "desk");
    assert_eq!(session.active_profile().unwrap().as_str(), "desk");
    let rev = session.profile_facts().revision;
    session
        .save_profiles(&rev, &ProfileEdit::Delete { index: 0 })
        .unwrap();
    assert!(session.manual_profile().is_none());
}
#[test]
fn profiles_refuse_stale_and_unwritable_file_without_mutating_session() {
    use tessera_app::PageHost;
    let (dir, mut session) = session_with_access(PROFILES, pro());
    let path = dir.path().join("tessera.yml");
    let rev = session.profile_facts().revision;
    let other = PROFILES.replace("docked", "remote");
    std::fs::write(&path, &other).unwrap();
    let delete = tessera_config::ProfileEdit::Delete { index: 0 };
    assert!(session.save_profiles(&rev, &delete).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), other);
    std::fs::remove_file(&path).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(session.save_profiles(&rev, &delete).is_err());
    assert_eq!(session.config().profiles().0[0].name.as_str(), "docked");
}

mod editor {
    use super::{
        App, Input, ProfilesPaneModel, SECTION, assert_eq, page_state, preferences_model, pro,
        session_with_access,
    };
    use std::cell::RefCell;
    use std::rc::Rc;
    use tessera_pro::preferences::profiles;
    use tessera_pro::preferences::profiles_state::ProfilesPageState;
    use tessera_ui::preferences::edit::Edit;
    use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
    use tessera_ui::preferences::{ChangeFailure, PreferencesChange};
    use tessera_ui::toolkit::component::NodeState;
    use tessera_ui::toolkit::id::{NodeId, Surface};

    const TWO: &str = "\
window-margin-size: 4
profiles:
  - name: docked
    priority: 10
    when:
      time: { days: [mon], from: \"18:00\", to: \"23:00\" }
    set:
      window-margin-size: 12
";
    struct Rig {
        snapshot: Rc<dyn Fn() -> tessera_ui::preferences::PreferencesModel>,
        licensed: Rc<std::cell::Cell<bool>>,
        dir: tempfile::TempDir,
        app: Rc<RefCell<App>>,
        page: ProfilesPageState,
        sheet: NodeId,
        root: NodeId,
    }
    fn rig(text: &str) -> Rig {
        let (dir, session) = session_with_access(text, pro());
        let app = Rc::new(RefCell::new(session));
        let content = NodeId::root(Surface::Preferences)
            .child("window")
            .child("content");
        let read = app.clone();
        let licensed = Rc::new(std::cell::Cell::new(true));
        let seen = licensed.clone();
        let snapshot = Rc::new(move || {
            use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
            let mut model = preferences_model(&read.borrow());
            let status = if seen.get() {
                ProStatus::Licensed { holder: None }
            } else {
                ProStatus::Free(FreeReason::Absent)
            };
            tessera_pro::preferences::set_access(&mut model, &FeatureAccess::offered(status));
            model
        });
        let page = ProfilesPageState::new(content.clone(), snapshot.clone());
        let root = profiles::page_id(&content);
        Rig {
            snapshot,
            licensed,
            dir,
            app,
            page,
            sheet: root.keyed("sheet", "edit"),
            root,
        }
    }
    impl Rig {
        fn pane(&self) -> ProfilesPaneModel {
            page_state(&(self.snapshot)(), SECTION)
        }
        fn open_first(&mut self) {
            let id = profiles::edit_id(&self.root, &self.pane(), 0);
            self.page.handle_event(&id, Edit::Press);
            assert!(self.page.dialog().is_some(), "the sheet opened");
        }
        fn save(&mut self) -> Option<Result<(), String>> {
            let effects = self
                .page
                .handle_event(&self.sheet.child("save"), Edit::Press)?;
            let change = effects.iter().find_map(|e| match e {
                PageEffect::Submit(c) => Some(c.clone()),
                _ => None,
            })?;
            let answer = self
                .app
                .borrow_mut()
                .handle(Input::Preferences(change.clone()))
                .result
                .map(drop);
            let text = answer
                .as_ref()
                .copied()
                .map_err(|e| format!("{:?}", e.message_id()));
            self.page.change_answered(
                &change,
                &answer.map_err(|e| ChangeFailure::Rejected(format!("{:?}", e.message_id()))),
            );
            self.page.session_changed();
            Some(text)
        }
        fn name(&self) -> Option<NodeState> {
            self.page
                .dialog()?
                .nodes()
                .find(|n| n.id == self.sheet.child("name"))
                .map(|n| n.state.clone())
        }
        fn text(&self) -> String {
            std::fs::read_to_string(self.dir.path().join("tessera.yml")).unwrap()
        }
    }

    #[test]
    fn a_save_works_after_an_unrelated_setting_was_saved() {
        let mut r = rig(TWO);
        r.open_first();
        r.page
            .handle_event(&r.sheet.child("name"), Edit::Text("desk".into()));
        r.app
            .borrow_mut()
            .handle(Input::Preferences(PreferencesChange::SetHudDuration(2500)))
            .result
            .unwrap();
        r.page.session_changed();
        let first = r.save();
        let typed = r.name();
        let second = r.save();
        let third = r.save();
        assert!(
            r.text().contains("name: desk"),
            "first {first:?}, typed {typed:?}, retry {second:?}, retry {third:?}\n{}",
            r.text()
        );
    }

    /// A repaired profile moves behind the valid ones, and another broken one takes its place.
    #[test]
    fn a_save_gives_the_focus_to_the_row_of_the_saved_profile() {
        // A field that no profile has keeps an entry out of force until the editor saves it.
        let broken = |name: &str| {
            format!(
                "  - name: {name}\n    colour: red\n    when:\n      \
                 time: {{ days: [tue], from: \"08:00\", to: \"12:00\" }}\n    \
                 set:\n      window-margin-size: 3\n"
            )
        };
        let mut r = rig(&format!("{TWO}{}{}", broken("odd"), broken("other")));
        let at = |r: &Rig, name: &str| {
            let rows = r.pane().rows;
            rows.iter().position(|row| row.name == name).expect(name)
        };
        let edit = |r: &Rig, at| profiles::edit_id(&r.root, &r.pane(), at);

        let before = at(&r, "other");
        r.page.handle_event(&edit(&r, before), Edit::Press);
        r.page
            .handle_event(&r.sheet.child("name"), Edit::Text("repaired".into()));
        assert_eq!(r.save(), Some(Ok(())));
        let after = at(&r, "repaired");
        assert_eq!(r.pane().rows[after].error, None);
        assert_ne!(after, before, "the repair moved the row");
        assert_eq!(r.page.focus_return(), Some(edit(&r, after)));

        r.page.handle_event(&profiles::new_id(&r.root), Edit::Press);
        r.page
            .handle_event(&r.sheet.child("name"), Edit::Text("fresh".into()));
        for on in ["time", "gap-on"] {
            r.page.handle_event(&r.sheet.child(on), Edit::Toggle(true));
        }
        assert_eq!(r.save(), Some(Ok(())));
        assert_eq!(r.page.focus_return(), Some(edit(&r, at(&r, "fresh"))));
    }

    #[test]
    fn a_retry_works_after_a_failed_write() {
        let mut r = rig(TWO);
        r.open_first();
        r.page
            .handle_event(&r.sheet.child("name"), Edit::Text("desk".into()));
        let path = r.dir.path().join("tessera.yml");
        let outside = r
            .text()
            .replace("window-margin-size: 4", "window-margin-size: 5 # mine");
        std::fs::write(&path, &outside).unwrap();
        let first = r.save();
        assert!(first.as_ref().unwrap().is_err());
        assert_eq!(r.text(), outside, "the edit of the editor stays");
        assert_eq!(r.name(), Some(NodeState::Text("desk".into())));
        r.app.borrow_mut().handle(Input::Reload).result.unwrap();
        r.page.session_changed();
        let second = r.save();
        assert!(
            r.text().contains("name: desk") && r.text().contains("5 # mine"),
            "first {first:?} retry {second:?}\n{}",
            r.text()
        );
    }

    #[test]
    fn a_name_without_latin_letters_can_be_saved() {
        let taken = format!("{TWO}  - name: profile-1\n");
        for (name, text, file) in [
            ("Дом", TWO, "profile-1"),
            ("Дом 2", TWO, "profile-1"),
            ("Офис 2", taken.as_str(), "profile-2"),
            ("自宅", TWO, "profile-1"),
            ("회의실", taken.as_str(), "profile-2"),
            ("Casa", TWO, "casa"),
        ] {
            let mut r = rig(text);
            r.open_first();
            r.page
                .handle_event(&r.sheet.child("name"), Edit::Text(name.into()));
            r.app
                .borrow_mut()
                .handle(Input::Preferences(PreferencesChange::SetHudDuration(2500)))
                .result
                .unwrap();
            r.page.session_changed();
            let answer = r.save();
            assert_eq!(answer, Some(Ok(())), "{name}");
            assert!(r.text().contains("hud-duration-ms: 2500"));
            assert!(
                r.text().contains(&format!("name: {file}\n")),
                "{name}: {}",
                r.text()
            );
        }
    }

    #[test]
    fn the_license_ends_during_an_edit() {
        use tessera_ui::preferences::{
            SessionTerms, WindowSession,
            pages::{notices::state::NoticesState, page_set::PageSet},
            window_controller::{WindowController, WindowInput},
        };
        use tessera_ui::toolkit::{component::NodeKind, profile::Profile};
        struct UnitProfile;

        impl Profile for UnitProfile {
            fn accent_uptake(
                _: tessera_ui::accent::AccentPart,
            ) -> tessera_ui::accent::AccentUptake {
                tessera_ui::accent::AccentUptake::SystemAccent
            }
            type Role = ();
            fn role(_kind: NodeKind) -> Self::Role {}
            fn sidebar_role() -> Self::Role {}
        }

        let _ = tessera_ui::register_sections(&tessera_pro::preferences::SECTIONS);
        let _ = tessera_ui::extension::register_icons(tessera_pro::preferences::ICONS);
        let r = rig(TWO);
        let before = r.text();
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let session = WindowSession::new(
            localizer.clone(),
            Rc::new(|_| panic!("unexpected save")),
            r.snapshot.clone(),
            NoticesState::new(window.clone(), content.clone(), true, false),
        )
        .with_sections(tessera_pro::preferences::pages());
        let mut controller =
            WindowController::sharing(session.shared_notices(), SessionTerms::default(), localizer)
                .with_pages(Box::new(PageSet::<UnitProfile>::new(
                    session, window, content,
                )));
        let mut host = Vec::new();
        controller.handle(
            WindowInput::Open {
                page: Some(profiles::SECTION.id().into()),
            },
            &mut host,
        );
        let opener = profiles::edit_id(&r.root, &r.pane(), 0);
        controller.handle(WindowInput::Edit(opener, Edit::Press), &mut host);
        let name = r.sheet.child("name");
        controller.handle(
            WindowInput::Edit(name.clone(), Edit::Text("desk".into())),
            &mut host,
        );
        assert!(
            controller
                .page()
                .unwrap()
                .dialog()
                .unwrap()
                .nodes()
                .any(|n| n.id == name && n.state == NodeState::Text("desk".into()))
        );
        r.licensed.set(false);
        controller.handle(WindowInput::ModelChanged, &mut host);
        assert!(!profiles::SECTION.offered(&(r.snapshot)()));
        assert_eq!(controller.shown(), tessera_pro::preferences::pro::SECTION);
        assert!(controller.page().unwrap().dialog().is_none());
        r.licensed.set(true);
        controller.handle(WindowInput::ModelChanged, &mut host);
        controller.handle(WindowInput::SectionPicked(profiles::SECTION), &mut host);
        assert_eq!(controller.shown(), profiles::SECTION);
        assert!(controller.page().unwrap().dialog().is_none());
        assert_eq!(r.text(), before);
    }
}

#[test]
fn an_edit_submitted_after_grant_loss_cannot_change_the_file() {
    use tessera_app::PageHost;
    let (dir, mut session) = session_with_access(PROFILES, pro());
    let path = dir.path().join("tessera.yml");
    let before = std::fs::read(&path).unwrap();
    let revision = session.profile_facts().revision;
    session.with_feature_access(tessera_app_test_support::harness::free());
    let error = session
        .save_profiles(&revision, &tessera_config::ProfileEdit::Delete { index: 0 })
        .unwrap_err();
    assert_eq!(error.message_id(), tessera_i18n::ids::ERROR_PRO_REQUIRED);
    assert_eq!(std::fs::read(path).unwrap(), before);
}
