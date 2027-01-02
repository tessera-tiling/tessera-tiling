// SPDX-License-Identifier: GPL-3.0-or-later
//! The Preferences window state machine the core owns. A provider reports what happened with one
//! [`WindowInput`] and obeys the [`WindowCommand`]s the controller sends to its [`WindowHost`]; it
//! keeps no section, no page state, no timer, no question queue and no Escape rule of its own.
//!
//! The controller sits next to [`WindowSession`](super::WindowSession) until every provider has
//! migrated; it reuses the shell state ([`ShellState`], [`WindowPhase`]) and the notices
//! ([`NoticesState`]) the session pages already read. With a [`PageOpener`] it also opens the
//! page of the section shown and runs every [`PageEffect`] and page request itself.

use std::cell::{Ref, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use tessera_i18n::Localizer;

use super::change_port::ANSWER_TIMEOUT;
use super::edit::{ControlId, Edit};
use super::pages::about::Action as AboutAction;
use super::pages::areas_state::AreasRequest;
use super::pages::dialogs::{DialogRequest, DialogResult, DialogsState};
use super::pages::driver::{PageEffect, PreferencesPage};
use super::pages::notices::lifetime;
use super::pages::notices::state::NoticesRequest;
use super::pages::notices::state::NoticesState;
use super::pages::rows::RowsError;
use super::pages::shell_state::{ShellState, WindowPhase};
use super::{ChangeFailure, ClickPickOutcome, PreferencesChange, SessionTerms};
use super::{OrderArrow, Segment};
use crate::SectionId;
use crate::toolkit::component::{Level, NodeKind, NodeState, TextRef, Tree, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::input::CopyRequest;
use crate::view_model::{RulesRequest, SettingsRequest};
use crate::{Confirmed, IntegrationResult, OpenError, OpenTarget};

mod actions;
mod dispatch;
mod history;
mod lifecycle;
pub(crate) mod restore;
mod timers;
pub(super) mod values;
pub use restore::{restore_button, restore_foot, restore_help};

/// The number that names one timer the controller armed; a timer that fires after a newer one
/// was armed for the same purpose is ignored.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TimerId(pub u64);

/// A page notice's identity, unchanged while its expiry is held and started again.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageToastId(TimerId);

impl PageToastId {
    /// The opaque identifier a native bridge can carry across its UI event boundary.
    #[must_use]
    pub const fn value(self) -> u64 {
        self.0.0
    }
}

/// Identifies the latest open request of the active page.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageOpenId(u64);

/// Identifies one directory chooser request in a Preferences window.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct FolderChoiceId(pub u64);

/// The native directory dialog either selects one local directory, cancels, or fails.
#[derive(Debug)]
pub enum FolderChoice {
    Selected(PathBuf),
    Cancelled,
    Failed,
}

pub const FOLDER_DIALOG_POLL_MS: i32 = 50;

impl FolderChoice {
    pub fn from_local_selection(accepted: bool, path: Option<PathBuf>) -> Self {
        match path {
            Some(path) if accepted && !path.as_os_str().is_empty() => Self::Selected(path),
            _ => Self::Cancelled,
        }
    }
}

/// What happened to the window, as the provider reports it.
#[derive(Debug)]
pub enum WindowInput {
    Undo,
    UndoKey {
        button_focused: bool,
    },
    ToastHeld {
        toast: NodeId,
        held: bool,
    },
    /// The reader (or the app) asked for the window, optionally on the page of `page` (a section
    /// slug or the permissions page). An open window that shows this page only comes forward.
    Open {
        page: Option<String>,
    },
    /// The reader pressed Alt and `arrow` on the node `node`: a cycle row or the card of the
    /// layout shown, the row of an area rule or a control in it. The page ignores any other node.
    Reorder {
        node: NodeId,
        arrow: OrderArrow,
    },
    /// The reader dropped the row `node` of a reorderable list onto its row `onto`: what the
    /// dragged row shows takes the place of the other. Rows are named and never counted, because
    /// one rule can have several rows.
    Drop {
        node: NodeId,
        onto: NodeId,
    },
    /// The window was closed by the system or the reader.
    Closed,
    /// The reader edited the node `0`: of the shell, of the page shown or of the open question.
    Edit(NodeId, Edit),
    /// The node `0` took the keyboard focus.
    Focused(NodeId),
    /// The neutral Escape key reached the window.
    Escape,
    /// The window is this wide, in logical pixels.
    Width(u32),
    /// The reader picked a section in the compact selector or a search hit.
    SectionPicked(SectionId),
    /// The text of the search field.
    Search(String),
    /// A part of the window asks the reader `request`; focus goes back to `focus_return` after.
    Ask {
        request: DialogRequest,
        focus_return: Option<NodeId>,
    },
    /// Ask for consent to install the currently absent integration.
    AskIntegrationInstall,
    /// The open question was dismissed by the toolkit (its native surface closed).
    QuestionClosed,
    /// A timer the controller armed fired.
    Timer(TimerId),
    /// The current page notice's Undo control gained or lost focus or pointer hover.
    PageToastHeld {
        toast: PageToastId,
        held: bool,
    },
    /// A part of the window asks to send `0` to the session.
    Submit(PreferencesChange),
    /// The session answered a change the window sent.
    ChangeAnswered(PreferencesChange, Result<(), ChangeFailure>),
    /// The clipboard took the text of [`WindowCommand::Copy`], or refused it with this reason.
    Copied(Result<(), String>),
    /// The system handler answered a page's [`WindowCommand::OpenPageTarget`].
    PageTargetOpened(PageOpenId, Result<(), OpenError>),
    /// The directory chooser closed with this outcome.
    FolderChosen(FolderChoiceId, FolderChoice),
    /// The pick by click a page started ended.
    PickEnded(ClickPickOutcome),
    /// The reader chose the search hit `anchor` in `section`.
    SearchHit {
        section: SectionId,
        anchor: String,
    },
    /// The integration change of [`WindowCommand::RunIntegration`] started running.
    IntegrationStarted,
    /// The integration change ended with this result.
    IntegrationEnded(IntegrationResult),
    /// The session model changed.
    ModelChanged,
    /// The interface language changed to `0`.
    LanguageChanged(Rc<Localizer>),
    /// The colour scheme changed.
    SchemeChanged,
}

/// What the controller asks the provider to do.
#[derive(Debug, PartialEq)]
pub enum WindowCommand {
    /// Bring the window to the reader: create it when there is none, restore it when it is
    /// minimized, and raise it with the focus. A toolkit that cannot ask the system for that shows
    /// the same page in a new window, unless the reader works in the open one.
    Present,
    /// Show the page of `0` ([`WindowController::page`]) and select its sidebar row.
    Show(SectionId),
    /// Show the permissions page.
    ShowPermissions,
    /// Ask the system for the permission it withholds; the page shown stays.
    AskPermission,
    /// Bring the peers of the shown page to its rebuilt tree.
    Render,
    /// Bring the control `0` back to the value its tree holds.
    Refresh(NodeId),
    /// Lay the window out in its narrow (`true`) or wide form.
    Form { narrow: bool },
    /// Float `0` over the window.
    ShowToast(Box<TreeNode>),
    /// Take the toast away.
    HideToast,
    /// Call back with [`WindowInput::Timer`] after the duration.
    ArmTimer(TimerId, Duration),
    /// Ask the reader `0`; with a page set, [`WindowController::question`] is its tree.
    OpenQuestion(DialogRequest),
    /// Close the open question.
    CloseQuestion,
    /// Move keyboard focus to `0`.
    Focus(NodeId),
    /// Say `0` through the platform's announcement, without drawing it.
    Announce(TextRef),
    /// Empty the search field.
    ClearSearch,
    /// Rebuild the window in the new language, keeping [`WindowController::carried`].
    Retext,
    /// Repaint with the new colour scheme.
    SetScheme,
    /// Close (hide) the window.
    Close,
    /// Send `0` through the window's [`ChangePort`](super::change_port::ChangePort) and report
    /// the answer with [`WindowInput::ChangeAnswered`].
    Submit(PreferencesChange),
    /// Put `0` on the clipboard and report with [`WindowInput::Copied`].
    Copy(String),
    /// Open `0` in the system default browser.
    OpenUrl(String),
    /// Open the page's target and report its outcome with [`WindowInput::PageTargetOpened`].
    OpenPageTarget(PageOpenId, OpenTarget),
    /// Open an owner-bound directory chooser and report [`WindowInput::FolderChosen`].
    ChooseFolder(FolderChoiceId, Option<PathBuf>),
    /// Run the integration change with the reader's original consent.
    RunIntegration(Confirmed),
    /// An About action that needs a platform service, such as the diagnostic report.
    About(AboutAction),
}

/// The provider side: it obeys commands and reports input back through
/// [`WindowController::handle`].
pub trait WindowHost {
    /// Carries out `command` with native widgets.
    fn apply(&mut self, command: WindowCommand);
}

/// A host that only records what it was asked, in order.
impl WindowHost for Vec<WindowCommand> {
    fn apply(&mut self, command: WindowCommand) {
        self.push(command);
    }
}

/// Opens the page state of a section and speaks to the session the pages share:
/// [`PageSet`](super::pages::page_set::PageSet) is the one implementation.
pub trait PageOpener {
    /// Resolve a navigation request against the current snapshot.
    fn resolve(&self, wanted: SectionId) -> SectionId {
        wanted
    }
    fn snapshot(&self) -> Option<super::PreferencesModel> {
        None
    }
    /// Controls a contributed section includes in Restore this page.
    fn restorable_controls(&self, _section: SectionId) -> &'static [ControlId] {
        &[]
    }
    /// The page of `section`.
    ///
    /// # Errors
    ///
    /// The rows of a settings or layouts page could not be declared.
    fn open(&self, section: SectionId) -> Result<Box<dyn PreferencesPage>, RowsError>;
    /// The pages speak `localizer` from now on.
    fn set_localizer(&self, localizer: Rc<Localizer>);
}

/// A copy waiting for the clipboard's answer.
enum Copying {
    /// Text the controller put there, with the confirmation the window says when the page
    /// does not.
    Text(CopyRequest),
    /// Text a platform service put there (the diagnostic report).
    Platform,
}

#[derive(Clone, Copy)]
struct PageToast {
    id: PageToastId,
    revision: u64,
    duration: Duration,
    timer: Option<TimerId>,
}

/// What a rebuilt window keeps from the one it replaces.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CarriedState {
    pub section: SectionId,
    pub permissions: bool,
    pub search: String,
    pub focus: Option<NodeId>,
}

/// The state machine of one Preferences window.
pub struct WindowController {
    shell: ShellState,
    phase: WindowPhase<()>,
    notices: Rc<RefCell<NoticesState>>,
    terms: SessionTerms,
    open: bool,
    narrow: Option<bool>,
    search: String,
    history: history::History,
    /// The session as the band last followed it.
    seen: Option<super::PreferencesModel>,
    toast: Option<TimerId>,
    timers: u64,
    questions: VecDeque<(DialogRequest, Option<NodeId>)>,
    /// A language change that arrived while a question was open.
    retext_pending: bool,
    /// The changes sent and not answered yet, with the timer that ends the wait.
    waiting: Vec<(TimerId, PreferencesChange)>,
    /// The changes whose wait ended; their late answers are dropped.
    expired: Vec<PreferencesChange>,
    /// The changes the band asks again after the one that waits for its answer.
    resend: VecDeque<PreferencesChange>,
    /// The control a page edit came from while the page handles it.
    editing: Option<NodeId>,
    /// The changes page edits asked for and not answered yet, with the control of each: a
    /// change that fails puts its control back to the value the page holds.
    edited: Vec<(PreferencesChange, NodeId)>,
    /// Whether this window asked for a licence change that may wait for the credential store.
    license_asked: bool,
    /// The restore of the layouts the reader confirmed and the session has not answered yet:
    /// the window says it is done only when the answer is `Ok`.
    restoring: Option<PreferencesChange>,
    localizer: Rc<Localizer>,
    pages: Option<Box<dyn PageOpener>>,
    page: Option<Box<dyn PreferencesPage>>,
    /// The pages the reader left while the window stayed open: each keeps what the reader
    /// typed and did not confirm, for when the reader comes back to it.
    left: Vec<Box<dyn PreferencesPage>>,
    dialogs: Option<DialogsState>,
    /// The copy the clipboard has not answered yet.
    copying: Option<Copying>,
    pending_integration: Option<crate::IntegrationAction>,
    open_sequence: u64,
    pending_open: Option<PageOpenId>,
    pending_folder: Option<(FolderChoiceId, Option<NodeId>)>,
    page_toast: Option<PageToast>,
    focus: Option<NodeId>,
    /// Whether the page's own sheet (the rule editor) is open: it holds a rebuild back.
    page_sheet: bool,
    /// Where the pick by click reports its end: the provider's event loop.
    inbox: Option<Rc<dyn Fn(WindowInput)>>,
}

impl WindowController {
    /// A closed window whose notices are `notices`, worded with `terms` in `localizer`.
    #[must_use]
    pub fn new(notices: NoticesState, terms: SessionTerms, localizer: Rc<Localizer>) -> Self {
        Self::sharing(Rc::new(RefCell::new(notices)), terms, localizer)
    }

    /// A closed window whose notices are the ones `notices` shares with its session.
    #[must_use]
    pub fn sharing(
        notices: Rc<RefCell<NoticesState>>,
        terms: SessionTerms,
        localizer: Rc<Localizer>,
    ) -> Self {
        crate::preview::artwork::load_artwork_fonts();
        Self {
            shell: ShellState::default(),
            phase: WindowPhase::default(),
            notices,
            terms,
            open: false,
            narrow: None,
            search: String::new(),
            history: history::History::default(),
            seen: None,
            toast: None,
            timers: 0,
            questions: VecDeque::new(),
            retext_pending: false,
            waiting: Vec::new(),
            expired: Vec::new(),
            resend: VecDeque::new(),
            editing: None,
            edited: Vec::new(),
            license_asked: false,
            restoring: None,
            localizer,
            pages: None,
            page: None,
            left: Vec::new(),
            dialogs: None,
            copying: None,
            pending_integration: None,
            open_sequence: 0,
            pending_open: None,
            pending_folder: None,
            page_toast: None,
            focus: None,
            page_sheet: false,
            inbox: None,
        }
    }

    /// The window opens the page of each section through `pages` and runs its effects.
    #[must_use]
    pub fn with_pages(mut self, pages: Box<dyn PageOpener>) -> Self {
        self.dialogs = Some(DialogsState::new());
        self.pages = Some(pages);
        self
    }

    /// The provider's event loop: what ends later (the pick by click) is posted there.
    #[must_use]
    pub fn with_inbox(mut self, inbox: Rc<dyn Fn(WindowInput)>) -> Self {
        self.inbox = Some(inbox);
        self
    }

    /// The section shown.
    #[must_use]
    pub fn shown(&self) -> SectionId {
        self.shell.shown()
    }

    /// Whether the window is open.
    #[must_use]
    pub const fn is_open(&self) -> bool {
        self.open
    }

    /// The text in the search field.
    #[must_use]
    pub fn search(&self) -> &str {
        &self.search
    }

    /// The shell state the shell tree is built from.
    #[must_use]
    pub const fn shell(&self) -> &ShellState {
        &self.shell
    }

    /// The notices of the window.
    #[must_use]
    pub fn notices(&self) -> Ref<'_, NoticesState> {
        self.notices.borrow()
    }

    /// The page shown, when the window has a page set.
    #[must_use]
    pub fn page(&self) -> Option<&dyn PreferencesPage> {
        self.page.as_deref()
    }

    /// The shown page with the current window notices in its head.
    #[must_use]
    pub fn finished_page(&self) -> Option<Tree> {
        let page = self.page()?;
        let tree = super::pages::notices::with_band(page.tree(), &self.notices.borrow());
        let Some(session) = self.snapshot() else {
            return Some(tree);
        };
        // The restore changes what the session holds, which is not what the page shows while a
        // change waits to be saved.
        let mut root = tree.root().clone();
        restore::foot(
            &mut root,
            page.section(),
            self.restorable_controls(),
            &session,
        );
        Some(Tree::of(root))
    }

    /// Whether the number `node` of the page shown can move by `by` while its box reads `typed`.
    /// A library asks for each button as it draws the page, so this does not finish the page: what
    /// finishing adds holds no number.
    #[must_use]
    pub fn can_step(&self, node: &str, by: i32, typed: &str) -> bool {
        self.page()
            .and_then(|page| page.tree().nodes().find(|held| held.id.to_string() == node))
            .is_some_and(|held| {
                let NodeState::Number(number) = &held.state else {
                    return false;
                };
                let (down, up) = number.steps(typed);
                held.enabled && if by < 0 { down } else { up }
            })
    }

    fn restorable_controls(&self) -> &'static [ControlId] {
        self.pages
            .as_ref()
            .map_or(&[], |pages| pages.restorable_controls(self.shown()))
    }

    /// How to change the order of the area rules, as words and key caps; empty when the page
    /// shown has none.
    #[must_use]
    pub fn order_hint(&self) -> Vec<Segment> {
        self.page()
            .map(PreferencesPage::order_hint)
            .unwrap_or_default()
    }

    /// The tree of the open question, when the window has a page set.
    #[must_use]
    pub fn question(&self) -> Option<&Tree> {
        self.dialogs.as_ref()?.tree()
    }

    /// Whether a shortcut recorder of the page is recording.
    #[must_use]
    pub fn recording(&self) -> bool {
        self.page()
            .is_some_and(|page| page.tree().nodes().any(|node| node.recording))
    }

    /// Whether a question, of the window or of its page, stands over the page.
    #[must_use]
    pub fn asks(&self) -> bool {
        super::pages::driver::active_sheet(self.question(), self.page()).is_some()
    }

    /// Identifies the active page notice to which an Undo hold event applies.
    #[must_use]
    pub fn page_toast_id(&self) -> Option<PageToastId> {
        self.page_toast.map(|toast| toast.id)
    }

    /// What a rebuilt window keeps: the section, the permissions page, the search and focus.
    #[must_use]
    pub fn carried(&self) -> CarriedState {
        CarriedState {
            section: self.shell.shown(),
            permissions: self.shell.permission_open(),
            search: self.search.clone(),
            focus: self.focus.clone(),
        }
    }

    /// Lists the permissions page or not, as the host reads the grant. The page on the screen
    /// stays listed after the grant arrives, until the reader leaves it: the host repeats its
    /// answer with each read.
    pub fn set_permission_listed(&mut self, listed: bool) {
        if listed || !self.open || !self.shell.permission_open() {
            self.shell.set_permission_listed(listed);
        }
    }
}

#[cfg(test)]
mod tests;
