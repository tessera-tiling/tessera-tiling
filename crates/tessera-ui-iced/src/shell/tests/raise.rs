// SPDX-License-Identifier: GPL-3.0-or-later
//! A request for Preferences while they are open.

use std::rc::Rc;

use iced::advanced::renderer::Headless as _;
use iced::advanced::widget::operation::{Focusable, Outcome, Scrollable};
use iced::advanced::widget::{Id, Operation};
use iced::futures::StreamExt;
use iced_runtime::Action;
use iced_runtime::user_interface::{Cache, UserInterface};
use iced_runtime::window::Action as Asked;
use tessera_ui::preferences::Welcome;
use tessera_ui::preferences::navigation::preferences_page_action;
use tessera_ui::{ActionBus, PreferencesHost, SectionId};

use super::*;
use crate::input::IcedInput;
use crate::runtime::PREFERENCES_PANE;
use crate::surface_draw::Widget;

const DIALOG: u64 = PREFERENCES_PANE + 1;

/// What the system is asked to do with a window.
#[derive(Debug, PartialEq)]
enum Did {
    Open(window::Id),
    Maximize(window::Id),
    Close(window::Id),
    Restore(window::Id),
    Focus(window::Id),
}

/// The loop with its windows on a system without a display.
struct Desk {
    runtime: crate::IcedRuntime,
    state: State,
    /// What the system answers to the question whether a window is minimized.
    minimized: Option<bool>,
    maximized: bool,
    renderer: iced::Renderer,
    /// What iced itself keeps of each window: the scroll place, the caret, the focus.
    kept: HashMap<window::Id, Cache>,
}

/// What a reader sees of the widgets of a window, which no scene holds.
#[derive(Debug, Default, PartialEq)]
struct Seen {
    scrolled: f32,
    focused: Vec<Id>,
}

impl Operation for Seen {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _: Option<&Id>,
        _: iced::Rectangle,
        _: iced::Rectangle,
        translation: iced::Vector,
        _: &mut dyn Scrollable,
    ) {
        self.scrolled += translation.y;
    }

    fn focusable(&mut self, id: Option<&Id>, _: iced::Rectangle, state: &mut dyn Focusable) {
        self.focused
            .extend(id.filter(|_| state.is_focused()).cloned());
    }
}

impl Desk {
    /// Preferences, open and without the focus.
    fn new() -> (Self, window::Id) {
        Self::opened(None)
    }

    /// The first window when there is a `welcome`, else Preferences.
    fn opened(welcome: Option<Welcome>) -> (Self, window::Id) {
        let model = move || {
            let words = tessera_i18n::Localizer::with_locale("en");
            let mut model = tessera_ui::PreferencesModel::new(&words);
            model.welcome = welcome;
            model
        };
        let runtime = crate::IcedRuntime::new(
            crate::runtime::IcedRenderer::Software,
            tessera_ui::hud::HudPlacement::Unsupported,
        );
        runtime.configure_preferences(
            model(),
            Rc::new(model),
            Rc::new(|| tessera_ui::preferences::OpenWindows::Unsupported),
            None,
            Rc::new(|_| Ok(())),
        );
        let renderer = iced::futures::executor::block_on(iced::Renderer::new(
            crate::surface_draw::FONT,
            iced::Pixels(16.0),
            Some("tiny-skia"),
        ))
        .expect("tiny-skia draws without a display");
        let mut desk = Self {
            runtime,
            state: State::default(),
            minimized: None,
            maximized: false,
            renderer,
            kept: HashMap::new(),
        };
        let did = desk.ask();
        let window = window_of(&desk.state, PREFERENCES_PANE);
        assert_eq!(did, [Did::Open(window)], "a first request opens one window");
        (desk, window)
    }

    /// Does `message` and what it leads to.
    fn send(&mut self, message: Message) -> Vec<Did> {
        let mut did = Vec::new();
        let mut messages = vec![message];
        while let Some(message) = messages.pop() {
            let task = update(&mut self.state, message, &self.runtime.shared);
            let Some(mut actions) = iced_runtime::task::into_stream(task) else {
                continue;
            };
            while let Some(action) = iced::futures::executor::block_on(actions.next()) {
                match action {
                    Action::Output(message) => messages.push(message),
                    Action::Widget(operation) => self.operate(operation),
                    Action::Window(Asked::GetMinimized(_, reply)) => {
                        let _ = reply.send(self.minimized);
                    }
                    Action::Window(Asked::GetMaximized(_, reply)) => {
                        let _ = reply.send(self.maximized);
                    }
                    Action::Window(Asked::Open(id, settings, reply)) => {
                        did.push(Did::Open(id));
                        did.extend(settings.maximized.then_some(Did::Maximize(id)));
                        self.kept.insert(id, Cache::new());
                        let _ = reply.send(id);
                    }
                    Action::Window(Asked::Close(id)) => {
                        self.kept.remove(&id);
                        did.push(Did::Close(id));
                    }
                    Action::Window(Asked::Minimize(id, false)) => did.push(Did::Restore(id)),
                    Action::Window(Asked::GainFocus(id)) => did.push(Did::Focus(id)),
                    _ => {}
                }
            }
        }
        did
    }

    /// Runs `act` on the widgets of `window`.
    fn with_widgets<T>(
        &mut self,
        window: window::Id,
        act: impl FnOnce(
            &mut UserInterface<'_, Message, iced::Theme, iced::Renderer>,
            &mut iced::Renderer,
        ) -> T,
    ) -> T {
        let size = (self.state.panes.scene_of(window)).map_or(iced::Size::ZERO, |s| s.size);
        let kept = self.kept.remove(&window).expect("the window is open");
        let drawn = view(&self.state, window);
        let mut widgets = UserInterface::build(drawn, size, kept, &mut self.renderer);
        let answer = act(&mut widgets, &mut self.renderer);
        self.kept.insert(window, widgets.into_cache());
        answer
    }

    /// Runs `operation` on each window, as the loop of iced does.
    fn operate(&mut self, operation: Box<dyn Operation>) {
        let windows: Vec<_> = self.kept.keys().copied().collect();
        let mut next = Some(operation);
        while let Some(mut operation) = next.take() {
            for window in &windows {
                self.with_widgets(*window, |widgets, renderer| {
                    widgets.operate(renderer, &mut *operation);
                });
            }
            if let Outcome::Chain(chained) = operation.finish() {
                next = Some(chained);
            }
        }
    }

    fn seen(&mut self, key: u64) -> Seen {
        let mut seen = Seen::default();
        let window = window_of(&self.state, key);
        self.with_widgets(window, |widgets, renderer| {
            widgets.operate(renderer, &mut seen);
        });
        seen
    }

    /// The reader turns the wheel over the window of `key`.
    fn scroll(&mut self, key: u64, pixels: f32) {
        let window = window_of(&self.state, key);
        self.with_widgets(window, |widgets, renderer| {
            let wheel = iced::mouse::Event::WheelScrolled {
                delta: iced::mouse::ScrollDelta::Pixels { x: 0., y: -pixels },
            };
            let _ = widgets.update(
                &[iced::Event::Mouse(wheel)],
                iced::mouse::Cursor::Available(iced::Point::new(200., 100.)),
                renderer,
                &mut iced::advanced::clipboard::Null,
                &mut Vec::new(),
            );
        });
    }

    fn run(&mut self, action: &str) -> Vec<Did> {
        self.runtime.activate_action(action);
        self.send(Message::Tick)
    }

    fn ask(&mut self) -> Vec<Did> {
        self.run(tessera_ui::PREFERENCES_ACTION)
    }

    /// The reader does `input` to the control `found` of the window of `key`.
    fn edit(&mut self, key: u64, found: impl Fn(&Item) -> bool, input: IcedInput) -> NodeId {
        let scene = &self.state.panes.scenes[&key];
        let id = scene.items.iter().find(|item| found(item));
        let id = id.expect("the control is on the page").id.clone();
        let window = window_of(&self.state, key);
        self.send(Message::Control(window, Msg(id.clone(), input)));
        self.send(Message::Tick);
        id
    }

    fn text_of(&self, key: u64, id: &NodeId) -> Option<&str> {
        let items = &self.state.panes.scenes.get(&key)?.items;
        items.iter().find_map(|item| match &item.widget {
            Widget::Entry { value: text, .. } | Widget::Stepper { text, .. } if item.id == *id => {
                Some(text.as_str())
            }
            _ => None,
        })
    }
}

fn window_of(state: &State, key: u64) -> window::Id {
    state.panes.scenes[&key].window.expect("the window is open")
}

fn open_dialog(state: &mut State) -> window::Id {
    let window = pane_window();
    let panes = &mut state.panes;
    panes.show(
        DIALOG,
        Some(PREFERENCES_PANE),
        size(300., 200.),
        false,
        vec![],
    );
    panes.opened(DIALOG, window);
    window
}

#[test]
fn a_request_restores_the_open_window_and_gives_it_the_focus() {
    let (mut desk, window) = Desk::new();
    let raised = [Did::Restore(window), Did::Focus(window)];
    for minimized in [true, false] {
        desk.minimized = Some(minimized);
        assert_eq!(desk.ask(), raised);
    }
    let dialog = open_dialog(&mut desk.state);
    let both = raised
        .into_iter()
        .chain([Did::Restore(dialog), Did::Focus(dialog)]);
    assert_eq!(
        desk.ask(),
        both.collect::<Vec<_>>(),
        "the dialog comes last, on top"
    );
}

/// The first window takes the same way back as Preferences.
#[test]
fn a_request_brings_the_first_window_back() {
    let (mut desk, window) = Desk::opened(Some(Welcome {
        can_arrange: true,
        needs_permission: false,
        start_at_login: None,
    }));
    desk.minimized = Some(true);
    assert_eq!(desk.ask(), [Did::Restore(window), Did::Focus(window)]);
    desk.minimized = None;
    let did = desk.ask();
    let new = window_of(&desk.state, PREFERENCES_PANE);
    assert_eq!(did, [Did::Open(new), Did::Close(window)]);
}

/// iced cannot restore a window on Wayland, so the reader gets the same page in a new one.
#[test]
fn a_request_on_wayland_shows_a_window_without_the_focus_again() {
    let (mut desk, window) = Desk::new();
    desk.send(Message::Resized(window, size(900., 700.)));
    desk.send(Message::Focused(window));
    assert_eq!(desk.ask(), [], "it is in front already");

    desk.send(Message::Blur(window));
    let dialog = open_dialog(&mut desk.state);
    desk.kept.insert(dialog, Cache::new());
    desk.maximized = true;
    let did = desk.ask();
    let (page, over) = (
        window_of(&desk.state, PREFERENCES_PANE),
        window_of(&desk.state, DIALOG),
    );
    assert_ne!((page, over), (window, dialog));
    assert_eq!(
        did,
        [
            Did::Open(page),
            Did::Maximize(page),
            Did::Close(window),
            Did::Open(over),
            Did::Close(dialog),
        ],
        "each old window stays until its new one is there, and the dialog opens on top"
    );
    assert_eq!(desk.state.panes.windows.len(), 2);
    let scene = &desk.state.panes.scenes[&PREFERENCES_PANE];
    assert_eq!(scene.size, size(900., 700.), "the reader's size stays");

    // The end of the old window is not the reader closing Preferences.
    desk.send(Message::Closed(window));
    assert_eq!(desk.state.panes.windows.len(), 2);
    desk.send(Message::Focused(over));
    assert_eq!(desk.ask(), [], "the dialog is in front");
}

/// Both answers of the system are about the same window, and only the first one finds it open.
#[test]
fn two_requests_in_one_turn_open_one_window() {
    let (mut desk, old) = Desk::new();
    desk.runtime.activate_action(tessera_ui::PREFERENCES_ACTION);
    let did = desk.ask();
    let new = window_of(&desk.state, PREFERENCES_PANE);
    assert_eq!(did, [Did::Open(new), Did::Close(old)]);
}

/// The reader opens Preferences again from the tray while the window stands beside another one.
#[test]
fn a_new_window_has_what_the_reader_typed_and_where_they_were() {
    let (mut desk, _) = Desk::new();
    let number = SectionId::all().iter().find_map(|section| {
        desk.run(&preferences_page_action(*section));
        let items = &desk.state.panes.scenes[&PREFERENCES_PANE].items;
        let stepper = |item: &&Item| matches!(item.widget, Widget::Stepper { .. });
        items.iter().find(stepper).map(|item| item.id.clone())
    });
    let number = number.expect("a page has a number between minus and plus");
    let window = window_of(&desk.state, PREFERENCES_PANE);
    desk.send(Message::Resized(window, size(900., 300.)));
    desk.send(Message::Tick);
    let half = "7 and a half".to_owned();
    let scene = desk.state.panes.scene_of(window).unwrap();
    let _ = scene.move_focus(window, number.clone());
    desk.operate(Box::new(
        iced::advanced::widget::operation::focusable::focus(number.to_string().into()),
    ));
    desk.send(Message::Typing(window, number.clone(), half.clone()));
    desk.scroll(PREFERENCES_PANE, 90.);
    let before = desk.seen(PREFERENCES_PANE);
    assert_eq!(before.scrolled, 90.);
    assert_eq!(before.focused, [Id::from(number.to_string())]);

    desk.ask();
    assert_ne!(window_of(&desk.state, PREFERENCES_PANE), window);
    assert_eq!(
        desk.text_of(PREFERENCES_PANE, &number),
        Some(half.as_str()),
        "the text that does not count yet"
    );
    assert_eq!(desk.seen(PREFERENCES_PANE), before);
}

/// A request that names no page leaves the reader on theirs, with the dialog open over it.
#[test]
fn a_request_keeps_the_page_and_the_rule_in_the_editor() {
    for minimized in [None, Some(true)] {
        let (mut desk, _) = Desk::new();
        desk.minimized = minimized;
        desk.run(&preferences_page_action(SectionId::Rules));
        let new = |item: &Item| item.id.to_string().ends_with("/page-head/line/new");
        desk.edit(PREFERENCES_PANE, new, IcedInput::Press);
        let entry = |item: &Item| matches!(item.widget, Widget::Entry { .. });
        let app = desk.edit(DIALOG, entry, IcedInput::Text("firef".into()));
        assert_eq!(desk.text_of(DIALOG, &app), Some("firef"));

        let scroller = |key| surface_draw::scroll_id(&desk.state.panes.scenes[&key].items);
        assert_ne!(scroller(PREFERENCES_PANE), scroller(DIALOG));
        for action in [
            tessera_ui::PREFERENCES_ACTION.to_owned(),
            preferences_page_action(SectionId::Rules),
        ] {
            desk.run(&action);
            assert_eq!(
                desk.text_of(DIALOG, &app),
                Some("firef"),
                "{action}, minimized: {minimized:?}"
            );
        }
    }
}
