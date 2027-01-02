// SPDX-License-Identifier: GPL-3.0-or-later
//! The core page tree for one state of the provider sweep.

use std::rc::Rc;
use tessera_i18n::Localizer;

use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::preferences::pages::about;
use crate::preferences::pages::areas_state::{AreasPageState, AreasSnapshot};
use crate::preferences::pages::layouts_state::LayoutsPageState;
use crate::preferences::pages::rules::RulesPageState;
use crate::preferences::pages::settings_state::SettingsState;
use crate::preferences::pages::shortcuts::{self, ShortcutsPageState};
use crate::preferences::pages::state::Snapshot;
use crate::preferences::{AboutState, OpenWindowRow, OpenWindows, PreferencesModel, RulesState};
use crate::toolkit::component::Tree;
use crate::toolkit::id::{NodeId, Surface};
use crate::toolkit::profile::Profile;
use crate::view_model::{PreferencesDraft, UiModel};

use super::SessionState;

/// The page of `section` in `session` as the core builds it, under the content column, in the
/// page state `state` names.
pub(super) fn page_tree<P: Profile>(
    section: SectionId,
    state: SessionState,
    (model, windows): (PreferencesModel, Vec<OpenWindowRow>),
    localizer: &Rc<Localizer>,
) -> Tree {
    let window = NodeId::root(Surface::Preferences).child("window");
    let content = window.child("content");
    let draft = || -> Snapshot {
        let model = model.clone();
        Box::new(move || {
            let mut ui = UiModel::for_locale(model.locale);
            ui.preferences = model.clone();
            PreferencesDraft::from_model(ui)
        })
    };
    let snapshot = || {
        let model = model.clone();
        Box::new(move || model.clone()) as Box<dyn Fn() -> PreferencesModel>
    };
    let settings = |section| {
        SettingsState::<P>::new(content.clone(), section, Rc::clone(localizer), draft())
            .expect("the settings page builds")
            .tree()
            .clone()
    };
    match section {
        SectionId::Application | SectionId::Spacing | SectionId::Mouse => settings(section),
        SectionId::Session => {
            let model = model.clone();
            let snapshot = Box::new(move || (model.clone(), OpenWindows::Listed(windows.clone())))
                as AreasSnapshot;
            AreasPageState::new(content, snapshot).tree().clone()
        }
        SectionId::Rules => {
            let rules = RulesState::new(
                model.clone(),
                Rc::clone(localizer),
                Rc::new(move || OpenWindows::Listed(windows.clone())),
                None,
            );
            let mut page = RulesPageState::new(window, rules, snapshot());
            if state == SessionState::RuleEditor {
                page.open_new_rule(None, None);
                return page.dialog().expect("the editor opens").clone();
            }
            page.tree().clone()
        }
        SectionId::Shortcuts => {
            let bases = shortcuts::page_id(&content).child("bases");
            let mut page = ShortcutsPageState::new(content, Rc::clone(localizer), snapshot());
            if state == SessionState::ShortcutsBasesOpen {
                page.on_event(&bases, Edit::Press);
            } else if state == SessionState::ShortcutCollision {
                page.show_conflicts();
            }
            page.tree().clone()
        }
        SectionId::Layouts => {
            let page = LayoutsPageState::<P>::new(content.clone(), Rc::clone(localizer), draft())
                .expect("the layouts page builds");
            if state == SessionState::SaveFailed {
                use crate::preferences::pages::notices::{state::NoticesState, with_band};
                use crate::preferences::{ChangeFailure, PreferencesChange, SessionTerms};
                let mut notices = NoticesState::new(window, content, true, false);
                notices.record(
                    &PreferencesChange::SetMainPaneCount(2),
                    &Err(ChangeFailure::NotSaved {
                        message: "The settings file is read-only".to_owned(),
                        detail: "EACCES".to_owned(),
                    }),
                    SessionTerms::default(),
                );
                with_band(page.tree(), &notices)
            } else if matches!(
                state,
                SessionState::LayoutSuggestion | SessionState::SwapOffer
            ) {
                use crate::preferences::pages::notices::{state::NoticesState, with_band};
                let mut notices = NoticesState::new(window, content, true, false);
                notices.offer_layout_suggestion(&model.layout_suggestions);
                notices.offer_swap(&model.swap_offer, &model.swap_undo);
                with_band(page.tree(), &notices)
            } else {
                page.tree().clone()
            }
        }
        SectionId::About => {
            let state = AboutState::new(model.clone(), Rc::clone(localizer));
            Tree::new(about::page(&content, &state, &model)).expect("the about page is a tree")
        }
        SectionId::Contributed(_) => panic!("the sweep builds only the core pages"),
    }
}
