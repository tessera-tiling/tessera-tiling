// SPDX-License-Identifier: GPL-3.0-or-later
//! Uniform [`PreferencesPage`] contract and generic [`PageDriver`] pairing any
//! [`ToolkitFactory`] with any Preferences page state machine.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;

use super::about::Action as AboutAction;
use super::areas_state::{AreasPageState, AreasRequest};
use super::dialogs::{DialogRequest, DialogResult};
use super::layouts_state::LayoutsPageState;
use super::rules::RulesPageState;
use super::settings_state::SettingsState;
use super::shortcuts::ShortcutsPageState;
use super::state::Escape;
use super::unsaved::TakenBack;
use crate::preferences::Segment;
use crate::preferences::change_port::ChangePort;
use crate::preferences::edit::Edit;
use crate::preferences::navigation::SectionId;
use crate::preferences::{ChangeFailure, ClickPickOutcome, OrderArrow, PreferencesChange};
use crate::toolkit::component::{TextRef, Tree};
use crate::toolkit::drawn::DrawnValues;
use crate::toolkit::factory::ToolkitFactory;
use crate::toolkit::id::NodeId;
use crate::toolkit::input::CopyRequest;
use crate::toolkit::profile::Profile;
use crate::toolkit::realize::{Placement, RealizeError, Realizer};
use crate::view_model::{RulesRequest, SettingsRequest};
use crate::{IntegrationResult, OpenError, OpenTarget};

mod page_driver;
mod page_impls;
pub use page_driver::*;

/// Focus the replacement in the same list, its last entry, or New when empty.
/// Positions are in display order and may skip rows belonging to other lists.
pub fn focus_after_removal(
    removed: usize,
    mut positions: impl DoubleEndedIterator<Item = usize>,
    row: impl FnOnce(usize) -> NodeId,
    new: impl FnOnce() -> NodeId,
) -> NodeId {
    let last = positions.next_back();
    positions
        .find(|&at| at >= removed)
        .or(last)
        .map_or_else(new, row)
}

/// Side effect requested by a [`PreferencesPage`] after handling an input event
/// or session refresh.
#[derive(Clone, Debug, PartialEq)]
pub enum PageEffect {
    /// Re-realize the page tree (the state rebuilt its tree).
    Realize,
    /// Refresh a single control peer back to its confirmed tree value.
    RefreshControl(NodeId),
    /// Show an error banner / toast with the given message or catalog id.
    ShowError(String),
    /// Close an active sub-dialog / editor and return focus.
    CloseDialog,
    /// Propagate Escape to close the window.
    PassEscape,
    /// Navigate to another Preferences section.
    Navigate(SectionId),
    /// Show the Shortcuts page on its Conflicts tab (the About warning asked for it).
    ShowShortcutConflicts,
    /// Execute an About page action (copy version, copy report, refresh, etc.).
    AboutAction(AboutAction),
    /// Forward a Settings page request to the window session.
    Settings(SettingsRequest),
    /// Forward an Areas page request to the window session.
    Areas(AreasRequest),
    /// Forward a Rules page request to the window session.
    Rules(RulesRequest),
    /// Open a target in the system's default handler.
    Open(OpenTarget),
    /// Open a native directory chooser, with the action to refocus when it closes; the chosen
    /// folder comes back through [`PreferencesPage::folder_chosen`].
    ChooseFolder {
        action: NodeId,
        initial: Option<std::path::PathBuf>,
    },
    /// Send this change to the session; its answer comes back through
    /// [`PreferencesPage::change_answered`].
    Submit(PreferencesChange),
    /// The user took back a value the session could not write: it is not asked again.
    TakenBack(TakenBack),
    /// Put this text on the clipboard; the outcome comes back through
    /// [`PreferencesPage::copied`].
    Copy(CopyRequest),
    /// Ask the reader this question; the answer comes back through
    /// [`PreferencesPage::question_answered`].
    Ask(DialogRequest),
}

/// What an open page reads again while it is on screen, besides each time it is shown.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Follow {
    /// Nothing: the page changes only when the user edits it.
    Nothing,
    /// The listener of the session (the MCP switch), which comes and goes outside the window.
    Listener,
    /// The session itself (the focus-follows-mouse shortcut).
    Session,
}

/// Uniform contract implemented by all 6 Preferences page state machines.
pub trait PreferencesPage {
    /// The section this page represents.
    fn section(&self) -> SectionId;

    /// The current declared node tree for this page.
    fn tree(&self) -> &Tree;

    /// Returns the effects of a bound message, including an empty list for a quiet
    /// edit. An input with no message returns `None`.
    fn handle_event(&mut self, node: &NodeId, input: Edit) -> Option<Vec<PageEffect>>;

    /// Handles the neutral Escape key.
    fn handle_escape(&mut self) -> Vec<PageEffect>;

    /// Refreshes the page from the latest confirmed model/snapshot.
    fn session_changed(&mut self) -> Vec<PageEffect>;

    /// Whether the existing follow tick has new data to present.
    fn follow_due(&self) -> bool {
        true
    }

    /// A deferred focus request caused by this window's own edit.
    fn session_focus(&mut self) -> Option<NodeId> {
        None
    }

    /// Retexts this page in place. Returns `false` when the controller must rebuild it.
    fn retext(&mut self, _localizer: &Rc<Localizer>) -> bool {
        false
    }

    /// The session answered a change this page asked for with [`PageEffect::Submit`].
    fn change_answered(
        &mut self,
        _change: &PreferencesChange,
        _outcome: &Result<(), ChangeFailure>,
    ) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The clipboard took (or refused, with the reason) the text of [`PageEffect::Copy`]. A
    /// page that confirms the copy itself answers with its effects; an empty answer lets the
    /// window confirm it with a notice.
    fn copied(&mut self, _outcome: Result<(), String>) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The system handler answered this page's [`PageEffect::Open`] request.
    fn target_opened(&mut self, _outcome: Result<(), OpenError>) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The reader chose `folder` in the chooser of [`PageEffect::ChooseFolder`].
    fn folder_chosen(&mut self, _folder: String) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The reader answered the question of [`PageEffect::Ask`].
    fn question_answered(&mut self, _result: &DialogResult) -> Vec<PageEffect> {
        Vec::new()
    }

    /// Show the conflicting shortcuts (the About warning asked for them).
    fn show_conflicts(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }

    /// Open a new rule for the application `app`, with the window `title` (empty: none).
    fn draft_rule(&mut self, _app: &str, _title: &str) -> Vec<PageEffect> {
        Vec::new()
    }

    /// Moves the item at place `from` to place `to`: an area rule on the Rules page, a layout of
    /// the cycle on the Layouts page; any other page ignores it. A refusal comes back as
    /// [`PageEffect::ShowError`]; what the move says and where the focus goes are read through
    /// [`PreferencesPage::announcement`] and [`PreferencesPage::focus_return`].
    fn move_item(&mut self, _from: usize, _to: usize) -> Vec<PageEffect> {
        Vec::new()
    }

    /// Moves an item one place from where it stands when its keyboard move runs. The same place
    /// twice is an item at the edge: the page says why it stays, or waits with the key while an
    /// earlier move is saved.
    fn move_item_by_key(&mut self, from: usize, to: usize) -> Vec<PageEffect> {
        self.move_item(from, to)
    }

    /// The move Alt and `arrow` on `node` asks for, as `(from, to)` for
    /// [`PreferencesPage::move_item_by_key`]: of a layout of the cycle, which has none at the edge,
    /// or of an area rule, which keeps its place there.
    fn reorder(&self, _node: &NodeId, _arrow: OrderArrow) -> Option<(usize, usize)> {
        None
    }

    /// The move a drop of the row `node` onto the row `onto` asks for, as `(from, to)` for
    /// [`PreferencesPage::move_item`]: the places of two layouts or of two area rules, never of
    /// two rows.
    fn drop_onto(&self, _node: &NodeId, _onto: &NodeId) -> Option<(usize, usize)> {
        None
    }

    /// The controller is about to drop this page (the reader left it, the window closed or the
    /// page is rebuilt): end what it armed outside itself, such as a pick by click. Idempotent;
    /// the default holds nothing.
    fn leave(&mut self) {}

    /// How to change the order of the area rules, as words and key caps (empty: this page has
    /// no area rules).
    fn order_hint(&self) -> Vec<Segment> {
        Vec::new()
    }

    /// Start the pick by click a page request asked for; `done` hears how it ended.
    fn begin_pick(&mut self, _done: Box<dyn FnOnce(ClickPickOutcome)>) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The pick by click ended.
    fn pick_ended(&mut self, _outcome: ClickPickOutcome) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The page's own notice and how long it lives, keyed by its revision.
    fn toast_deadline(&self) -> Option<(u64, Duration)> {
        None
    }

    /// The page's own notice is over.
    fn expire_toast(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }

    /// What assistive technology hears after the last input; read right after it.
    fn announcement(&self) -> Option<TextRef> {
        None
    }

    /// The node that takes the focus after the last input; `None`: it stays where it is.
    fn focus_return(&self) -> Option<NodeId> {
        None
    }

    /// The toolkit says the control `node` holds the keyboard focus.
    fn focused(&mut self, _node: &NodeId) {}

    /// A search hit names `anchor`: open what hides it.
    fn reveal(&mut self, _anchor: &str) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The sheet the page keeps over itself, realized with the page under
    /// the window; `None` while it is closed.
    fn dialog(&self) -> Option<&Tree> {
        None
    }

    /// The integration change the reader consented to started running.
    fn integration_started(&mut self) -> Vec<PageEffect> {
        Vec::new()
    }

    /// The running integration change ended with `result`.
    fn integration_finished(
        &mut self,
        _action: crate::IntegrationAction,
        _result: &IntegrationResult,
    ) -> Vec<PageEffect> {
        Vec::new()
    }

    /// What the page reads again while it is on screen; the toolkit asks the open page.
    fn follows(&self) -> Follow {
        Follow::Nothing
    }
}

/// The window question takes precedence over the current page's sheet.
/// Providers with separate layers can read the page layer on its own.
pub fn active_sheet<'a>(
    question: Option<&'a Tree>,
    page: Option<&'a dyn PreferencesPage>,
) -> Option<&'a Tree> {
    question.or_else(|| page.and_then(PreferencesPage::dialog))
}

/// Runs the effects of a page against a session that answers inside
/// [`ChangePort::submit`]: each [`PageEffect::Submit`] goes through `port`, the page hears the
/// answer, and what the page answers with is run in turn. The other effects come back in the
/// order they were asked. A window run by a [`WindowController`](crate::preferences::WindowController)
/// needs none of this: the controller sends the change and hears the answer itself.
///
/// # Panics
///
/// The port did not answer inside `submit`: it belongs to a session on another thread, whose
/// window is driven by the controller.
pub fn settle<P: PreferencesPage + ?Sized>(
    page: &mut P,
    effects: Vec<PageEffect>,
    port: &dyn ChangePort,
) -> Vec<PageEffect> {
    let mut queue: VecDeque<PageEffect> = effects.into();
    let mut rest = Vec::new();
    while let Some(effect) = queue.pop_front() {
        let PageEffect::Submit(change) = effect else {
            rest.push(effect);
            continue;
        };
        let answer = Rc::new(RefCell::new(None));
        let slot = Rc::clone(&answer);
        port.submit(
            change.clone(),
            Box::new(move |outcome| *slot.borrow_mut() = Some(outcome)),
        );
        let outcome = answer
            .take()
            .expect("a port that settles a page answers inside submit");
        for next in page.change_answered(&change, &outcome).into_iter().rev() {
            queue.push_front(next);
        }
    }
    rest
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::PreferencesModel;
    use crate::preferences::pages::about::Action;
    use crate::preferences::pages::about_state::{AboutPageState, Outcome};
    use crate::toolkit::id::Surface;

    #[test]
    fn about_page_state_implements_preferences_page_and_tracks_actions() {
        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let parent = NodeId::root(Surface::Preferences).child("content");
        let model = PreferencesModel::new(&localizer);
        let mut about =
            AboutPageState::new(parent.clone(), Rc::new(move || model.clone()), localizer);

        assert_eq!(about.section(), SectionId::About);
        assert_eq!(about.handle_escape(), vec![PageEffect::PassEscape]);

        let page_id = parent.keyed("page", SectionId::About.id());
        let copy_id = crate::preferences::pages::cards::card_id(&page_id, "identity")
            .child("actions")
            .child("copy");
        let effects = about
            .handle_event(&copy_id, Edit::Press)
            .expect("a bound control");
        assert!(matches!(effects.as_slice(), [PageEffect::Copy(_)]));

        about.record_copy(Action::Copy, Outcome::Done);
        assert!(about.status().line().is_some());
    }

    struct UnitProfile;
    impl Profile for UnitProfile {
        fn accent_uptake(_: crate::accent::AccentPart) -> crate::accent::AccentUptake {
            crate::accent::AccentUptake::SystemAccent
        }
        type Role = ();
        fn role(_kind: crate::toolkit::component::NodeKind) -> Self::Role {}
        fn sidebar_role() -> Self::Role {}
    }

    fn page_set() -> super::super::page_set::PageSet<UnitProfile> {
        use crate::preferences::WindowSession;
        use crate::preferences::pages::notices::state::NoticesState;
        let localizer = Rc::new(tessera_i18n::Localizer::with_locale("en"));
        let model = PreferencesModel::new(&localizer);
        let window = NodeId::root(Surface::Preferences).child("window");
        let content = window.child("content");
        let session = WindowSession::new(
            localizer,
            Rc::new(|_| Ok(())),
            Rc::new(move || model.clone()),
            NoticesState::new(window.clone(), content.clone(), false, false),
        );
        super::super::page_set::PageSet::new(session, window, content)
    }

    #[test]
    fn the_page_set_opens_every_section_as_its_own_page() {
        let pages = page_set();
        for section in SectionId::all().iter().copied() {
            let page = pages.open(section).expect("every section has a page");
            assert_eq!(page.section(), section);
            assert!(
                page.tree().nodes().next().is_some(),
                "{section:?} declares nothing"
            );
        }
    }

    /// A renderer that places nodes at frames it computes itself, as iced does.
    #[derive(Default)]
    struct FramePlaced {
        rendered: Vec<usize>,
        refreshed: Vec<NodeId>,
    }

    impl PageRenderer for FramePlaced {
        fn render(&mut self, tree: &Tree) -> Result<(), RealizeError> {
            self.rendered.push(tree.nodes().count());
            Ok(())
        }
        fn refresh(&mut self, node: &NodeId) {
            self.refreshed.push(node.clone());
        }
    }

    #[test]
    fn effects_reach_a_frame_placed_renderer() {
        let page = page_set().open(SectionId::About).expect("about");
        let node = NodeId::root(Surface::Preferences).child("x");
        let mut renderer = FramePlaced::default();
        apply_effects(
            page.as_ref(),
            &mut renderer,
            &[
                PageEffect::Realize,
                PageEffect::RefreshControl(node.clone()),
                PageEffect::PassEscape,
            ],
        )
        .expect("renders");
        assert_eq!(renderer.rendered, vec![page.tree().nodes().count()]);
        assert_eq!(renderer.refreshed, vec![node]);
    }
}
