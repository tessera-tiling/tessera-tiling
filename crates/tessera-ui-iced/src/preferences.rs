// SPDX-License-Identifier: GPL-3.0-or-later
//! The preferences window of the iced provider: `tessera-ui` declares the pages (a
//! [`PreferencesPage`](tessera_ui::preferences::pages::driver::PreferencesPage) per section) and the [`WindowSession`] keeps the notices; this host
//! realizes the page tree into the mirror at the frames `layout::solve` gives, hands the
//! painter the items, and sends what the reader did back to the page.
//! Page requests the core gives no route for are listed in the change plan (About
//! install/remove, the add-to-cycle and cheat-sheet requests that a page keeps to itself).

#![cfg_attr(not(windows), allow(dead_code))]

use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::rc::Rc;

use tessera_ui::preferences::AboutState;
use tessera_ui::preferences::WindowSession;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{SectionId, search_node};
use tessera_ui::preferences::pages::about::Action as AboutAction;
use tessera_ui::preferences::pages::driver::{PageDriver, active_sheet};
use tessera_ui::preferences::pages::nav;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{
    WindowCommand, WindowController, WindowHost, WindowInput,
};
use tessera_ui::toolkit::component::{Level, NodeKind, TextRef, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Size, Viewport, WindowSpec, direction_of};
use tessera_ui::{Confirmed, IntegrationJob, PreferencesChange};
use tessera_ui_tables::iced::IcedTable;

use crate::dialogs;
use crate::factory::IcedFactory;
use crate::mirror::MirrorStore;
use crate::surface_draw::{self, Item, Widget};
use crate::view;
use crate::window_state::WindowState;

mod measure;
mod search;
mod sheet;
mod shell;
mod welcome;
#[cfg(test)]
pub(crate) use measure::measure;
pub(crate) use measure::{measure_with_design, on_one_line, one_line, shaped, shaped_in};

/// The node the preferences pane carries.
pub(crate) fn window_id() -> NodeId {
    NodeId::root(tessera_ui::toolkit::id::Surface::Preferences)
}

/// The window node of the shell, the parent of [`content_id`]: a page that names its own window
/// reaches the content column from it.
fn shell_window_id() -> NodeId {
    window_id().child("window")
}

/// The content column of the shell: the page hangs here and the notices sit on it.
pub(crate) fn content_id() -> NodeId {
    shell_window_id().child("content")
}

/// Hangs `page` as the only child of the node `content` names; `false` when there is none.
fn graft(node: &mut TreeNode, content: &NodeId, page: &TreeNode) -> bool {
    if node.id == *content {
        node.children = vec![page.clone()];
        return true;
    }
    node.children
        .iter_mut()
        .any(|child| graft(child, content, page))
}

/// What the host hands the daemon after each change: the items of the window.
pub(crate) type Paint = Box<dyn Fn(Vec<Item>, (u32, u32), bool)>;

/// What the provider supplies beyond drawing: the clipboard, the application actions and the
/// window of the dialog.
pub(crate) struct Services {
    pub(crate) focus: Box<dyn Fn(NodeId)>,
    pub(crate) copy: Box<dyn Fn(String)>,
    pub(crate) run: Box<dyn Fn(&str)>,
    /// Paints (or, with `None`, closes) the dialog window, in the given theme.
    pub(crate) paint_dialog: Rc<dyn Fn(Option<dialogs::Painted>, bool)>,
    /// Runs the callback after the duration, so timers don't end in the host while it is borrowed.
    pub(crate) after: Box<dyn Fn(std::time::Duration, After)>,
    /// Starts a turn of the loop, in which the host answers what waits in its inbox.
    pub(crate) wake: Rc<dyn Fn()>,
}

/// What `Services::after` runs when the duration elapses.
pub(crate) type After = Box<dyn FnOnce()>;

/// What the controller, the session's hooks and the pages' callbacks hand the host; answered
/// once the call that caused them returns, so no callback re-enters the host while it is
/// borrowed.
type Inbox = Rc<RefCell<VecDeque<WindowInput>>>;

pub(crate) struct Host {
    welcome: welcome::Welcome,
    session: WindowSession,
    controller: WindowController,
    state: WindowState,
    driver: PageDriver<IcedFactory>,
    store: MirrorStore,
    toast: Option<TreeNode>,
    drawn: DrawnValues,
    /// The size of Preferences; the first window keeps its own.
    size: (u32, u32),
    dark: Rc<Cell<bool>>,
    paint: Paint,
    close: Box<dyn Fn()>,
    services: Services,
    sheet_store: MirrorStore,
    sheet: tessera_ui::toolkit::realize::Realizer<IcedFactory>,
    sheet_shown: bool,
    dialog_width: Option<u32>,
    inbox: Inbox,
    /// Puts an input in the inbox from a callback that runs outside the host.
    post: Rc<dyn Fn(WindowInput)>,
    job: Option<IntegrationJob>,
    /// A timer runs for the next look at the running integration change.
    looking: Rc<Cell<bool>>,
}

impl Host {
    pub(crate) fn new(
        session: WindowSession,
        drawn: DrawnValues,
        paint: Paint,
        close: Box<dyn Fn()>,
        services: Services,
    ) -> Self {
        let store = MirrorStore::new();
        let spec = WindowSpec::PREFERENCES;
        let dark = Rc::new(Cell::new(false));
        let inbox = Inbox::default();
        let post: Rc<dyn Fn(WindowInput)> = {
            let inbox = Rc::clone(&inbox);
            let wake = Rc::clone(&services.wake);
            Rc::new(move |input| {
                inbox.borrow_mut().push_back(input);
                wake();
            })
        };
        let pages = PageSet::<crate::profile::IcedProfile>::new(
            session.clone(),
            shell_window_id(),
            content_id(),
        );
        let controller = WindowController::sharing(
            session.shared_notices(),
            (session.snapshot_provider)().general.terms,
            session.spoken(),
        )
        .with_pages(Box::new(pages))
        .with_inbox(Rc::clone(&post));
        let sheet_store = MirrorStore::new();
        Self {
            welcome: Default::default(),
            driver: PageDriver::new(IcedFactory::new(store.clone()), drawn, session.spoken()),
            store,
            controller,
            state: WindowState::default(),
            toast: None,
            drawn,
            size: (spec.width(), spec.height()),
            dark,
            paint,
            close,
            services,
            sheet: tessera_ui::toolkit::realize::Realizer::new(IcedFactory::new(
                sheet_store.clone(),
            )),
            sheet_store,
            sheet_shown: false,
            dialog_width: None,
            inbox,
            post,
            job: None,
            looking: Rc::default(),
            session,
        }
    }

    pub(crate) fn set_design(&self, design: tessera_ui::Design) {
        self.store.set_design(design);
        self.sheet_store.set_design(design);
    }

    /// Opens the window on `section`, or shows that page in the open window: the controller builds
    /// the page and the window draws it.
    pub(crate) fn open(&mut self, section: SectionId) {
        // An open window keeps its size, so Preferences opens one of its own.
        if self.welcome.active {
            (self.close)();
        }
        self.welcome = Default::default();
        self.handle_input(WindowInput::Open {
            page: Some(section.id().to_owned()),
        });
    }

    /// Whether the core put the window in its narrow form: the section list folds into a
    /// pick list above the page.
    const fn compact(&self) -> bool {
        self.state.narrow()
    }

    /// The window on screen changed size: its page is solved again for the new room.
    pub(crate) fn resized(&mut self, width: u32, height: u32) {
        let first = self.welcome.active;
        let size = if first {
            &mut self.welcome.size
        } else {
            &mut self.size
        };
        if std::mem::replace(size, (width, height)) != (width, height) {
            if !first {
                self.handle_input(WindowInput::Width(width));
            }
            self.redraw();
        }
    }

    /// Realizes the page at the frames the solver gives and paints the window.
    pub(crate) fn redraw(&mut self) {
        if self.welcome.active {
            return self.draw_welcome();
        }
        let Some(page) = self.controller.finished_page() else {
            return;
        };
        let localizer = self.session.spoken();
        let mut root = self.shell_tree().root().clone();
        let grafted = graft(&mut root, &content_id(), page.root());
        debug_assert!(grafted, "the shell has a content column");
        let Ok(tree) = Tree::new(root) else {
            return;
        };
        let compact = self.compact();
        let size = Size {
            width: self.size.0,
            height: self.size.1,
        };
        let drawn = self.drawn;
        let design = self.store.context().0;
        let direction = direction_of(&localizer);
        let realized = view::draw(
            self.driver.realizer_mut(),
            &tree,
            &IcedTable,
            Viewport { size, compact },
            direction,
            &drawn,
            &localizer,
            |node, width| {
                measure_with_design(node, width, &localizer, design, direction == Direction::Rtl)
            },
        );
        debug_assert!(realized.is_ok(), "the window realizes: {realized:?}");
        self.store.set_direction(direction == Direction::Rtl);
        let mut items = surface_draw::plan(&self.store, Surface::Preferences);
        surface_draw::set_order(&mut items, &tree);
        if let Some(toast) = self.toast.clone().or_else(|| self.session.toast())
            && let Some(text) = toast.text.as_ref()
        {
            let first_action = toast.children.first();
            let (body_frame, action_frame) =
                tessera_ui::toolkit::peers::iced_toast_frames(self.size, first_action.is_some());
            items.push(Item {
                id: toast.id.clone(),
                frame: body_frame,
                semantics: surface_draw::Semantics {
                    order: None,
                    expanded: None,
                    selected: None,
                    role: Some(toast.role),
                    name: toast
                        .accessible_name
                        .as_ref()
                        .unwrap_or(text)
                        .resolve(&localizer),
                    value: None,
                    description: None,
                    live: toast.live,
                },
                widget: Widget::Label(text.resolve(&localizer)),
                enabled: true,
                style: surface_draw::Style::default(),
            });
            if let Some(action) = first_action
                && let Some(label) = action.text.as_ref()
                && let Some(frame) = action_frame
            {
                let label = label.resolve(&localizer);
                items.push(Item {
                    id: action.id.clone(),
                    frame,
                    semantics: surface_draw::Semantics {
                        order: None,
                        expanded: None,
                        selected: None,
                        role: Some(action.role),
                        name: label.clone(),
                        value: None,
                        description: None,
                        live: action.live,
                    },
                    widget: Widget::Button(label),
                    enabled: true,
                    style: surface_draw::Style::default(),
                });
            }
        }

        if let Some(voice) = self.session.voice()
            && let Some(words) = voice.accessible_name
        {
            items.push(Item {
                id: voice.id,
                frame: (0, 0, 0, 0),
                semantics: surface_draw::Semantics {
                    role: Some(voice.role),
                    name: words.resolve(&localizer),
                    live: voice.live,
                    ..Default::default()
                },
                widget: Widget::Label(String::new()),
                enabled: true,
                style: surface_draw::Style::default(),
            });
        }
        (self.paint)(items, self.size, self.dark.get());
    }

    /// What the reader did: a section or a search, else the controller routes it.
    pub(crate) fn event(&mut self, event: UiEvent) {
        let (node, input) = match event {
            UiEvent::Control { node, input } => (node, input),
            UiEvent::Drop { node, onto } => {
                return self.handle_input(WindowInput::Drop { node, onto });
            }
            _ => return,
        };
        if self.welcome.active {
            return self.welcome_event(&node, input);
        }
        let picked = match &input {
            // Return in the search field.
            Edit::Press if node == search_node() => return self.open_result(),
            Edit::Press => nav::section_of(&node),
            Edit::Choice(at) if node == nav::selector_id() => self.sections().get(*at).copied(),
            Edit::Text(text) if node == search_node() => {
                return self.handle_input(WindowInput::Search(text.clone()));
            }
            _ => None,
        };
        if let Some(section) = picked {
            self.open(section);
            return;
        }
        self.handle_input(WindowInput::Edit(node, input));
    }

    pub(crate) fn undo(&mut self, focus: Option<NodeId>) {
        if tessera_ui::toolkit::event::routing::routes_undo(
            true,
            false,
            self.controller.recording(),
            false,
        ) {
            if let Some(node) = focus {
                self.handle_input(WindowInput::Focused(node));
            }
            self.handle_input(WindowInput::Undo);
        }
    }

    pub(crate) fn hover(&mut self, node: &tessera_ui::toolkit::id::NodeId, held: bool) {
        if let Some(input) = self.controller.hold_action(node, held) {
            self.handle_input(input);
        }
    }

    /// Hands `input` to the controller and carries out what it answers.
    pub(crate) fn handle_input(&mut self, input: WindowInput) {
        self.inbox.borrow_mut().push_back(input);
        self.settle();
    }

    /// Answers what the call that just ended asked, and shows the rule editor's sheet.
    fn settle(&mut self) {
        let returning = self.sheet_shown;
        let mut target = None;
        loop {
            let Some(input) = self.inbox.borrow_mut().pop_front() else {
                break;
            };
            let mut commands: Vec<WindowCommand> = Vec::new();
            self.controller.handle(input, &mut commands);
            for command in commands {
                if returning && let WindowCommand::Focus(id) = &command {
                    target = Some(id.clone());
                }
                self.apply(command);
            }
        }
        self.sync_sheet();
        // The refreshed page must be painted and the modal pane closed first.
        if !self.sheet_shown
            && let Some(id) = target
        {
            (self.services.focus)(id);
        }
    }

    /// The confirmed integration change runs on a worker thread; `tick` reads it.
    fn start_integration(&mut self, confirmed: Confirmed) {
        let Some(handle) = (self.session.snapshot_provider)().debug.integration else {
            return;
        };
        self.job = Some(handle.spawn(confirmed));
        self.inbox
            .borrow_mut()
            .push_back(WindowInput::IntegrationStarted);
        self.redraw();
    }

    /// A turn of the loop: a running integration change, and anything a callback asked since.
    pub(crate) fn tick(&mut self) {
        if self.welcome.active && self.welcome.install.poll() {
            self.redraw();
        }
        if let Some(result) = self.job.as_ref().and_then(IntegrationJob::poll) {
            self.job = None;
            self.inbox
                .borrow_mut()
                .push_back(WindowInput::IntegrationEnded(result));
        }
        // Settling paints an open sheet again, and each paint asks for a turn.
        if !self.inbox.borrow().is_empty() {
            self.settle();
        }
        self.look_again();
    }

    /// Has the loop come back while an integration change runs: its worker reports to nobody.
    fn look_again(&self) {
        let installs = self.welcome.active && self.welcome.install.is_running();
        if (installs || self.job.is_some()) && !self.looking.replace(true) {
            let looking = Rc::clone(&self.looking);
            (self.services.after)(
                tessera_ui::integration::INTEGRATION_POLL_INTERVAL,
                Box::new(move || looking.set(false)),
            );
        }
    }

    /// The reader closed the window: the page goes, the next open builds a fresh one.
    pub(crate) fn closed(&mut self) {
        if self.welcome.active {
            return self.dismiss_welcome();
        }
        self.handle_input(WindowInput::Closed);
    }

    /// The system theme turned dark or light.
    pub(crate) fn set_dark(&mut self, dark: bool) {
        if self.dark.replace(dark) != dark {
            self.redraw();
            self.sheet_shown = false;
            self.sync_sheet();
        }
    }

    /// Escape on the page; a page with nothing to drop closes the window.
    pub(crate) fn escape(&mut self) {
        if self.welcome.active {
            return self.dismiss_welcome();
        }
        self.handle_input(WindowInput::Escape);
    }

    /// The session changed outside the window: the controller has the page read it again.
    pub(crate) fn session_changed(&mut self) {
        if self.welcome.active {
            self.redraw();
            return self.sync_sheet();
        }
        self.handle_input(WindowInput::ModelChanged);
    }

    fn refresh(&mut self, id: &NodeId) {
        self.driver.realizer_mut().refresh(id);
    }
}

/// Carries out what the controller commands with the platform services.
impl WindowHost for Host {
    fn apply(&mut self, command: WindowCommand) {
        self.state.record(&command);
        match command {
            WindowCommand::RunIntegration(confirmed) => self.start_integration(confirmed),
            WindowCommand::Present
            | WindowCommand::Show(_)
            | WindowCommand::ShowPermissions
            | WindowCommand::Render
            | WindowCommand::Retext
            | WindowCommand::SetScheme => self.redraw(),
            WindowCommand::ShowToast(toast) => {
                self.toast = Some(*toast);
                self.redraw();
            }
            WindowCommand::HideToast => {
                self.toast = None;
                self.redraw();
            }
            WindowCommand::ArmTimer(id, after) => {
                let inbox = Rc::clone(&self.inbox);
                (self.services.after)(
                    after,
                    Box::new(move || {
                        inbox.borrow_mut().push_back(WindowInput::Timer(id));
                    }),
                );
            }
            WindowCommand::OpenQuestion(_) | WindowCommand::CloseQuestion => self.sync_sheet(),
            WindowCommand::Close => (self.close)(),
            WindowCommand::Refresh(node) => self.refresh(&node),
            WindowCommand::Submit(change) => {
                let outcome = (self.session.on_change)(change.clone());
                self.inbox
                    .borrow_mut()
                    .push_back(WindowInput::ChangeAnswered(change, outcome));
            }
            WindowCommand::Copy(text) => {
                (self.services.copy)(text);
                self.inbox
                    .borrow_mut()
                    .push_back(WindowInput::Copied(Ok(())));
            }
            // The diagnostic report is the one About action needing a platform service beyond
            // the session's own flows.
            WindowCommand::About(AboutAction::CopyReport) => {
                let report =
                    AboutState::new((self.session.snapshot_provider)(), self.session.spoken())
                        .report();
                (self.services.copy)(report);
                self.inbox
                    .borrow_mut()
                    .push_back(WindowInput::Copied(Ok(())));
            }
            WindowCommand::About(AboutAction::Relaunch) => {
                (self.services.run)(tessera_core::actions::ids::RELAUNCH_CONTROLLER);
            }
            WindowCommand::About(AboutAction::Quit) => {
                self.inbox
                    .borrow_mut()
                    .push_back(WindowInput::Submit(PreferencesChange::Quit));
            }
            WindowCommand::About(AboutAction::ViewLicense) => {
                if let Err(error) = self.session.opener.open(tessera_ui::OpenRequest {
                    target: tessera_ui::OpenTarget::Url(
                        tessera_ui::preferences::LICENSE_URL.to_owned(),
                    ),
                }) {
                    self.session
                        .say(Level::Failure, TextRef::verbatim(error.to_string()));
                }
            }
            WindowCommand::OpenUrl(url) => {
                let _ = self.session.opener.open(tessera_ui::OpenRequest {
                    target: tessera_ui::OpenTarget::Url(url),
                });
            }
            WindowCommand::OpenPageTarget(id, target) => {
                let result = self.session.opener.open(tessera_ui::OpenRequest { target });
                self.inbox
                    .borrow_mut()
                    .push_back(WindowInput::PageTargetOpened(id, result));
            }
            WindowCommand::ChooseFolder(id, initial) => {
                crate::folder::choose(id, initial, &self.post);
            }
            WindowCommand::Focus(node) => (self.services.focus)(node),
            WindowCommand::Announce(_)
            | WindowCommand::AskPermission
            | WindowCommand::ClearSearch
            | WindowCommand::About(_)
            | WindowCommand::Form { .. } => {}
        }
    }
}

/// The host as the runtime shares it between the action, the timer and the section opener.
/// Listens for accent changes so a change repaints the open page instead of leaving it painted
/// in the accent of its last redraw: the announcement is a repaint, not a new value in a model.
pub(crate) fn listen_for_accent_changes(host: &Shared) {
    let weak = Rc::downgrade(host);
    tessera_ui::plugin::connect_accent_changed(move |_| {
        if let Some(host) = weak.upgrade() {
            let mut host = host.borrow_mut();
            host.redraw();
            host.sync_sheet();
        }
    });
}

pub(crate) type Shared = Rc<std::cell::RefCell<Host>>;

#[cfg(test)]
pub(crate) mod tests;
#[cfg(all(test, target_os = "linux"))]
pub(crate) use tests::failure_updates;

#[cfg(test)]
pub(crate) mod snapshot;
