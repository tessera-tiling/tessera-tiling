// SPDX-License-Identifier: GPL-3.0-or-later
//! The Windows (WinUI) Preferences window adapters over the core [`WindowController`]:
//! [`WinUiHost`] (`WindowHost`), [`WinUiRenderer`] (`PageRenderer`), [`WinUiChangePort`]
//! (non-blocking cross-thread `ChangePort`), [`OwnerPicker`] (cross-thread `WindowPicker`), and
//! [`WinUiApp`] (the controller-driven window coordinator).
//!
//! Pure Rust with no Win32 or `windows-reactor` types so the adapters and the window contract kit
//! compile and run on every host; `preferences/window/component.rs` binds them to the live WinUI 3
//! component on Windows.

use std::cell::{Cell, Ref, RefCell};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::{Rc, Weak};
use std::sync::mpsc::{Receiver, Sender, sync_channel};
use std::time::Duration;

use tessera_i18n::Localizer;
use tessera_ui::preferences::change_port::{ChangePort, Reply};
use tessera_ui::preferences::navigation::{
    NavigationSearch, SearchIndex, SectionId, build_search_index, search_node,
};
use tessera_ui::preferences::pages::about::Action as AboutAction;
use tessera_ui::preferences::pages::dialogs::window_id;
use tessera_ui::preferences::pages::driver::{Follow, PageRenderer};
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::pages::shell::{
    ShellOptions, ShellSearch, section_badges, shell_with,
};
use tessera_ui::preferences::window_controller::{
    FolderChoice, FolderChoiceId, PageOpenId, TimerId, WindowCommand, WindowController, WindowHost,
    WindowInput,
};
use tessera_ui::preferences::{
    AboutState, ClickPickOutcome, OpenWindows, PickStartError, PreferencesChange, PreferencesModel,
    WindowPicker, WindowSession,
};
use tessera_ui::toolkit::component::{Tree, TreeNode};
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::realize::RealizeError;
use tessera_ui::tray::TrayShortcut;
use tessera_ui::{OpenError, OpenRequest, OpenTarget, WakeRegistration, WakeTrigger};

use super::pages;
use crate::WinUiProfile;
use crate::runtime::{ChangeRequest, ChangeResponse, OwnerRequest};

mod reads;
mod recorder;
#[cfg(windows)]
pub(crate) use recorder::*;
mod reorder;
#[cfg(windows)]
pub(crate) use reorder::*;

mod change_port;
mod host;
mod owner;
pub use change_port::*;
pub use host::*;
pub use owner::*;
#[cfg(windows)]
mod component;
#[cfg(windows)]
mod confirm;
#[cfg(windows)]
mod remote;
#[cfg(windows)]
pub(crate) use component::*;
#[cfg(windows)]
pub(crate) use confirm::*;
#[cfg(windows)]
pub(crate) use remote::*;

impl WinUiPlatform {
    /// Headless platform with no-op hooks for host-neutral tests.
    #[must_use]
    pub fn headless() -> Self {
        Self {
            arm_timer: Rc::new(|_, _| {}),
            copy: Rc::new(|_| None),
            open_target: Rc::new(|_, _, _| {}),
            wait_change: Rc::new(|_, _| {}),
            wait_pick: Rc::new(|_| {}),
            on_native: Rc::new(|_| {}),
            sections: Vec::new(),
        }
    }
}

/// One search hit: display text shown in the box, its target section, and its control anchor.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchSuggestion {
    pub label: String,
    pub section: SectionId,
    pub anchor: String,
}

/// The Windows Preferences window coordinator: owns [`WindowController`], [`WinUiHost`],
/// [`WinUiRenderer`], [`WinUiChangePort`] and [`OwnerPicker`].
pub struct WinUiApp {
    controller: RefCell<WindowController>,
    notices: Rc<RefCell<NoticesState>>,
    host: RefCell<WinUiHost>,
    renderer: RefCell<WinUiRenderer>,
    port: WinUiChangePort,
    picker: Rc<OwnerPicker>,
    localizer: RefCell<Rc<Localizer>>,
    search_index: RefCell<SearchIndex>,
    queue: RefCell<VecDeque<WindowInput>>,
    busy: Cell<bool>,
    platform: WinUiPlatform,
    me: Weak<Self>,
}

impl WinUiApp {
    /// Builds a closed window coordinator over `model`, `open_windows`, `channel` and `platform`.
    #[must_use]
    pub fn new(
        model: PreferencesModel,
        open_windows: OpenWindows,
        channel: OwnerChannel,
        platform: WinUiPlatform,
    ) -> Rc<Self> {
        let localizer = Rc::new(Localizer::with_locale(model.locale));
        let search_index = build_search_index(&localizer).offered(&model);
        let terms = model.general.terms;
        let notices = Rc::new(RefCell::new(NoticesState::new(
            window_id(),
            content_id(),
            true,
            false,
        )));
        let shared_channel = Rc::new(RefCell::new(channel));
        let snapshot = Rc::new(RefCell::new(SessionSnapshot {
            model,
            open_windows,
        }));
        let port = WinUiChangePort::new(
            Rc::clone(&shared_channel),
            Rc::clone(&snapshot),
            Rc::clone(&platform.wait_change),
        );
        let picker = Rc::new(OwnerPicker::new(
            Rc::clone(&shared_channel),
            Rc::clone(&platform.wait_pick),
        ));
        let session = WindowSession::sharing(
            Rc::clone(&localizer),
            // Controller-driven pages emit `PageEffect::Submit`, handled by `WinUiChangePort`.
            Rc::new(|_| Ok(())),
            {
                let snapshot = Rc::clone(&snapshot);
                Rc::new(move || snapshot.borrow().model.clone())
            },
            Rc::clone(&notices),
        )
        .with_open_windows({
            let snapshot = Rc::clone(&snapshot);
            Rc::new(move || snapshot.borrow().open_windows.clone())
        })
        .with_click_picker(Some(Rc::clone(&picker) as Rc<dyn WindowPicker>))
        .with_sections(platform.sections.clone());
        let pages = PageSet::<WinUiProfile>::new(session, window_id(), content_id());

        Rc::new_cyclic(|me: &Weak<Self>| {
            let inbox = {
                let me = me.clone();
                Rc::new(move |input| {
                    if let Some(app) = me.upgrade() {
                        app.post(input);
                    }
                })
            };
            let controller =
                WindowController::sharing(Rc::clone(&notices), terms, Rc::clone(&localizer))
                    .with_pages(Box::new(pages))
                    .with_inbox(inbox);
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
                host: RefCell::new(WinUiHost::new(native)),
                renderer: RefCell::default(),
                port,
                picker,
                localizer: RefCell::new(localizer),
                search_index: RefCell::new(search_index),
                queue: RefCell::default(),
                busy: Cell::new(false),
                platform,
                me: me.clone(),
            }
        })
    }

    /// Hands `input` to the controller now, or queues it when called reentrantly from a command.
    pub fn post(&self, input: WindowInput) {
        self.queue.borrow_mut().push_back(input);
        if self.busy.replace(true) {
            return;
        }
        loop {
            let Some(input) = self.queue.borrow_mut().pop_front() else {
                break;
            };
            if let WindowInput::LanguageChanged(localizer) = &input {
                *self.localizer.borrow_mut() = Rc::clone(localizer);
                *self.search_index.borrow_mut() =
                    build_search_index(localizer).offered(&self.model());
            }
            let mut commands: Vec<WindowCommand> = Vec::new();
            {
                let mut controller = self.controller.borrow_mut();
                if let WindowInput::Edit(node, _) = &input {
                    controller.handle(WindowInput::Focused(node.clone()), &mut commands);
                }
                controller.handle(input, &mut commands);
            }
            for command in commands {
                self.host.borrow_mut().apply(command);
            }
        }
        self.busy.set(false);
    }

    /// Completes a cross-thread change reply on the UI thread.
    pub fn complete_change(&self, id: u64, response: ChangeResponse) {
        self.port.complete(id, response);
    }

    /// Delivers a cross-thread pick-by-click outcome on the UI thread.
    pub fn finish_pick(&self, outcome: ClickPickOutcome) {
        self.picker.finish(outcome);
    }

    /// Refreshes the snapshot and opens (or raises) the window on `page`.
    pub fn open_page(
        &self,
        page: SectionId,
        model: PreferencesModel,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    ) {
        self.port.refresh(model, open_windows, channel);
        self.rebuild_search_index();
        self.follow_language();
        self.offer_layout_suggestion();
        self.post(WindowInput::Open {
            page: Some(page.id().to_owned()),
        });
    }

    /// Refreshes the snapshot on an open window without changing page, scroll or focus.
    pub fn reload(
        &self,
        model: PreferencesModel,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    ) {
        self.port.refresh(model, open_windows, channel);
        self.rebuild_search_index();
        self.follow_language();
        self.offer_layout_suggestion();
        self.post(WindowInput::ModelChanged);
    }

    /// Reads `model` when the shown page follows what changed in it: the whole session, or the
    /// MCP listener line.
    pub fn follow(
        &self,
        model: PreferencesModel,
        open_windows: OpenWindows,
        channel: OwnerChannel,
    ) {
        let follows = self
            .controller
            .borrow()
            .page()
            .map_or(Follow::Nothing, |page| page.follows());
        let shown = self.model();
        // A page can ignore session changes while its navigation still changes.
        let navigation_changed = SectionId::all()
            .iter()
            .any(|section| section.offered(&model) != section.offered(&shown));
        let changed = navigation_changed
            || match follows {
                Follow::Nothing => false,
                Follow::Session => model != shown,
                Follow::Listener => {
                    let line = |model: &PreferencesModel| {
                        let general = &model.general;
                        (
                            general.mcp_listener,
                            general.mcp_switch_on(),
                            general.mcp_mode,
                        )
                    };
                    line(&model) != line(&shown)
                }
            };
        if changed || model.welcome != shown.welcome {
            self.reload(model, open_windows, channel);
        }
    }

    /// Reads the pending layout suggestion the session holds into the band.
    pub fn offer_layout_suggestion(&self) {
        let model = self.model();
        self.notices
            .borrow_mut()
            .offer_layout_suggestion(&model.layout_suggestions);
    }

    fn rebuild_search_index(&self) {
        let localizer = self.localizer();
        *self.search_index.borrow_mut() = build_search_index(&localizer).offered(&self.model());
    }

    fn follow_language(&self) {
        let locale = self.model().locale;
        if self.localizer.borrow().locale() != locale {
            self.post(WindowInput::LanguageChanged(Rc::new(
                Localizer::with_locale(locale),
            )));
        }
    }

    fn render_page(&self) {
        let controller = self.controller.borrow();
        if let Some(tree) = controller.finished_page() {
            let rendered = self.renderer.borrow_mut().render(&tree);
            debug_assert!(rendered.is_ok(), "immediate renderer cannot fail");
        }
    }

    fn copy(&self, text: &str) {
        let outcome = match (self.platform.copy)(text) {
            None => Ok(()),
            Some(reason) => Err(reason),
        };
        self.post(WindowInput::Copied(outcome));
    }

    /// Opens the owner-bound folder dialog and reports [`WindowInput::FolderChosen`].
    /// Off Windows there is no dialog: it fails closed.
    fn choose_folder(&self, id: FolderChoiceId, initial: Option<PathBuf>) {
        #[cfg(not(windows))]
        {
            let _ = initial;
            self.post(WindowInput::FolderChosen(id, FolderChoice::Failed));
        }
        #[cfg(windows)]
        {
            let choice: FolderChoice = crate::platform::folder::choose_folder(
                crate::platform::window::preferences_window(),
                initial,
            );
            self.post(WindowInput::FolderChosen(id, choice));
        }
    }

    fn submit(&self, change: PreferencesChange) {
        let me = self.me.clone();
        let sent = change.clone();
        self.port.submit(
            change,
            Box::new(move |outcome| {
                let Some(app) = me.upgrade() else { return };
                let saved = outcome.is_ok();
                app.rebuild_search_index();
                app.post(WindowInput::ChangeAnswered(sent, outcome));
                if saved {
                    app.post(WindowInput::ModelChanged);
                    app.follow_language();
                }
            }),
        );
    }

    fn native(&self, command: WindowCommand) {
        match &command {
            WindowCommand::Show(_) | WindowCommand::Render | WindowCommand::Retext => {
                self.render_page();
            }
            WindowCommand::Refresh(node) => self.renderer.borrow_mut().refresh(node),
            WindowCommand::Close => self.renderer.borrow_mut().clear(),
            WindowCommand::ArmTimer(id, after) => (self.platform.arm_timer)(*id, *after),
            WindowCommand::Submit(change) => self.submit(change.clone()),
            WindowCommand::Copy(text) => self.copy(text),
            WindowCommand::About(AboutAction::CopyReport) => {
                let report = AboutState::new(self.model(), self.localizer()).report();
                self.copy(&report);
            }
            WindowCommand::About(AboutAction::Copy) => {
                let text = AboutState::new(self.model(), self.localizer()).copy_text();
                self.copy(&text);
            }
            WindowCommand::OpenUrl(url) => {
                let channel = self.port.channel();
                (self.platform.open_target)(&channel, None, OpenTarget::Url(url.clone()));
            }
            WindowCommand::OpenPageTarget(id, target) => {
                let channel = self.port.channel();
                (self.platform.open_target)(&channel, Some(*id), target.clone());
            }
            WindowCommand::ChooseFolder(id, initial) => self.choose_folder(*id, initial.clone()),
            WindowCommand::Present
            | WindowCommand::ShowPermissions
            | WindowCommand::Form { .. }
            | WindowCommand::ShowToast(_)
            | WindowCommand::HideToast
            | WindowCommand::OpenQuestion(_)
            | WindowCommand::CloseQuestion
            | WindowCommand::Focus(_)
            | WindowCommand::Announce(_)
            | WindowCommand::ClearSearch
            | WindowCommand::SetScheme
            | WindowCommand::RunIntegration(_)
            | WindowCommand::About(_) => {}
        }
        (self.platform.on_native)(&command);
    }
}

/// Whether the permanent preview handler owns this key. Text editors and
/// shortcut capture must receive even an otherwise unhandled Ctrl+Z.
#[must_use]
pub fn settings_undo(key: u32, control_only: bool, editing: bool, recording: bool) -> bool {
    key == 0x5a && control_only && !editing && !recording
}

/// Keep the action row outside the vertical scroller.
#[cfg(windows)]
fn welcome_parts(
    model: &PreferencesModel,
) -> Option<(
    TreeNode,
    TreeNode,
    Option<tessera_ui::toolkit::names::Spacing>,
)> {
    let mut body = tessera_ui::preferences::welcome::tree(model)?;
    let mut footer = body.children.pop()?;
    body.kind = tessera_ui::toolkit::component::NodeKind::Group;
    footer.kind = tessera_ui::toolkit::component::NodeKind::Group;
    // The root inset surrounds both rows, including the fixed actions.
    let inset = body.layout.pad.take();
    Some((body, footer, inset))
}

#[test]
#[cfg(windows)]
fn welcome_window_keeps_actions_outside_scrolling_content() {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    assert!(welcome_parts(&model).is_none());
    model.welcome = Some(tessera_ui::preferences::Welcome {
        start_at_login: Some(true),
        needs_permission: false,
        can_arrange: true,
    });
    let (body, footer, inset) = welcome_parts(&model).unwrap();
    assert_eq!(inset, Some(tessera_ui::toolkit::names::Spacing::Page));
    assert_eq!(body.layout.pad, None);
    assert_eq!(footer.children.len(), 2);
    assert_eq!(
        footer.children[1].id,
        tessera_ui::preferences::welcome::main_button()
    );
    assert!(body.children.iter().all(|n| n.id != footer.id));
}
