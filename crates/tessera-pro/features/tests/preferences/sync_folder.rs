// SPDX-License-Identifier: Elastic-2.0
//! The folder chooser of the Sync page through the window controller: the folder changes only
//! once the session confirms it, a late or failed choice submits nothing and gives the focus back.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_pro::preferences::sync::state;
use tessera_pro::preferences::sync::{SECTION, choose_id, folder_path_id, page_id};
use tessera_pro::preferences::sync_pane::{SyncChange, SyncPaneModel};
use tessera_ui::extension::{contributed_change, set_page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{
    FolderChoice, FolderChoiceId, WindowCommand, WindowController, WindowInput,
};
use tessera_ui::preferences::{ChangeFailure, PreferencesModel, SessionTerms, WindowSession};
use tessera_ui::toolkit::component::{Level, NodeKind};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::profile::Profile;

use crate::registered;

struct UnitProfile;

impl Profile for UnitProfile {
    fn accent_uptake(_: tessera_ui::accent::AccentPart) -> tessera_ui::accent::AccentUptake {
        tessera_ui::accent::AccentUptake::SystemAccent
    }
    type Role = ();
    fn role(_kind: NodeKind) -> Self::Role {}
    fn sidebar_role() -> Self::Role {}
}

fn content() -> NodeId {
    NodeId::root(Surface::Preferences)
        .child("window")
        .child("content")
}

pub(super) fn controller(
    localizer: Rc<Localizer>,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
) -> WindowController {
    let window = NodeId::root(Surface::Preferences).child("window");
    let session = WindowSession::new(
        Rc::clone(&localizer),
        Rc::new(|_| Ok(())),
        snapshot,
        NoticesState::new(window.clone(), content(), true, false),
    )
    .with_sections(tessera_pro::preferences::pages());
    let notices = session.shared_notices();
    WindowController::sharing(notices, SessionTerms::default(), localizer).with_pages(Box::new(
        PageSet::<UnitProfile>::new(session, window, content()),
    ))
}

/// Changes the state of the Sync page in `model` with `edit`.
fn edit_sync(model: &mut PreferencesModel, edit: impl FnOnce(&mut SyncPaneModel)) {
    let mut sync = state(model);
    edit(&mut sync);
    set_page_state(model, SECTION, &sync);
}

fn sync_window() -> (WindowController, Rc<RefCell<PreferencesModel>>, NodeId) {
    registered();
    let localizer = Rc::new(Localizer::with_locale("en"));
    let mut model = PreferencesModel::new(&localizer);
    model.features = [tessera_app::Feature::CONFIG_SYNC].into_iter().collect();
    set_page_state(
        &mut model,
        SECTION,
        &SyncPaneModel {
            folder: Some("/home/ana/old sync".into()),
            ..SyncPaneModel::default()
        },
    );
    let model = Rc::new(RefCell::new(model));
    let snapshot = Rc::clone(&model);
    let mut window = controller(localizer, Rc::new(move || snapshot.borrow().clone()));
    window.handle(
        WindowInput::Open {
            page: Some("sync".into()),
        },
        &mut Vec::new(),
    );
    (window, model, choose_id(&page_id(&content())))
}

fn choose_sync_folder(window: &mut WindowController, button: &NodeId) -> FolderChoiceId {
    let mut host = Vec::new();
    window.handle(WindowInput::Edit(button.clone(), Edit::Press), &mut host);
    let [WindowCommand::ChooseFolder(id, Some(path))] = host.as_slice() else {
        panic!("one chooser requested: {host:?}");
    };
    assert_eq!(path, &PathBuf::from("/home/ana/old sync"));
    *id
}

#[test]
fn sync_folder_only_changes_after_the_setter_confirms() {
    let (mut window, model, button) = sync_window();
    let localizer = Localizer::with_locale("en");
    let saved_path = |window: &WindowController| {
        window
            .page()
            .unwrap()
            .tree()
            .get(&folder_path_id(&page_id(&content())))
            .unwrap()
            .text
            .as_ref()
            .unwrap()
            .resolve(&localizer)
    };
    let mut host = Vec::new();
    let id = choose_sync_folder(&mut window, &button);
    window.handle(WindowInput::Edit(button.clone(), Edit::Press), &mut host);
    assert!(
        host.is_empty(),
        "no second dialog while a choice is pending"
    );
    window.handle(
        WindowInput::FolderChosen(id, FolderChoice::Cancelled),
        &mut host,
    );
    assert_eq!(host, [WindowCommand::Focus(button.clone())]);
    assert_eq!(saved_path(&window), "/home/ana/old sync");

    let picked = "/home/ana/New Sync 📁 ";
    let change = contributed_change(SECTION, &SyncChange::SetFolder(picked.into()), false);
    for outcome in [Err(ChangeFailure::Rejected("not writable".into())), Ok(())] {
        let id = choose_sync_folder(&mut window, &button);
        host.clear();
        window.handle(
            WindowInput::FolderChosen(id, FolderChoice::Selected(picked.into())),
            &mut host,
        );
        assert!(host.contains(&WindowCommand::Submit(change.clone())));
        assert!(host.contains(&WindowCommand::Focus(button.clone())));
        assert_eq!(saved_path(&window), "/home/ana/old sync");
        let expected = if outcome.is_ok() {
            edit_sync(&mut model.borrow_mut(), |sync| {
                sync.folder = Some(picked.into())
            });
            picked
        } else {
            "/home/ana/old sync"
        };
        window.handle(
            WindowInput::ChangeAnswered(change.clone(), outcome),
            &mut host,
        );
        assert_eq!(saved_path(&window), expected);
    }
}

#[rstest::rstest]
#[case::page("page")]
#[case::window("window")]
#[case::access("access")]
fn sync_ignores_a_choice_after_its_scope_is_lost(#[case] scope: &str) {
    let (mut window, model, button) = sync_window();
    let id = choose_sync_folder(&mut window, &button);
    let mut host = Vec::new();
    match scope {
        "page" => {
            window.handle(WindowInput::SectionPicked(SectionId::About), &mut host);
            window.handle(WindowInput::SectionPicked(SECTION), &mut host);
        }
        "window" => {
            window.handle(WindowInput::Closed, &mut host);
            window.handle(
                WindowInput::Open {
                    page: Some("sync".into()),
                },
                &mut host,
            );
        }
        "access" => {
            use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
            tessera_pro::preferences::set_access(
                &mut model.borrow_mut(),
                &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
            );
            window.handle(WindowInput::ModelChanged, &mut host);
            model.borrow_mut().features = [tessera_app::Feature::CONFIG_SYNC].into_iter().collect();
            window.handle(WindowInput::ModelChanged, &mut host);
            window.handle(WindowInput::SectionPicked(SECTION), &mut host);
        }
        _ => unreachable!(),
    }
    host.clear();
    window.handle(
        WindowInput::FolderChosen(id, FolderChoice::Selected("/somewhere".into())),
        &mut host,
    );
    assert!(
        host.is_empty(),
        "a late reply must not submit or move focus: {host:?}"
    );
    assert_ne!(choose_sync_folder(&mut window, &button), id);
}

#[test]
fn sync_chooser_failure_returns_focus_and_says_why() {
    let (mut window, _, button) = sync_window();
    let mut host = Vec::new();
    let id = choose_sync_folder(&mut window, &button);
    window.handle(
        WindowInput::FolderChosen(id, FolderChoice::Failed),
        &mut host,
    );
    assert!(host.contains(&WindowCommand::Focus(button)));
    assert!(
        !host
            .iter()
            .any(|command| matches!(command, WindowCommand::Submit(_)))
    );
    assert!(host.iter().any(|command| matches!(command, WindowCommand::ShowToast(toast) if toast.level == Level::Failure)));
}

#[cfg(unix)]
#[test]
fn sync_never_submits_a_lossy_native_path() {
    use std::os::unix::ffi::OsStringExt;
    let (mut window, _, button) = sync_window();
    let mut host = Vec::new();
    let id = choose_sync_folder(&mut window, &button);
    let path = std::ffi::OsString::from_vec(b"/home/ana/\xff".to_vec()).into();
    window.handle(
        WindowInput::FolderChosen(id, FolderChoice::Selected(path)),
        &mut host,
    );
    assert!(host.contains(&WindowCommand::Focus(button)));
    assert!(
        !host
            .iter()
            .any(|command| matches!(command, WindowCommand::Submit(_)))
    );
}

#[test]
fn losing_sync_announces_the_end_once_and_selects_activate() {
    let (mut window, model, _) = sync_window();
    assert_eq!(window.shown(), SECTION);
    use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};
    tessera_pro::preferences::set_access(
        &mut model.borrow_mut(),
        &FeatureAccess::offered(ProStatus::Free(FreeReason::Absent)),
    );
    model.borrow_mut().pages.clear();
    let mut host = Vec::new();
    let ended = WindowCommand::Announce(tessera_ui::toolkit::component::TextRef::new(
        tessera_i18n::ids::UI_PRO_ENDED,
    ));
    for _ in 0..2 {
        window.handle(WindowInput::ModelChanged, &mut host);
        assert_eq!(window.shown(), tessera_pro::preferences::pro::SECTION);
        assert_eq!(host.iter().filter(|command| **command == ended).count(), 1);
    }
}

#[test]
fn sync_folder_buttons_wrap_and_do_not_stack() {
    let (window, _, _) = sync_window();
    let page = window.page().unwrap();
    let tree = page.tree();
    let buttons = tree
        .get(&tessera_pro::preferences::sync::folder_buttons(&page_id(
            &content(),
        )))
        .expect("the folder buttons group is on the page");
    assert_eq!(
        buttons.layout.compact,
        tessera_ui::toolkit::layout::Compact::Wrap,
        "folder buttons must wrap, not stack, in compact form"
    );
}
