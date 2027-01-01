// SPDX-License-Identifier: GPL-3.0-or-later
//! The size of the main pane on iced's own slider in the preferences window: the pointer and the
//! arrow keys, the sizes the slider only shows, what a reader hears and what the track paints.

use std::cell::Cell;

use iced::futures::{StreamExt, executor::block_on};
use iced::keyboard::{self, key::Named};
use tessera_core::layout::LayoutId;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::pages::layouts::MAIN_PANE_SIZES;
use tessera_ui::toolkit::component::{TextArg, TextRef};
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{
    MAIN_PANE_KEPT_SIZES, main_pane_arrow_cases, main_pane_pointer_cases,
};

use super::*;
use crate::surface_draw::Widget;

/// The size a change asks for, on whichever monitor.
fn asked(change: PreferencesChange) -> u32 {
    match change {
        PreferencesChange::SetMainPaneRatio(size) => size,
        PreferencesChange::OnOutput { change, .. } => asked(*change),
        _ => panic!("the slider asks for a size only"),
    }
}

/// The layouts page over a session whose main pane has a size.
struct Layouts {
    page: Page,
    model: Rc<RefCell<PreferencesModel>>,
    /// How many changes the page reported.
    changes: Rc<Cell<usize>>,
}

impl Layouts {
    fn open(size: u32) -> Self {
        let mut model = PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
        model.selected_layout = LayoutId::Tall;
        model.main_pane_ratio_percent = size;
        let model = Rc::new(RefCell::new(model));
        let changes = Rc::new(Cell::new(0));
        let (write, count) = (Rc::clone(&model), Rc::clone(&changes));
        let page = Page::open(
            &model,
            Rc::new(move |change| {
                count.set(count.get() + 1);
                write.borrow_mut().main_pane_ratio_percent = asked(change);
                Ok(())
            }),
            SectionId::Layouts,
            // So tall that nothing scrolls.
            iced::Size::new(1120.0, 4000.0),
        );
        Self {
            page,
            model,
            changes,
        }
    }

    /// A key press. The window takes a key that no widget took.
    fn press(&mut self, key: Named, pointer: iced::Point) {
        if self.page.send(key_down(key), pointer) == Status::Captured {
            return;
        }
        let task = self.page.tell(Message::PaneKey(self.page.id, key, false));
        let Some(actions) = iced_runtime::task::into_stream(task) else {
            return;
        };
        let answers = actions.filter_map(async |action| match action {
            iced_runtime::Action::Output(message) => Some(message),
            _ => None,
        });
        for message in block_on(answers.collect::<Vec<_>>()) {
            let _ = self.page.tell(message);
        }
    }

    fn point(&mut self, event: mouse::Event, at: iced::Point) {
        self.page.send(iced::Event::Mouse(event), at);
    }

    /// The slider among the items of the page, and its place there.
    fn slider(&self) -> (usize, &Item) {
        let mut items = self.page.scene().items.iter().enumerate();
        items
            .find(|(_, item)| {
                item.id.key("row") == Some(ControlId::MainPaneRatio.id())
                    && matches!(item.widget, Widget::Slider { .. })
            })
            .expect("the slider of the main pane")
    }

    fn track(&self) -> iced::Rectangle {
        self.page.first_part(self.slider().0)
    }

    /// The point `at` this part of the track from its start.
    fn along(&self, at: f64) -> iced::Point {
        let track = self.track();
        iced::Point::new(track.x + track.width * at as f32, track.center_y())
    }

    /// The session has `size`, the slider shows it and a reader hears it.
    fn assert_shows(&self, size: u32, changes: usize) {
        assert_eq!(self.model.borrow().main_pane_ratio_percent, size);
        assert_eq!(self.changes.get(), changes, "changes reported");
        let (_, item) = self.slider();
        let Widget::Slider { value, .. } = &item.widget else {
            unreachable!("found by its kind")
        };
        assert_eq!(*value, size);
        let spoken = TextRef::new(tessera_i18n::ids::UI_LAYOUTS_MAIN_PANE_SIZE_VALUE)
            .arg("value", TextArg::Count(size.into()))
            .resolve(&tessera_i18n::Localizer::with_locale("en"));
        let tree = self.page.scene().tree();
        let (_, heard) = tree
            .nodes
            .iter()
            .find(|(id, _)| *id == a11y::node_id(&item.id))
            .expect("a reader finds the slider");
        assert_eq!(heard.role(), accesskit::Role::Slider);
        assert_eq!(heard.value(), Some(spoken.as_str()));
    }
}

const PRESS: mouse::Event = mouse::Event::ButtonPressed(mouse::Button::Left);
const RELEASE: mouse::Event = mouse::Event::ButtonReleased(mouse::Button::Left);

fn moved(position: iced::Point) -> mouse::Event {
    mouse::Event::CursorMoved { position }
}

fn key_down(key: Named) -> iced::Event {
    let named = keyboard::Key::Named(key);
    iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: named.clone(),
        modified_key: named,
        physical_key: keyboard::key::Physical::Unidentified(
            keyboard::key::NativeCode::Unidentified,
        ),
        location: keyboard::Location::Standard,
        modifiers: keyboard::Modifiers::empty(),
        text: None,
        repeat: false,
    })
}

/// The pointer that rests on the slider changes nothing of what a key does.
#[rstest::rstest]
fn an_arrow_goes_to_the_next_step(#[values(false, true)] pointer_on_the_slider: bool) {
    for case in main_pane_arrow_cases() {
        let keys = if case.increase {
            [Named::ArrowRight, Named::ArrowUp]
        } else {
            [Named::ArrowLeft, Named::ArrowDown]
        };
        for key in keys {
            println!("{key:?} in {case:?}");
            let mut layouts = Layouts::open(case.initial);
            let id = layouts.slider().1.id.clone();
            layouts.page.focus(id.clone());
            assert_eq!(layouts.page.scene().focus.as_ref(), Some(&id));
            let pointer = if pointer_on_the_slider {
                layouts.along(0.5)
            } else {
                iced::Point::ORIGIN
            };
            layouts.press(key, pointer);
            layouts.assert_shows(case.expected, 1);
        }
    }
}

/// An arrow belongs to the control with the focus, not to the one under the pointer.
#[test]
fn an_arrow_over_a_slider_without_the_focus_leaves_it() {
    for size in MAIN_PANE_KEPT_SIZES {
        for key in [Named::ArrowUp, Named::ArrowDown] {
            let mut layouts = Layouts::open(size);
            let pointer = layouts.along(0.5);
            assert_eq!(layouts.page.send(key_down(key), pointer), Status::Ignored);
            layouts.assert_shows(size, 0);
        }
    }
}

#[test]
fn a_click_on_the_track_goes_to_the_step_there() {
    for case in main_pane_pointer_cases() {
        println!("{case:?}");
        let mut layouts = Layouts::open(case.initial);
        let at = layouts.along(case.at);
        for event in [moved(at), PRESS, RELEASE] {
            layouts.point(event, at);
        }
        layouts.assert_shows(case.expected, 1);
    }
}

/// The page is painted again during the drag, and the drag goes on until the release.
#[test]
fn a_drag_of_the_knob_ends_on_the_step_there() {
    let [low, .., high] = MAIN_PANE_SIZES;
    for case in main_pane_pointer_cases() {
        println!("{case:?}");
        let mut layouts = Layouts::open(case.initial);
        let rests = case.initial.clamp(low, high);
        let mut knob = layouts.along(f64::from(rests - low) / f64::from(high - low));
        // The very end of the track is no longer over it.
        knob.x -= 1.0;
        let to = layouts.along(case.at);
        for (event, at) in [(moved(knob), knob), (PRESS, knob), (moved(to), to)] {
            layouts.point(event, at);
        }
        let reported = layouts.changes.get();
        layouts.assert_shows(case.expected, reported);
        layouts.point(RELEASE, to);
        layouts.point(moved(knob), knob);
        layouts.assert_shows(case.expected, reported);
    }
}

#[test]
fn a_size_that_is_no_step_is_shown_and_kept() {
    for size in MAIN_PANE_KEPT_SIZES {
        let mut layouts = Layouts::open(size);
        let track = layouts.track();
        let texts = layouts.page.texts();
        let beside = texts.iter().find(|(_, at)| {
            at.x >= track.x + track.width && (at.y..at.y + at.height).contains(&track.center_y())
        });
        let (text, _) = beside.expect("the size stands beside the slider");
        assert_eq!(*text, size.to_string());
        let over = layouts.along(0.5);
        layouts.point(moved(over), over);
        layouts.assert_shows(size, 0);
    }
}

#[test]
fn the_filled_part_of_the_track_has_the_accent_of_the_session() {
    tessera_ui::plugin::notify_accent(Some([200, 30, 90]));
    let mut layouts = Layouts::open(MAIN_PANE_KEPT_SIZES[0]);
    for dark in [false, true] {
        let _ = layouts.page.tell(Message::Dark(dark));
        assert_eq!(layouts.page.scene().dark, dark);
        let track = layouts.track();
        let painted = layouts.page.paint(1.0);
        let [filled, rest] =
            [0.25, 0.9].map(|part| painted.at(track.x + track.width * part, track.center_y()));
        let accent = tessera_ui::accent::accent_in_force(dark).expect("the session has an accent");
        let [r, g, b, _] = iced::Theme::Dark.palette().primary.into_rgba8();
        assert!(!near(accent, [r, g, b]), "{accent:?} is iced's own blue");
        assert!(
            near(filled, accent),
            "dark {dark}: {filled:?}, not {accent:?}"
        );
        assert!(!near(rest, accent), "dark {dark}: the rest is filled");
    }
    tessera_ui::plugin::notify_accent(None);
}
