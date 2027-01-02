// SPDX-License-Identifier: GPL-3.0-or-later
//! The Qt preferences window as the core's [`WindowController`] runs it: the controller decides,
//! [`QtHost`] keeps what the window shows, and this file carries each command out with Qt
//! (the announcements QML listens to, the timers, the clipboard, the session's answers).
//!
//! The window holds no section, search, toast, question or timer state of its own: what the
//! reader does arrives as a [`WindowInput`] through [`QtApp::post`], and what follows comes
//! back as [`WindowCommand`]s.

use std::cell::{Cell, Ref, RefCell};
use std::collections::VecDeque;
use std::rc::{Rc, Weak};
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::integration::{Confirmed, INTEGRATION_POLL_INTERVAL, IntegrationJob};
use tessera_ui::preferences::AboutState;
use tessera_ui::preferences::Segment;
use tessera_ui::preferences::change_port::{ChangePort, Reply};
use tessera_ui::preferences::navigation::{NavigationSearch, build_search_index};
use tessera_ui::preferences::pages::about::Action as AboutAction;
use tessera_ui::preferences::pages::driver::Follow;
use tessera_ui::preferences::pages::driver::PageRenderer;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::shell::{SearchStatus, nav_item_id, search_status};
use tessera_ui::preferences::sections::{page_description_id, section_header_title};
use tessera_ui::preferences::window_controller::PageToastId;
use tessera_ui::preferences::window_controller::{
    FolderChoice, FolderChoiceId, PageOpener, WindowCommand, WindowController, WindowHost,
    WindowInput,
};
use tessera_ui::preferences::{PreferencesChange, PreferencesModel, SessionTerms};
use tessera_ui::toolkit::component::Tree;
use tessera_ui::toolkit::component::{Level, NodeKind, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::realize::Placement;
use tessera_ui::toolkit::realize::{RealizeError, Realizer};
use tessera_ui::{ChangeFailure, OpenRequest, OpenTarget, Opener, SectionId};

use crate::peers::factory::{QtFactory, content, window};
use crate::platform::bridge::{self, Announcement};
use crate::preferences::QtHost;
use crate::preferences::shell::{self, Hit};
use crate::preferences::window::Services;
use crate::profile::QtProfile;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::page_set::PageSet;

mod driver;
mod notices;

/// Calls the callback once, after the duration, on the window's thread.
pub type After = Rc<dyn Fn(Duration, Box<dyn FnOnce()>)>;

/// Puts the text on the clipboard and tells whether the window still owns it afterwards.
pub type CopyText = Rc<dyn Fn(&str, Box<dyn FnOnce(bool)>)>;

/// What the window needs from the platform and the application, injected so a test runs the
/// window without a Qt event loop.
#[derive(Clone)]
pub struct Platform {
    /// Calls the callback once, after the duration, on the window's thread.
    pub after: After,
    /// Puts the text on the clipboard; answers whether the window still owns it after the
    /// compositor had its round trip.
    pub copy: CopyText,
    /// Opens the links of the pages.
    pub opener: Rc<dyn Opener>,
}

impl Platform {
    /// The Qt event loop and clipboard, with `opener` for the links.
    #[must_use]
    pub fn qt(opener: Rc<dyn Opener>) -> Self {
        Self {
            after: Rc::new(crate::platform::shim::once),
            copy: Rc::new(|text, kept| {
                crate::platform::shim::clipboard_set(text);
                crate::platform::shim::once(
                    tessera_ui::application::CLIPBOARD_SETTLE,
                    Box::new(move || kept(crate::platform::shim::clipboard_owned())),
                );
            }),
            opener,
        }
    }
}

/// The session's line to the window: a session in the same thread answers at once
/// ([`ChangePort`]).
struct SessionPort(Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>);

impl ChangePort for SessionPort {
    fn submit(&self, change: PreferencesChange, reply: Reply) {
        reply(self.0(change));
    }
}

/// The renderer of the pages: [`Realizer`] in containers, over the Qt factory whose peers QML
/// draws from.
pub struct QtRenderer {
    realizer: Realizer<QtFactory>,
    /// Counts what can change a peer, or the values it is drawn with.
    changes: u64,
    drawn: DrawnValues,
    localizer: Rc<Localizer>,
}

impl QtRenderer {
    #[must_use]
    pub fn new(factory: QtFactory, drawn: DrawnValues, localizer: Rc<Localizer>) -> Self {
        Self {
            realizer: Realizer::new(factory),
            changes: 0,
            drawn,
            localizer,
        }
    }

    /// The peers the page has now.
    #[must_use]
    pub fn factory(&self) -> &QtFactory {
        self.realizer.factory()
    }

    /// The drawn values the next render draws with.
    #[must_use]
    pub fn drawn(&self) -> DrawnValues {
        self.drawn
    }

    /// The next render draws with `drawn`.
    pub fn set_drawn(&mut self, drawn: DrawnValues) {
        self.changes += 1;
        self.drawn = drawn;
    }

    /// The window speaks `localizer` from the next render on.
    pub fn set_localizer(&mut self, localizer: Rc<Localizer>) {
        self.changes += 1;
        self.localizer = localizer;
    }

    /// Drops the peers: the next render makes them again (a closed sheet keeps no draft).
    pub fn reset(&mut self) {
        self.changes += 1;
        self.realizer = Realizer::new(QtFactory::new(Rc::new(|_| {})));
    }
}

impl PageRenderer for QtRenderer {
    fn render(&mut self, tree: &Tree) -> Result<(), RealizeError> {
        self.changes += 1;
        self.realizer
            .realize(tree, &self.drawn, &self.localizer, Placement::Containers)
    }

    fn refresh(&mut self, node: &NodeId) {
        self.changes += 1;
        self.realizer.refresh(node);
    }
}

/// What the page said and where the focus went after the last input, as the controller
/// commanded it; `seq` counts the inputs that said or moved something.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub seq: u32,
    pub text: String,
    pub focus: String,
}

/// Everything a panel reads to draw the page. Two equal ones give the panel the same page.
#[derive(Debug, PartialEq)]
pub struct PageRead {
    /// The page with the notices and the foot it has now.
    pub tree: Tree,
    pub heard: Heard,
    question: Option<Tree>,
    /// The state of the peers and of the published pictures, of the page and of the question.
    peers: [(u64, u64); 2],
}

impl PageRead {
    /// Takes note of the pictures that writing this page out has published.
    pub fn published(&mut self, app: &QtApp) {
        self.peers = app.peers();
    }
}

/// One failure band of the window.
#[derive(Clone, Debug, Default)]
pub struct Band {
    /// The lines of the band, one per line.
    pub text: String,
    /// Node id, text, heading, command style and weight, in reading order.
    pub lines: Vec<(String, String, bool, bool, u16)>,
    pub before_description: bool,
    pub buttons: Vec<BandButton>,
    pub symbol_art: Option<crate::symbols::SymbolArt>,
}

/// A button of a failure band.
#[derive(Clone, Debug)]
pub struct BandButton {
    pub node: NodeId,
    pub prominent: bool,
    pub label: String,
    pub enabled: bool,
}

/// The notices of the window as the failure bands show them.
#[derive(Clone, Debug, Default)]
pub struct Feedback {
    /// The failure bands, in page order.
    pub bands: Vec<Band>,
    /// Whether a look was saved under this window, so it applies from the next start.
    pub restart_pending: bool,
}

/// The window of the process: the controller, what it shows and how Qt carries it out.
pub struct QtApp {
    controller: RefCell<WindowController>,
    notices: Rc<RefCell<NoticesState>>,
    host: RefCell<QtHost>,
    renderer: RefCell<QtRenderer>,
    /// The peers of the sheet the page holds (the rule editor).
    dialog: RefCell<QtRenderer>,
    /// The peers of the open question.
    question: RefCell<QtRenderer>,
    snapshot: Rc<dyn Fn() -> PreferencesModel>,
    /// The integration change that runs on a worker thread, if any.
    job: RefCell<Option<IntegrationJob>>,
    /// Which tick of the follow loop is the live one; a new page or window ends the old loop.
    follow: Cell<u64>,
    queue: RefCell<VecDeque<WindowInput>>,
    heard: RefCell<Heard>,
    busy: Cell<bool>,
    port: Rc<dyn ChangePort>,
    platform: Platform,
    localizer: RefCell<Rc<Localizer>>,
    me: Weak<Self>,
}

/// What a [`QtApp`] is made of.
pub struct AppParts {
    /// The notices the session records into, shared with the controller.
    pub notices: Rc<RefCell<NoticesState>>,
    pub terms: SessionTerms,
    pub localizer: Rc<Localizer>,
    pub drawn: DrawnValues,
    /// The session's change channel.
    pub on_change: Rc<dyn Fn(PreferencesChange) -> Result<(), ChangeFailure>>,
    /// The session's model as it is now.
    pub snapshot: Rc<dyn Fn() -> PreferencesModel>,
    pub pages: Option<Box<dyn PageOpener>>,
    pub platform: Platform,
}

impl QtApp {
    #[must_use]
    pub fn new(parts: AppParts) -> Rc<Self> {
        let AppParts {
            notices,
            terms,
            localizer,
            drawn,
            on_change,
            snapshot,
            pages,
            platform,
        } = parts;
        Rc::new_cyclic(|me: &Weak<Self>| {
            let inbox = {
                let me = me.clone();
                Rc::new(move |input| {
                    if let Some(app) = me.upgrade() {
                        app.post(input);
                    }
                })
            };
            let mut controller =
                WindowController::sharing(Rc::clone(&notices), terms, Rc::clone(&localizer))
                    .with_inbox(inbox);
            if let Some(pages) = pages {
                controller = controller.with_pages(pages);
            }
            let native = {
                let me = me.clone();
                Box::new(move |command: WindowCommand| {
                    if let Some(app) = me.upgrade() {
                        app.native(command);
                    }
                })
            };
            Self {
                controller: RefCell::new(controller),
                notices,
                host: RefCell::new(QtHost::new(native)),
                renderer: RefCell::new(QtRenderer::new(
                    QtFactory::new(Rc::new(|_| {})),
                    drawn,
                    Rc::clone(&localizer),
                )),
                dialog: RefCell::new(QtRenderer::new(
                    QtFactory::new(Rc::new(|_| {})),
                    drawn,
                    Rc::clone(&localizer),
                )),
                question: RefCell::new(QtRenderer::new(
                    QtFactory::new(Rc::new(|_| {})),
                    drawn,
                    Rc::clone(&localizer),
                )),
                snapshot,
                job: RefCell::default(),
                follow: Cell::new(0),
                queue: RefCell::default(),
                heard: RefCell::default(),
                busy: Cell::new(false),
                port: Rc::new(SessionPort(on_change)),
                platform,
                localizer: RefCell::new(localizer),
                me: me.clone(),
            }
        })
    }

    /// The core's [`PageSet`] over a session that shares the notices of the window, and that
    /// session: the pages of the window, and the same pages for a reader that has no window.
    #[must_use]
    pub fn page_set(
        services: &Services,
        localizer: &Rc<Localizer>,
    ) -> (WindowSession, PageSet<QtProfile>) {
        let session = WindowSession::sharing(
            Rc::clone(localizer),
            Rc::clone(&services.on_change),
            Rc::clone(&services.snapshot),
            Rc::clone(&services.notices),
        )
        .with_open_windows(Rc::clone(&services.open_windows))
        .with_click_picker(services.click_picker.clone())
        .with_opener(Rc::clone(&services.opener))
        .with_sections(services.sections.clone());
        let pages = PageSet::<QtProfile>::new(session.clone(), window(), content());
        (session, pages)
    }

    /// The window of the process over `services`, speaking `localizer`: its pages are the
    /// core's [`PageSet`] over a session that shares the notices of the window.
    #[must_use]
    pub fn for_services(services: &Services, localizer: &Rc<Localizer>) -> Rc<Self> {
        let (_, pages) = Self::page_set(services, localizer);
        Self::new(AppParts {
            notices: Rc::clone(&services.notices),
            terms: (services.snapshot)().general.terms,
            localizer: Rc::clone(localizer),
            drawn: services.drawn,
            on_change: Rc::clone(&services.on_change),
            snapshot: Rc::clone(&services.snapshot),
            pages: Some(Box::new(pages)),
            platform: Platform::qt(Rc::clone(&services.opener)),
        })
    }

    /// The controller: what the window shows is read from it.
    pub fn controller(&self) -> Ref<'_, WindowController> {
        self.controller.borrow()
    }

    /// What the window shows now, as the host mirrors it.
    pub fn host(&self) -> Ref<'_, QtHost> {
        self.host.borrow()
    }

    /// The peers of the page shown.
    pub fn factory(&self) -> QtFactory {
        self.renderer.borrow().factory().clone()
    }

    /// The peers of the sheet the page holds.
    pub fn dialog_factory(&self) -> QtFactory {
        self.dialog.borrow().factory().clone()
    }

    /// Whether this window is the one of the session whose notices are `notices`.
    pub fn serves(&self, notices: &Rc<RefCell<NoticesState>>) -> bool {
        Rc::ptr_eq(&self.notices, notices)
    }

    /// The drawn values the pages are realized with.
    pub fn set_drawn(&self, drawn: DrawnValues) {
        self.renderer.borrow_mut().set_drawn(drawn);
        self.dialog.borrow_mut().set_drawn(drawn);
        self.question.borrow_mut().set_drawn(drawn);
    }

    /// The drawn values the pages are realized with now.
    pub fn drawn(&self) -> DrawnValues {
        self.renderer.borrow().drawn()
    }

    /// The session's model as it is now.
    pub fn model(&self) -> PreferencesModel {
        (self.snapshot)()
    }

    /// The sections the sidebar lists now, in navigation order.
    pub fn sections(&self) -> Vec<SectionId> {
        shell::sections(&self.model())
    }

    /// The controls whose label or synonyms match `query`, best first.
    pub fn search(&self, query: &str) -> Vec<Hit> {
        shell::search(&self.model(), &self.localizer.borrow(), query)
    }

    /// What the core says of the answers to `query`; `None` while it is blank.
    pub fn search_status(&self, query: &NavigationSearch) -> Option<SearchStatus> {
        let words = self.localizer();
        let index = build_search_index(&words).offered(&self.model());
        search_status(query, &index, &words)
    }

    /// Whether a question stands over the page.
    pub fn asks(&self) -> bool {
        self.controller.borrow().asks()
    }

    /// The language the window speaks.
    pub fn localizer(&self) -> Rc<Localizer> {
        Rc::clone(&self.localizer.borrow())
    }

    /// The state of the peers and of the published pictures, of the page and of the question.
    fn peers(&self) -> [(u64, u64); 2] {
        [&self.renderer, &self.question].map(|renderer| {
            let renderer = renderer.borrow();
            let pictures = renderer.factory().picture_scope.borrow().revision();
            (renderer.changes, pictures)
        })
    }

    /// What a panel would read now; `None` without a page.
    pub fn page_read(&self) -> Option<PageRead> {
        let controller = self.controller.borrow();
        Some(PageRead {
            tree: controller.finished_page()?,
            heard: self.heard(),
            question: controller.question().cloned(),
            peers: self.peers(),
        })
    }

    /// What the page said and where the focus went after the last input.
    pub fn heard(&self) -> Heard {
        self.heard.borrow().clone()
    }

    /// Whether an integration change runs.
    pub fn integration_busy(&self) -> bool {
        self.job.borrow().is_some()
    }

    /// What the last integration change said, and whether it failed.
    pub fn integration_result(&self) -> Option<(String, bool)> {
        use tessera_ui::toolkit::component::{Level, NodeState};
        let controller = self.controller();
        let tree = controller.page()?.tree();
        let node = tree.get(&tessera_ui::preferences::pages::integration::result_id(
            &tree.root().id,
        ))?;
        let text = match &node.state {
            NodeState::Text(value) => value.clone(),
            _ => node.text.as_ref()?.resolve(&self.localizer()),
        };
        Some((text, node.level == Level::Failure))
    }
}
