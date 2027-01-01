// SPDX-License-Identifier: Elastic-2.0
//! Window-local draft, kept across session changes and refused saves.
use super::profile_editor::{Draft, failed};
use crate::i18n::ids::UI_PE_FILE;
use std::rc::Rc;
use tessera_config::{ProfileEdit, profile_yaml};
use tessera_ui::toolkit::component::{NodeKind, TextRef, TreeNode};

use tessera_ui::extension::{SectionContribution, contributed_change, contributed_of, page_state};
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::awaiting::{Awaiting, MoveQueue, MoveTo};
use tessera_ui::preferences::pages::driver::{PageEffect, PreferencesPage};
use tessera_ui::preferences::pages::rows::RowsError;
use tessera_ui::preferences::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::id::NodeId;

use super::profiles;
use super::profiles_pane::{ProfileChange, ProfilesPaneModel};

/// The change that uses the profile `name`, or Automatic for `None`.
fn use_profile(name: Option<String>) -> PreferencesChange {
    contributed_change(profiles::SECTION, &ProfileChange::Use(name), false)
}

/// The Profiles page of one window.
pub struct ProfilesPageState {
    parent: NodeId,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    tree: Tree,
    sheet: Option<Tree>,
    draft: Option<Draft>,
    file: bool,
    failure: Option<String>,
    focus: Option<NodeId>,
    opener: Option<NodeId>,
    shown: ProfilesPaneModel,
    move_answers: Awaiting<Self>,
    moves: MoveQueue<String>,
}

impl ProfilesPageState {
    /// The page under `parent`, reading the session through `snapshot`.
    #[must_use]
    pub fn new(parent: NodeId, snapshot: Rc<dyn Fn() -> PreferencesModel>) -> Self {
        let model = snapshot();
        let tree = Tree::of(profiles::page(&parent, &model));
        let shown = page_state(&model, profiles::SECTION);
        Self {
            parent,
            snapshot,
            tree,
            sheet: None,
            draft: None,
            file: false,
            failure: None,
            focus: None,
            opener: None,
            shown,
            move_answers: Awaiting::default(),
            moves: MoveQueue::default(),
        }
    }

    fn available(model: &PreferencesModel) -> bool {
        profiles::SECTION.offered(model)
    }
    fn rebuild(&mut self) -> Vec<PageEffect> {
        let model = (self.snapshot)();
        let page = profiles::page_id(&self.parent);
        self.shown = page_state(&model, profiles::SECTION);
        let was_open = self.sheet.is_some();
        let node = if let Some(draft) = &self.draft {
            Some(draft.sheet(&page, &self.shown, self.failure.as_ref()))
        } else if self.file {
            let yaml = profile_yaml(&serde_json::json!({"profiles":self.shown.entries}));
            Some(tessera_ui::preferences::pages::dialogs::sheet(
                &page,
                "file",
                TextRef::new(UI_PE_FILE),
                [
                    TreeNode::new(page.keyed("sheet", "file").child("yaml"), NodeKind::Note)
                        .with_text(TextRef::verbatim(yaml)),
                ],
            ))
        } else {
            None
        };
        self.sheet = node.and_then(Tree::whole);
        if self.sheet.is_none() && (self.file || self.draft.is_some()) {
            self.draft = None;
            self.file = false;
            self.failure = None;
            self.focus = self.opener.take();
        }
        let mut body = profiles::page(&self.parent, &model);
        if self.sheet.is_none()
            && let Some(e) = &self.failure
        {
            body = body.with_child(failed(&page, e));
        }
        self.tree = Tree::of(body);
        let mut effects = vec![PageEffect::Realize];
        if was_open && self.sheet.is_none() {
            effects.push(PageEffect::CloseDialog);
        }
        effects
    }
    fn submit(revision: String, edit: ProfileEdit) -> Vec<PageEffect> {
        vec![PageEffect::Submit(contributed_change(
            profiles::SECTION,
            &ProfileChange::Edit { revision, edit },
            true,
        ))]
    }

    fn queue_move(&mut self, from: usize, target: MoveTo<String>) -> Vec<PageEffect> {
        let Some(row) = self.shown.rows.get(from).filter(|row| row.error.is_none()) else {
            return Vec::new();
        };
        let first = self.moves.push(row.name.clone(), target);
        self.next_move(first)
    }

    fn next_move(&mut self, next: Option<(String, MoveTo<String>)>) -> Vec<PageEffect> {
        let rows = &self.shown.rows;
        let len = rows.iter().take_while(|row| row.error.is_none()).count();
        let Some((name, from, to)) = self.moves.resolve(next, len, |name| {
            rows.iter()
                .position(|row| row.error.is_none() && row.name == *name)
        }) else {
            return Vec::new();
        };
        let change = contributed_change(
            profiles::SECTION,
            &ProfileChange::Edit {
                revision: self.shown.revision(),
                edit: ProfileEdit::Move { from, to },
            },
            true,
        );
        vec![self.move_answers.ask(change, move |page, outcome| {
            page.move_answered(&name, outcome)
        })]
    }

    fn move_answered(&mut self, name: &str, outcome: Result<(), ChangeFailure>) -> Vec<PageEffect> {
        let accepted = outcome.is_ok();
        self.failure = outcome.err().map(|error| error.message().to_owned());
        let mut effects = self.rebuild();
        if accepted
            && self.sheet.is_none()
            && let Some(at) = self
                .shown
                .rows
                .iter()
                .position(|row| row.name == name && row.error.is_none())
        {
            self.focus = Some(profiles::edit_id(
                &profiles::page_id(&self.parent),
                &self.shown,
                at,
            ));
        }
        let next = self.moves.next(accepted);
        effects.extend(self.next_move(next));
        effects
    }
    fn close(&mut self) -> Vec<PageEffect> {
        let page = profiles::page_id(&self.parent);
        if let Some(d) = &mut self.draft
            && d.confirming
        {
            d.confirming = false;
            self.focus = Some(page.keyed("sheet", "edit").child("delete"));
        } else {
            self.focus = self.opener.take();
            self.file = false;
            self.draft = None;
        }
        self.failure = None;
        self.rebuild()
    }
    /// The change the reader asked for with `node`, if any. Turning Automatic off keeps the
    /// profile in force by choosing it by hand; with none in force there is nothing to keep.
    fn change_of(&self, node: &NodeId, input: &Edit) -> Option<PreferencesChange> {
        let page = profiles::page_id(&self.parent);
        match input {
            Edit::Toggle(true) if *node == profiles::automatic_id(&page) => Some(use_profile(None)),
            Edit::Toggle(false) if *node == profiles::automatic_id(&page) => {
                page_state::<ProfilesPaneModel>(&(self.snapshot)(), profiles::SECTION)
                    .active
                    .map(|name| use_profile(Some(name)))
            }
            Edit::Press if *node == profiles::open_config_id(&page) => {
                Some(PreferencesChange::OpenConfigFolder)
            }
            Edit::Press => node
                .key("profile")
                .filter(|name| *node == profiles::use_id(&page, name))
                .map(|name| use_profile(Some(name.to_owned()))),
            _ => None,
        }
    }
}

impl PreferencesPage for ProfilesPageState {
    fn section(&self) -> SectionId {
        profiles::SECTION
    }

    fn dialog(&self) -> Option<&Tree> {
        self.sheet.as_ref()
    }
    fn tree(&self) -> &Tree {
        &self.tree
    }

    fn leave(&mut self) {
        if !Self::available(&(self.snapshot)()) {
            self.draft = None;
            self.sheet = None;
            self.failure = None;
            self.file = false;
            self.opener = None;
            self.focus = None;
        }
    }

    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>> {
        let page = profiles::page_id(&self.parent);
        self.focus = None;
        if !Self::available(&(self.snapshot)()) {
            return None;
        }
        if !self
            .sheet
            .as_ref()
            .unwrap_or(&self.tree)
            .nodes()
            .any(|n| n.id == *node && n.enabled)
        {
            return None;
        }
        let press = matches!(input, Edit::Press);
        if press && matches!(node.name(), Some("close" | "cancel")) {
            return Some(self.close());
        }
        if press && *node == page.child("file") {
            self.opener = Some(node.clone());
            self.file = true;
            return Some(self.rebuild());
        }
        if self.file {
            return None;
        }
        if let Some(draft) = &mut self.draft {
            if press
                && node.name() == Some("save")
                && let Ok((edit, _, _)) = draft.preview()
            {
                return Some(Self::submit(draft.base.revision(), edit));
            }
            if press
                && node.name() == Some("confirm")
                && draft.confirming
                && let Some(index) = draft.index
            {
                return Some(Self::submit(
                    draft.base.revision(),
                    ProfileEdit::Delete { index },
                ));
            }
            self.failure = None;
            draft.input(node, input);
            return Some(self.rebuild());
        }
        if press {
            let rank = |k| node.key(k).and_then(|s| s.parse::<usize>().ok());
            if let Some(i) = rank("up") {
                return Some(self.queue_move(i, MoveTo::Earlier));
            }
            if let Some(i) = rank("down") {
                return Some(self.queue_move(i, MoveTo::Later));
            }
            let edit = rank("edit");
            if *node == profiles::new_id(&page) || edit.is_some() {
                self.failure = None;
                let index = edit.map(|i| self.shown.indices.get(i).copied().unwrap_or(i));
                self.opener = Some(node.clone());
                self.draft = Some(Draft::open(self.shown.clone(), index));
                self.focus = Some(page.keyed("sheet", "edit").child("name"));
                return Some(self.rebuild());
            }
        }
        Some(match self.change_of(node, &input) {
            Some(change) => vec![PageEffect::Submit(change)],
            // A switch the session did not follow goes back to the value it shows.
            None if *node == profiles::automatic_id(&page) && matches!(input, Edit::Toggle(_)) => {
                let mut effects = self.rebuild();
                effects.push(PageEffect::RefreshControl(node.clone()));
                effects
            }
            None => return None,
        })
    }

    fn handle_escape(&mut self) -> Vec<PageEffect> {
        if self.file || self.draft.is_some() {
            self.close()
        } else {
            vec![PageEffect::PassEscape]
        }
    }
    fn follows(&self) -> tessera_ui::preferences::pages::driver::Follow {
        tessera_ui::preferences::pages::driver::Follow::Session
    }
    fn focus_return(&self) -> Option<NodeId> {
        self.focus.clone()
    }
    fn move_item(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        if self.draft.is_some()
            || self.file
            || !Self::available(&(self.snapshot)())
            || from == to
            || [from, to]
                .iter()
                .any(|i| self.shown.rows.get(*i).is_none_or(|r| r.error.is_some()))
        {
            return vec![];
        }
        let target = MoveTo::drop_onto(from, to, self.shown.rows[to].name.clone());
        self.queue_move(from, target)
    }
    fn drop_onto(&self, node: &NodeId, onto: &NodeId) -> Option<(usize, usize)> {
        let rank = |id: &NodeId| {
            self.shown
                .rows
                .iter()
                .position(|r| r.error.is_none() && Some(r.name.as_str()) == id.key("profile"))
        };
        Some((rank(node)?, rank(onto)?))
    }

    fn session_changed(&mut self) -> Vec<PageEffect> {
        self.rebuild()
    }

    fn change_answered(
        &mut self,
        change: &PreferencesChange,
        outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        if let Some(then) = self.move_answers.answered(change) {
            return then(self, outcome.clone());
        }
        if let Some(action) = contributed_of::<ProfileChange>(change, profiles::SECTION) {
            // The profile in use has no "Use now" button, so the pressed one is gone. A sheet that
            // opened in the meantime keeps the focus.
            if matches!(action, ProfileChange::Use(_)) && outcome.is_ok() && self.sheet.is_none() {
                self.focus = Some(profiles::automatic_id(&profiles::page_id(&self.parent)));
            }
            if let ProfileChange::Edit { edit, .. } = action {
                if matches!(edit, ProfileEdit::Move { .. }) {
                    return Vec::new();
                }
                if let Err(e) = outcome {
                    self.failure = Some(e.message().to_owned());
                    if let Some(draft) = &mut self.draft {
                        draft.confirming = false;
                    }
                } else {
                    self.failure = None;
                    let page = profiles::page_id(&self.parent);
                    self.draft = None;
                    let effects = self.rebuild();
                    let edit_button = |at: usize| profiles::edit_id(&page, &self.shown, at);
                    let place = self
                        .opener
                        .as_ref()
                        .and_then(|id| id.key("edit")?.parse::<usize>().ok());
                    self.focus = Some(if let ProfileEdit::Delete { index } = edit {
                        // A priority sort can put the opener at a different rank in the list.
                        let place = place.unwrap_or(index);
                        tessera_ui::preferences::pages::driver::focus_after_removal(
                            place,
                            0..self.shown.rows.len(),
                            edit_button,
                            || profiles::new_id(&page),
                        )
                    } else {
                        // The save can rename the profile and give it another place.
                        let saved = match &edit {
                            ProfileEdit::Save { fields, .. } => fields["name"].as_str(),
                            _ => None,
                        };
                        self.shown
                            .rows
                            .iter()
                            .position(|row| row.error.is_none() && Some(row.name.as_str()) == saved)
                            .or(place.filter(|at| *at < self.shown.rows.len()))
                            .map_or_else(|| profiles::new_id(&page), edit_button)
                    });
                    self.opener = None;
                    return effects;
                }
            }
            return self.rebuild();
        }
        Vec::new()
    }
}

/// Contributes the Profiles section with a [`ProfilesPageState`].
pub struct ProfilesSection;

impl SectionContribution for ProfilesSection {
    fn section(&self) -> SectionId {
        profiles::SECTION
    }

    fn open(
        &self,
        content: NodeId,
        snapshot: Rc<dyn Fn() -> PreferencesModel>,
    ) -> Result<Box<dyn PreferencesPage>, RowsError> {
        Ok(Box::new(ProfilesPageState::new(content, snapshot)))
    }
}
