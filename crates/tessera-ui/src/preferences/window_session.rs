// SPDX-License-Identifier: GPL-3.0-or-later
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use crate::extension::SectionContribution;
use crate::preferences::change_port::{ChangePort, Reply};
use tessera_i18n::Localizer;

use crate::preferences::edit::Edit as NodeEdit;
use crate::preferences::navigation::SectionId;
use crate::preferences::pages::dialogs::{DialogRequest, DialogResult};
use crate::preferences::pages::notices::state::{NoticesRequest, NoticesState};
use crate::preferences::{
    ChangeFailure, OpenWindows, PreferencesChange, PreferencesModel, WindowPicker,
};
use crate::toolkit::component::{Level, NodeKind, TextRef, Tree, TreeNode};
use crate::toolkit::id::NodeId;
use crate::toolkit::layout::WindowSpec;
use crate::{Opener, UnsupportedOpener};

/// How the window asks a question of its own: the request names it, the reply hears what the
/// reader answered, and the answer says whether the question opened.
pub type DialogOpener =
    Rc<dyn Fn(DialogRequest, Box<dyn Fn(Result<DialogResult, ChangeFailure>)>) -> bool>;

/// A section that refits itself when the window width changes.
type NarrowFitter = Rc<dyn Fn(bool)>;

/// The width of the window a library reported, and the parts that refit when the form that
/// width gives turns narrow or wide. The core derives the form ([`WindowSpec::is_compact`]); the
/// library only reports the width. The window context and the pane context share this one
/// mechanism.
#[derive(Clone)]
struct Narrowness {
    width: Rc<Cell<u32>>,
    fitters: Rc<RefCell<Vec<NarrowFitter>>>,
}

impl Default for Narrowness {
    /// No width yet: the stacked form is the starting point, since it needs the least room, so
    /// the window may shrink far enough for the sections to stack their columns. A wide window
    /// flips it back.
    fn default() -> Self {
        Self {
            width: Rc::new(Cell::new(0)),
            fitters: Rc::new(RefCell::new(Vec::new())),
        }
    }
}

impl Narrowness {
    fn narrow(&self) -> bool {
        WindowSpec::PREFERENCES.is_compact(self.width.get())
    }

    /// Records the width; every fitter is told once per change of the form, never on a repeat.
    fn set(&self, width: u32) {
        let before = self.narrow();
        self.width.set(width);
        let narrow = self.narrow();
        if before != narrow {
            let fitters: Vec<NarrowFitter> = self.fitters.borrow().clone();
            for fitter in fitters {
                fitter(narrow);
            }
        }
    }

    fn on_change(&self, fitter: impl Fn(bool) + 'static) {
        self.fitters.borrow_mut().push(Rc::new(fitter));
    }
}

/// How the window opens a section of its own.
type SectionOpener = Rc<dyn Fn(SectionId)>;

/// How the Rules page opens its editor for a new rule naming an application.
type RuleDrafter = Rc<dyn Fn(&str, Option<&str>)>;

/// What the window of any library reports through, with no widget factory and no widget type:
/// the catalog, the model it reads, the channel its edits go through, the notices the core
/// declares for the answers (the toast and the failure band with its retry) and the
/// duties the window installs once (open a section, ask a question, draft a rule).
///
/// A library realizes the tree the pages declare and sends what the reader did as neutral
/// events; it holds no state of its own here. The window sends every change through
/// [`WindowSession::emit`], shows [`toast`](Self::toast) and [`band`](Self::band) as nodes, and
/// hands the press of the band's button to [`WindowSession::on_notice_event`]; a window that
/// reads text instead of a node uses [`feedback_text`](Self::feedback_text) and
/// [`retry`](Self::retry).
#[derive(Clone)]
pub struct WindowSession {
    /// The catalog the window speaks now; every clone observes language changes.
    spoken: Rc<RefCell<Rc<Localizer>>>,
    pub snapshot_provider: Rc<dyn Fn() -> PreferencesModel>,
    /// Reads the open windows the rule editors offer, each time a picker opens.
    pub open_windows: Rc<dyn Fn() -> OpenWindows>,
    /// The pick by click of the rule editors; `None` when the session cannot pick.
    pub click_picker: Option<Rc<dyn WindowPicker>>,
    /// Opens the links and folders the pages offer; a context built without one fails every
    /// request as unsupported.
    pub opener: Rc<dyn Opener>,
    /// The pages of the contributed sections; they take precedence over the core pages.
    pub sections: Rc<[std::sync::Arc<dyn SectionContribution>]>,
    on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    notices: Rc<RefCell<NoticesState>>,
    notice_watchers: Rc<RefCell<Vec<NoticeWatcher>>>,
    permissions_opener: Rc<RefCell<Option<PermissionsOpener>>>,
    section_opener: Rc<RefCell<SectionOpener>>,
    rule_drafter: Rc<RefCell<RuleDrafter>>,
    /// Selects the Conflicts tab of the Shortcuts page.
    conflicts_shower: Rc<RefCell<ConflictsShower>>,
    dialog_opener: Rc<RefCell<DialogOpener>>,
    narrowness: Narrowness,
}

impl WindowSession {
    /// Records the width of the window in logical pixels; the core derives the form from it
    /// and tells the parts that refit when the form changes.
    pub fn set_window_width(&self, width: u32) {
        self.narrowness.set(width);
    }

    /// Whether the window is narrow: its width is at or under the compact width.
    pub fn is_window_narrow(&self) -> bool {
        self.narrowness.narrow()
    }

    /// Registers a part that refits itself when the window turns narrow or wide.
    pub fn on_window_narrow(&self, fitter: impl Fn(bool) + 'static) {
        self.narrowness.on_change(fitter);
    }
}

/// A session that answers at once, as the providers that do not run a window controller have
/// it: the answer is the one [`WindowSession::emit`] gives.
impl ChangePort for WindowSession {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        reply(self.emit(change));
    }
}

/// A part of the window that shows the notices, told after they changed.
type NoticeWatcher = Rc<dyn Fn()>;

/// How the window opens its permissions page.
type PermissionsOpener = Rc<dyn Fn()>;

/// How the window selects the Conflicts tab of the Shortcuts page.
type ConflictsShower = Rc<dyn Fn()>;

impl WindowSession {
    /// The context of a window whose edits go to `on_change`, that reads the model from
    /// `snapshot_provider` and whose answers `notices` keeps. Its section and rule handlers
    /// do nothing, and its dialog handler answers false, until each is installed.
    pub fn new(
        localizer: Rc<Localizer>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
        snapshot_provider: Rc<dyn Fn() -> PreferencesModel>,
        notices: NoticesState,
    ) -> Self {
        Self::sharing(
            localizer,
            on_change,
            snapshot_provider,
            Rc::new(RefCell::new(notices)),
        )
    }

    /// The context of [`new`](Self::new) over `notices` it shares: a rebuilt window keeps the
    /// notices (and the restart-pending state) of the one it replaces.
    pub fn sharing(
        localizer: Rc<Localizer>,
        on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
        snapshot_provider: Rc<dyn Fn() -> PreferencesModel>,
        notices: Rc<RefCell<NoticesState>>,
    ) -> Self {
        notices
            .borrow_mut()
            .follow_configuration(&snapshot_provider());
        Self {
            spoken: Rc::new(RefCell::new(localizer)),
            snapshot_provider,
            open_windows: Rc::new(|| OpenWindows::Unsupported),
            click_picker: None,
            opener: Rc::new(UnsupportedOpener),
            sections: Rc::new([]),
            on_change,
            notices,
            notice_watchers: Rc::new(RefCell::new(Vec::new())),
            permissions_opener: Rc::new(RefCell::new(None)),
            section_opener: Rc::new(RefCell::new(Rc::new(|_| {}))),
            rule_drafter: Rc::new(RefCell::new(Rc::new(|_, _| {}))),
            dialog_opener: Rc::new(RefCell::new(Rc::new(|_, _| false))),
            conflicts_shower: Rc::new(RefCell::new(Rc::new(|| {}))),
            narrowness: Narrowness::default(),
        }
    }

    /// Sets where the rule editors read the open windows from.
    pub fn with_open_windows(mut self, open_windows: Rc<dyn Fn() -> OpenWindows>) -> Self {
        self.open_windows = open_windows;

        self
    }

    /// Sets the pick by click the rule editors offer.
    pub fn with_click_picker(mut self, click_picker: Option<Rc<dyn WindowPicker>>) -> Self {
        self.click_picker = click_picker;

        self
    }

    /// Sets what opens the links and folders the pages offer.
    pub fn with_opener(mut self, opener: Rc<dyn Opener>) -> Self {
        self.opener = opener;

        self
    }

    /// Sets the contributions that open the pages of the contributed sections.
    pub fn with_sections(mut self, sections: Vec<std::sync::Arc<dyn SectionContribution>>) -> Self {
        self.sections = sections.into();

        self
    }

    /// The catalog the window speaks now. A window that never changed its language gets the
    /// `localizer` it was built with; every clone of the context sees the change of one.
    pub fn spoken(&self) -> Rc<Localizer> {
        Rc::clone(&self.spoken.borrow())
    }

    /// The window speaks `localizer` from now on, in every clone of this context: a language
    /// chosen under an open window. The parts redraw their texts; nothing is built again.
    pub fn set_localizer(&self, localizer: Rc<Localizer>) {
        *self.spoken.borrow_mut() = localizer;
    }

    /// The text of `id` in the catalog of the window.
    pub fn text(&self, id: &str) -> String {
        self.spoken().text(id)
    }

    /// The text of `id`, with its placeables filled from `args`.
    pub fn text_with(&self, id: &str, args: &tessera_i18n::FluentArgs<'_>) -> String {
        self.spoken().text_with(id, args)
    }

    /// Sends one change to the session and keeps what it came to in the notices: the saved
    /// notice, the refusal under the band, the write failure with its retry. Answers the
    /// session's own answer.
    pub fn emit(&self, change: PreferencesChange) -> Result<(), ChangeFailure> {
        let outcome = (self.on_change)(change.clone());
        let terms = (self.snapshot_provider)().general.terms;
        self.notices.borrow_mut().record(&change, &outcome, terms);
        self.notices_changed();

        outcome
    }

    /// The notices this session records into, shared with a
    /// [`WindowController`](super::window_controller::WindowController) over the same window.
    pub fn shared_notices(&self) -> Rc<RefCell<NoticesState>> {
        Rc::clone(&self.notices)
    }

    /// Floats `text` over the window as a notice of `level`.
    pub fn say(&self, level: Level, text: TextRef) {
        self.notices.borrow_mut().say(level, text);
        self.notices_changed();
    }

    /// Tells the reader `text` without drawing it: what an input of a page came to.
    pub fn announce(&self, text: TextRef) {
        self.notices.borrow_mut().announce(text);
        self.notices_changed();
    }

    /// The node that tells the reader what was announced or what a retry answered; `None`
    /// while nothing was.
    pub fn voice(&self) -> Option<TreeNode> {
        self.notices.borrow().voice()
    }

    /// The toast goes: the window calls it when the
    /// [`lifetime`](crate::preferences::pages::notices::lifetime) of the toast ends.
    pub fn expire_toast(&self) {
        self.notices.borrow_mut().expire();
        self.notices_changed();
    }

    /// The toast on the window; `None` when there is none.
    pub fn toast(&self) -> Option<TreeNode> {
        self.notices.borrow().toast()
    }

    /// The failure band of the page; `None` while it has no line.
    pub fn band(&self) -> Option<TreeNode> {
        self.notices.borrow().band()
    }

    /// `page` with the failure band under its description: the tree of the page shown
    /// ([`with_band`](crate::preferences::pages::notices::with_band)).
    pub fn with_band(&self, page: &Tree) -> Tree {
        crate::preferences::pages::notices::with_band(page, &self.notices.borrow())
    }

    /// The lines of the failure band as the reader reads them; empty while the band is out.
    pub fn feedback_lines(&self) -> Vec<String> {
        self.band().map_or_else(Vec::new, |band| {
            band.children
                .iter()
                .filter(|part| part.kind == NodeKind::Group)
                .flat_map(|text| &text.children)
                .filter(|line| line.kind == NodeKind::Note)
                .filter_map(|line| line.text.as_ref())
                .map(|text| text.resolve(&self.spoken()))
                .collect()
        })
    }

    /// [`feedback_lines`](Self::feedback_lines), one per line; empty while the band is out.
    pub fn feedback_text(&self) -> String {
        self.feedback_lines().join("\n")
    }

    /// The text of the band's button (retry, or open the permissions); `None` while the band
    /// is out.
    pub fn feedback_action_text(&self) -> Option<String> {
        let band = self.band()?;
        let button = band
            .children
            .iter()
            .find(|child| child.kind == NodeKind::Button)?;

        Some(button.text.as_ref()?.resolve(&self.spoken()))
    }

    /// What the reader hears after a retry, in the words of the catalog; `None` when the last
    /// change was not a retry.
    pub fn announcement(&self) -> Option<String> {
        self.notices
            .borrow()
            .announcement()
            .map(|text| text.resolve(&self.spoken()))
    }

    /// Registers a part of the window that shows the notices; it is told after every change of
    /// them, so it reads [`toast`](Self::toast), [`band`](Self::band) and
    /// [`announcement`](Self::announcement) again.
    pub fn on_notices(&self, watcher: impl Fn() + 'static) {
        self.notice_watchers.borrow_mut().push(Rc::new(watcher));
    }

    /// The input of the reader on a node of the notices: the press of the band's button sends
    /// the refused or unsaved change again, or opens the permissions page. Answers whether
    /// `node` belongs to the notices.
    pub fn on_notice_event(&self, node: &NodeId, input: NodeEdit) -> bool {
        // Outside the borrow: sending the change again records its answer in the notices.
        let request = self.notices.borrow_mut().on_event(node, input);
        match request {
            None => false,
            Some(NoticesRequest::Resend(change)) => {
                let _ = self.emit(change);
                true
            }
            Some(NoticesRequest::OpenPermissions) => {
                let open = self.permissions_opener.borrow().clone();
                if let Some(open) = open {
                    open();
                }
                true
            }
        }
    }

    /// Presses the band's button, as the reader does. Answers whether the band was there.
    pub fn retry(&self) -> bool {
        let button = self.band().and_then(|band| {
            band.children
                .iter()
                .find(|child| child.kind == NodeKind::Button)
                .map(|child| child.id.clone())
        });

        button.is_some_and(|id| self.on_notice_event(&id, NodeEdit::Press))
    }

    fn notices_changed(&self) {
        let watchers: Vec<NoticeWatcher> = self.notice_watchers.borrow().clone();
        for watcher in watchers {
            watcher();
        }
    }

    /// Asks the window to open `section`; nothing happens until the window installs how.
    pub fn open_section(&self, section: SectionId) {
        let opener = Rc::clone(&self.section_opener.borrow());
        opener(section);
    }

    /// Selects the Conflicts tab of the Shortcuts page; nothing happens until the window
    /// installs how.
    pub fn show_shortcut_conflicts(&self) {
        let shower = Rc::clone(&self.conflicts_shower.borrow());
        shower();
    }

    /// Opens the Rules page with its editor on a new rule naming `app` and, when given,
    /// matching the window `title`.
    pub fn draft_rule(&self, app: &str, title: Option<&str>) {
        self.open_section(SectionId::Rules);
        let drafter = Rc::clone(&self.rule_drafter.borrow());
        drafter(app, title);
    }

    /// Asks the window the question `request` names; `reply` hears what the reader answered.
    /// Answers whether the question opened: a window without one asks nothing.
    pub fn ask_dialog(
        &self,
        request: DialogRequest,
        reply: impl Fn(Result<DialogResult, ChangeFailure>) + 'static,
    ) -> bool {
        let opener = Rc::clone(&self.dialog_opener.borrow());
        opener(request, Box::new(reply))
    }

    /// Reads the pending layout suggestion the session holds into the band. A window calls this
    /// when it opens and each time it reads the session again; a repeat changes nothing.
    pub fn offer_layout_suggestion(&self) {
        let model = (self.snapshot_provider)();
        self.notices.borrow_mut().follow_configuration(&model);
        self.notices
            .borrow_mut()
            .offer_layout_suggestion(&model.layout_suggestions);
        self.notices_changed();
    }
}
