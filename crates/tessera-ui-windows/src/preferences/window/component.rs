// SPDX-License-Identifier: GPL-3.0-or-later
//! The WinUI 3 Preferences window component: the `windows-reactor` state over [`WinUiApp`](super::WinUiApp), the messages it handles and the effects it drains. Decisions stay in the core.

use super::*;
use crate::ChangeResponse;
use crate::peers::tree::{Typing, render, render_with_focus, take_toasts, title_bar_mark_icon};
use crate::platform::theme;
use crate::platform::window::{apply_preferences_size, preferences_window};
use crate::preferences::pages;
use crate::preferences::window::{OwnerChannel, WinUiApp, WinUiPlatform};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Duration;
use tessera_i18n::Localizer;
use tessera_ui::EnvironmentAppearance as _;
use tessera_ui::color_scheme::SchemeChoice;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::{NavGroup, SectionId};
use tessera_ui::preferences::pages::dialogs::{DialogRequest, initial_focus};
use tessera_ui::preferences::pages::shell::nav_item_id;
use tessera_ui::preferences::window_chrome::ShellText;
use tessera_ui::preferences::window_controller::{PageOpenId, TimerId, WindowCommand, WindowInput};
use tessera_ui::preferences::{ClickPickOutcome, OpenWindows, PreferencesModel};
use tessera_ui::provider::Design;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec, page_foot};
use tessera_ui::toolkit::names::{ColorScheme, ColorSpec, Measure};
use tessera_ui::toolkit::recorder::CaptureReport as Report;
use tessera_ui::{OpenError, OpenRequest};
use tessera_ui_platform_windows::WindowsEnvironmentAppearance;
use tessera_ui_platform_windows::guard::guarded_winui;
use tessera_ui_tables::windows::Win32Translation;
use windows::Win32::UI::WindowsAndMessaging::{SW_HIDE, SW_SHOW, ShowWindow};
use windows_reactor::{
    AutoSuggestBox, AutomationNotification, AutomationNotificationKind,
    AutomationNotificationProcessing, Border, Color, Component, ComponentCompletion,
    ComponentContext, ComponentTimer, ContentDialog, ContentDialogExt, ContentDialogResult,
    ElementRef, FontWeight, Grid, GridLength, HorizontalAlignment, Icon, InputModifiers,
    KeyEventInfo, KeyedView, NavigationView, NavigationViewBackButtonVisible, NavigationViewItem,
    NavigationViewPaneDisplayMode, ResourceOverrides, RoutedCallback, ScrollViewer, StackPanel,
    TextBlock, TextBox, Thickness, TitleBar, VerticalAlignment, View, ViewContext, WindowBackdrop,
    WindowTitleBarHeight, WindowVisuals,
};

mod alerts;
mod chrome;
mod welcome;

#[cfg(test)]
mod keyed_reader;
mod messages;
mod notices;
mod search_box;
mod shell_chord;
#[cfg(test)]
mod tests;
mod window_keys;

/// Initial inputs passed to [`PreferencesWindow::create`] when first mounting the window.
#[derive(Clone)]
pub(crate) struct WinUiInit {
    model: PreferencesModel,
    open_windows: OpenWindows,
    channel: OwnerChannel,
    first_page: Option<SectionId>,
    custom_trees: Option<Vec<Tree>>,
    sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    #[cfg(test)]
    focus_probe: Option<NodeId>,
}

impl WinUiInit {
    pub(crate) fn new(
        model: PreferencesModel,
        open_windows: OpenWindows,
        channel: OwnerChannel,
        first_page: Option<SectionId>,
    ) -> Self {
        Self {
            model,
            open_windows,
            channel,
            first_page,
            custom_trees: None,
            #[cfg(test)]
            focus_probe: None,
            sections: Vec::new(),
        }
    }

    pub(crate) fn with_sections(
        mut self,
        sections: Vec<std::sync::Arc<dyn tessera_ui::extension::SectionContribution>>,
    ) -> Self {
        self.sections = sections;
        self
    }

    pub(crate) fn with_trees(mut self, trees: Vec<Tree>) -> Self {
        self.custom_trees = Some(trees);
        self
    }
    #[cfg(test)]
    pub(crate) fn with_focus_probe(mut self, target: NodeId) -> Self {
        self.focus_probe = Some(target);
        self
    }
}

impl PartialEq for WinUiInit {
    fn eq(&self, other: &Self) -> bool {
        self.model.locale == other.model.locale
            && self.open_windows == other.open_windows
            && self.first_page == other.first_page
            && self.custom_trees == other.custom_trees
    }
}

impl Eq for WinUiInit {}

/// Pending native side effects queued during controller dispatch and executed with `&ComponentContext`.
#[derive(Default)]
pub(crate) struct PendingEffects {
    timers: RefCell<Vec<(TimerId, Duration)>>,
    present: Cell<bool>,
    close: Cell<bool>,
    scheme: Cell<bool>,
    close_question: Cell<bool>,
    /// The next view moves focus to the search field: its keys were pressed, or Tab left a
    /// recorder.
    focus_search: Cell<bool>,
    /// The focus generation that already queued its post-activation pass.
    nav_armed: Cell<u64>,
    /// The focus generation whose row was focused again after its page was selected.
    nav_placed: Cell<u64>,
    page_armed: Cell<u64>,
}

/// The WinUI preferences window component: thin shell over [`WinUiApp`].
pub(crate) struct PreferencesWindow {
    held_notice: Option<(NodeId, bool, bool)>,
    field_focus: bool,
    /// The stepper whose box holds a text that does not count yet, and that text.
    typed: Option<(NodeId, String)>,
    secondary: bool,
    welcome: bool,
    app: Rc<WinUiApp>,
    pending: Rc<PendingEffects>,
    speech: RefCell<notices::Speech>,
    timers: Vec<(TimerId, ComponentTimer)>,
    scheme: SchemeChoice,
    external_ask: Option<ExternalAsk>,
    /// Tracks native `ContentDialog` key generation for page-owned dialogs (the Rules editor).
    page_dialog_open: bool,
    page_dialog_gen: u64,
    /// Counts picks that named a window so WinUI re-runs focus on the editor's application field.
    pick_seq: u64,
    /// Transient chord capture while a shortcut recorder listens (WinUI has no native capture).
    recording: Rc<RefCell<RecorderCapture>>,
    /// The shell hook already stepped this press: the WinUI key event must not step it again.
    shell_key: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The sidebar row the core wants focused, so the post-activation pass can reach it.
    nav_item: RefCell<Option<ElementRef<NavigationViewItem>>>,
    /// The page control the core wants focused. One reference for every view: a new one would
    /// drop the focus request that the view before it queued.
    page_item: ElementRef,
    /// Posts a swallowed Win chord from the low-level hook's thread.
    completion: ComponentCompletion<Message>,
    custom_trees: Option<Vec<Tree>>,
    /// The line the reader marked with an arrow in the search list: the field shows it.
    marked: Option<String>,
    /// The last line of the search list was pressed before the field reported its text.
    note_pressed: bool,
    /// The width of the window in logical pixels, as it last reported it.
    #[cfg(test)]
    focus_probe: Option<NodeId>,
    width: u32,
}

impl Drop for PreferencesWindow {
    fn drop(&mut self) {
        let mut bridge = bridge_for(self.secondary)
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        bridge.completion = None;
        if let Some(ask) = self.external_ask.take() {
            let _ = ask.reply.send(ask.question.cancel.0);
        }
        for (question, reply) in bridge.pending_asks.drain(..) {
            let _ = reply.send(question.cancel.0);
        }
    }
}

/// The listening shortcut recorder under `node`, if any.
pub(crate) fn recording_recorder(node: &TreeNode) -> Option<NodeId> {
    if node.kind == NodeKind::ShortcutRecorder && node.recording {
        return Some(node.id.clone());
    }
    node.children.iter().find_map(recording_recorder)
}

/// Whether `node` holds a shortcut recorder, idle or recording: pulling the focus back to the
/// sidebar row would eat the chord it is about to read.
pub(crate) fn page_has_recorder(node: &TreeNode) -> bool {
    node.kind == NodeKind::ShortcutRecorder || node.children.iter().any(page_has_recorder)
}

/// The native title of a page dialog or sheet: the title text declared on its surface root.
pub(crate) fn dialog_title(dialog: &Tree, localizer: &Localizer) -> String {
    dialog
        .root()
        .text
        .as_ref()
        .map(|text| text.resolve(localizer))
        .unwrap_or_default()
}

pub(crate) enum Message {
    #[cfg(test)]
    ReadPage(Sender<Option<TreeNode>>),
    #[cfg(test)]
    ReadDialog(Sender<Option<TreeNode>>),
    #[cfg(test)]
    ReadFocusProbe(Sender<bool>),
    Undo,
    FieldFocus(bool),
    Hold(NodeId, bool, bool),
    WindowWidth(u32),
    Section(Option<String>),
    Search(String),
    /// Return in the search field, or a press on a result, with the text it stands for.
    SearchSubmitted(String),
    /// The keys of the search were pressed.
    FocusSearch,
    Control(NodeId, Edit),
    /// What the reader does in the box of the stepper `0`.
    Typing(NodeId, Typing),
    RecorderStep(NodeId, Option<Report>),
    /// A Win chord the shell hook swallowed, stepped here on the UI thread.
    ShellChord(tessera_ui_platform_windows::Win32KeyEvent),
    /// The opening row asks for focus again, after the row is realized.
    FocusNav,
    FocusPage(u64),
    /// The page content took the focus the core still names as a sidebar row.
    ReclaimNav,
    /// The reader dragged the row `0` of a reorderable list onto the place of the row `1`.
    Reorder(NodeId, NodeId),
    /// The reader pressed Alt + an arrow on a reorderable list whose row `0` is shown.
    Order(NodeId, tessera_ui::preferences::OrderArrow),
    Drop(NodeId, String),
    Timer(TimerId),
    ChangeReplied(u64, Box<ChangeResponse>),
    PickEnded(ClickPickOutcome),
    TargetOpened(PageOpenId, Result<(), OpenError>),
    QuestionClosed(u64, ContentDialogResult),
    PageDialogClosed(u64),
    Remote(RemoteEvent),
}

impl Component for PreferencesWindow {
    type Input = WinUiInit;
    type Message = Message;

    fn create(input: &WinUiInit, context: &ComponentContext<Self>) -> Self {
        let completion = context.completion();
        let queued_asks = {
            let mut bridge = bridge_for(input.model.welcome.is_some())
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            bridge.completion = Some(completion.clone());
            std::mem::take(&mut bridge.pending_asks)
        };
        let pending = Rc::new(PendingEffects::default());
        let platform = WinUiPlatform {
            arm_timer: {
                let pending = Rc::clone(&pending);
                Rc::new(move |id, after| pending.timers.borrow_mut().push((id, after)))
            },
            copy: Rc::new(|text| {
                let Some(hwnd) = preferences_window() else {
                    return Some("window handle unavailable".to_owned());
                };
                tessera_ui_platform_windows::clipboard::copy_text(hwnd, text)
                    .err()
                    .map(|error| error.to_string())
            }),
            open_target: {
                let completion = completion.clone();
                Rc::new(move |channel, id, target| {
                    let receiver = channel.open_target(OpenRequest { target });
                    if let Some(id) = id {
                        let completion = completion.clone();
                        std::thread::spawn(move || {
                            let outcome = receiver.recv().unwrap_or_else(|_| {
                                Err(OpenError::Io(std::io::Error::from(
                                    std::io::ErrorKind::Unsupported,
                                )))
                            });
                            let _ = completion.complete(Message::TargetOpened(id, outcome));
                        });
                    }
                })
            },
            wait_change: {
                let completion = completion.clone();
                Rc::new(move |id, receiver| {
                    let completion = completion.clone();
                    std::thread::spawn(move || {
                        if let Ok(response) = receiver.recv() {
                            let _ =
                                completion.complete(Message::ChangeReplied(id, Box::new(response)));
                        }
                    });
                })
            },
            wait_pick: {
                let completion = completion.clone();
                Rc::new(move |receiver| {
                    let completion = completion.clone();
                    std::thread::spawn(move || {
                        let outcome = receiver.recv().unwrap_or(ClickPickOutcome::Cancelled);
                        let _ = completion.complete(Message::PickEnded(outcome));
                    });
                })
            },
            sections: input.sections.clone(),
            on_native: {
                let pending = Rc::clone(&pending);
                Rc::new(move |command| match command {
                    WindowCommand::Present => pending.present.set(true),
                    WindowCommand::Close => pending.close.set(true),
                    WindowCommand::SetScheme => pending.scheme.set(true),
                    WindowCommand::CloseQuestion => pending.close_question.set(true),
                    WindowCommand::Focus(node) if *node == search_node() => {
                        pending.focus_search.set(true);
                    }
                    _ => {}
                })
            },
        };
        let app = WinUiApp::new(
            input.model.clone(),
            input.open_windows.clone(),
            input.channel.clone(),
            platform,
        );
        app.post(WindowInput::Open {
            page: input.first_page.map(|page| page.id().to_owned()),
        });
        let welcome = input.model.welcome.is_some();
        if let Some(change) = tessera_ui::preferences::welcome::opened(input.model.welcome) {
            app.submit(change);
        }
        let mut window = Self {
            secondary: welcome,
            welcome,
            app,
            held_notice: None,
            speech: RefCell::default(),
            field_focus: false,
            typed: None,
            pending,
            timers: Vec::new(),
            scheme: theme::current(),
            external_ask: None,
            page_dialog_open: false,
            page_dialog_gen: 0,
            pick_seq: 0,
            recording: Rc::default(),
            shell_key: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            nav_item: RefCell::new(None),
            page_item: ElementRef::new(),
            completion: completion.clone(),
            custom_trees: input.custom_trees.clone(),
            marked: None,
            note_pressed: false,
            width: WindowSpec::PREFERENCES.width(),
            #[cfg(test)]
            focus_probe: input.focus_probe.clone(),
        };
        for (question, reply) in queued_asks {
            window.handle_external_ask(question, reply);
        }
        window.drain_effects(context);
        window
    }

    /// The window is declared again (a new open, also of a window the close box hid): it takes the
    /// new trees and model and turns to the page that was asked for.
    fn input_changed(&mut self, input: &WinUiInit, context: &ComponentContext<Self>) {
        guarded_winui("winui input", (), || {
            self.custom_trees = input.custom_trees.clone();
            self.welcome = input.model.welcome.is_some();
            if let Some(change) = tessera_ui::preferences::welcome::opened(input.model.welcome) {
                self.app.submit(change);
            }
            self.app.open_page(
                input.first_page,
                input.model.clone(),
                input.open_windows.clone(),
                input.channel.clone(),
            );
            self.drain_effects(context);
        });
    }

    fn update(&mut self, message: Message, context: &ComponentContext<Self>) {
        // The reactor aborts the process on a panic: nothing unwinds into it.
        guarded_winui("winui update", (), || {
            self.handle_message(message);
            if self.welcome && self.app.model().welcome.is_none() {
                self.welcome = false;
                self.pending.close.set(true);
            }
            self.drain_effects(context);
        });
    }

    fn view(&self, _input: &WinUiInit, context: &mut ViewContext<Self>) -> View {
        guarded_winui("winui view", StackPanel::new().into(), || {
            self.shell(context)
        })
    }
}

impl PreferencesWindow {
    fn drain_effects(&mut self, context: &ComponentContext<Self>) {
        if self.pending.scheme.replace(false) {
            self.scheme = theme::current();
        }
        if self.pending.close_question.replace(false)
            && let Some(ask) = self.external_ask.take()
        {
            let _ = ask.reply.send(ask.question.cancel.0);
        }
        let armed: Vec<_> = self.pending.timers.borrow_mut().drain(..).collect();
        for (id, after) in armed {
            let timer = context.set_timeout(after, Message::Timer(id));
            self.timers.push((id, timer));
        }
        if self.pending.present.replace(false) {
            if let Some(hwnd) = crate::platform::window::surface_window(self.secondary) {
                // SAFETY: `hwnd` is this process's live preferences window.
                let _ = unsafe { ShowWindow(hwnd, SW_SHOW) };
            }
            let _ = context.activate_window();
        }
        if self.pending.close.replace(false) {
            self.timers.clear();
            if let Some(ask) = self.external_ask.take() {
                let _ = ask.reply.send(ask.question.cancel.0);
            }
            if let Some(hwnd) = crate::platform::window::surface_window(self.secondary) {
                match tessera_ui_platform_windows::shell::lifetime::current().on_close() {
                    tessera_ui::preferences::window_actions::WindowClose::Hide => {
                        // SAFETY: `hwnd` is this process's live preferences window.
                        let _ = unsafe { ShowWindow(hwnd, SW_HIDE) };
                    }
                    tessera_ui::preferences::window_actions::WindowClose::Destroy => {
                        let _ = context.close_window();
                    }
                }
            }
        }
        let dialog_now = self.app.page_dialog().is_some();
        if dialog_now && !self.page_dialog_open {
            self.page_dialog_gen = self.page_dialog_gen.wrapping_add(1);
        }
        self.page_dialog_open = dialog_now;
    }
}

#[cfg(test)]
mod modifier_hint;
