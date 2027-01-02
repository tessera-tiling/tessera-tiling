// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use iced::futures::{StreamExt as _, executor::block_on};
use tessera_core::layout::LayoutId;
use tessera_ui::toolkit::component::{Look, NodeKind, NodeState};
use tessera_ui::toolkit::names::Color;
use tessera_ui::wcag::{contrast_ratio, minimum_contrast};
use tessera_ui_test_support::assert_eq;

fn key_event(key: Named, physical: iced::keyboard::key::Code) -> iced::Event {
    iced::Event::Keyboard(iced::keyboard::Event::KeyPressed {
        key: iced::keyboard::Key::Named(key),
        modified_key: iced::keyboard::Key::Named(key),
        physical_key: iced::keyboard::key::Physical::Code(physical),
        location: iced::keyboard::Location::Standard,
        modifiers: iced::keyboard::Modifiers::default(),
        text: None,
        repeat: false,
    })
}

#[rstest::fixture]
fn tab_event() -> iced::Event {
    key_event(Named::Tab, iced::keyboard::key::Code::Tab)
}

#[rstest::fixture]
fn cycle_model() -> tessera_ui::PreferencesModel {
    let mut model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide];
    model.selected_layout = LayoutId::Tall;
    model.shortcuts.registration = tessera_ui::preferences::ShortcutRegistration::Registered;
    model
}

struct Cycle {
    pane: Sidebar,
    rows: Vec<NodeId>,
    targets: Vec<NodeId>,
    painted: Rc<RefCell<Vec<Item>>>,
}

impl Cycle {
    fn open(&mut self, dark: bool) -> crate::preferences::Host {
        let items = Rc::clone(&self.painted);
        let mut host = crate::preferences::tests::host_of(cycle_model(), Rc::clone(&items));
        host.set_dark(dark);
        host.resized(SIZE.0, SIZE.1);
        host.open(tessera_ui::SectionId::Layouts);
        let tree = host.shown_tree();
        let declared: Vec<_> = tree
            .nodes()
            .filter(|node| node.kind == NodeKind::ListRow && node.look == Look::CycleRow)
            .map(|node| node.id.clone())
            .collect();
        assert_eq!(
            declared.len(),
            2,
            "two real layouts configured in the active cycle"
        );
        let shown = items.borrow();
        let mut rows: Vec<_> = shown
            .iter()
            .filter(|item| declared.contains(&item.id))
            .collect();
        rows.sort_by_key(|item| item.frame.1);
        self.rows = rows.iter().map(|item| item.id.clone()).collect();
        assert_eq!(
            self.rows, declared,
            "painted rows preserve core cycle membership and order"
        );
        self.targets = self
            .rows
            .iter()
            .map(|id| {
                tree.root()
                    .focus_target(id)
                    .expect("core cycle control target")
            })
            .collect();
        drop(shown);
        self.pane.dark = dark;
        self.pane.state = State::default();
        self.pane.state.panes.show(
            PANE,
            None,
            size(SIZE.0 as f32, SIZE.1 as f32),
            dark,
            items.take(),
        );
        self.pane.state.panes.opened(PANE, self.pane.window);
        host
    }

    fn capture(&mut self) {
        let scene = self.pane.scene();
        self.pane.pixels = render_focus(&scene.items, SIZE, self.pane.dark, scene.outline_focus());
    }

    fn send(&mut self, message: Message) {
        let _ = update(&mut self.pane.state, message, &self.pane.shared);
        self.capture();
    }

    fn input(&mut self, event: iced::Event, status: iced::event::Status) {
        let message = crate::shell::events::pane_input(event, status, self.pane.window)
            .expect("native pane input");
        self.send(message);
    }

    fn item(&self, row: usize) -> &Item {
        self.pane
            .scene()
            .items
            .iter()
            .find(|item| item.id == self.rows[row])
            .expect("cycle row")
    }

    fn contrast(&self, row: usize) {
        let (width, height) = self.size(row);
        let stroke = tessera_ui::toolkit::focus_ring::WIDTH;
        let edge = stroke / 2.0;
        let ground = stroke + 1.0;
        let wanted = minimum_contrast(Color::Focus, false).expect("focus contrast requirement");
        for at in [0.25, 0.5, 0.75] {
            for (mark, under) in [
                ((width * at, edge), (width * at, ground)),
                ((width - edge, height * at), (width - ground, height * at)),
                ((width * at, height - edge), (width * at, height - ground)),
                ((edge, height * at), (ground, height * at)),
            ] {
                let ratio = contrast_ratio(
                    self.pixel(row, mark.0, mark.1).map(f64::from),
                    self.pixel(row, under.0, under.1).map(f64::from),
                );
                assert!(
                    ratio >= wanted,
                    "cycle row {row}, dark={}, side point {mark:?}: {ratio} below {wanted}",
                    self.pane.dark
                );
            }
        }
    }
}

impl RowRing for Cycle {
    fn show(&mut self, dark: bool) {
        let _ = self.open(dark);
    }

    fn rows(&self) -> usize {
        self.rows.len()
    }

    fn click(&mut self, row: usize) {
        self.input(
            iced::Event::Mouse(iced::mouse::Event::ButtonPressed(iced::mouse::Button::Left)),
            iced::event::Status::Captured,
        );
        self.send(Message::Drag(
            self.pane.window,
            crate::surface_draw::Drag::Grab(self.rows[row].clone()),
        ));
        self.send(Message::Released(self.pane.window));
    }

    fn key(&mut self, row: usize) {
        let wanted = self.targets[row].clone();
        assert_eq!(
            wanted, self.rows[row],
            "the real cycle row keeps its core target"
        );
        let limit = self.pane.scene().items.len();
        for _ in 0..=limit {
            self.input(tab_event(), iced::event::Status::Ignored);
            if self.pane.scene().focus.as_ref() == Some(&wanted) {
                break;
            }
        }
        assert_eq!(
            self.pane.scene().focus.as_ref(),
            Some(&wanted),
            "Tab reaches the core control of cycle row {row}"
        );
        let scene = self.pane.scene();
        assert_eq!(
            a11y::activate(&scene.items, &wanted),
            Some(crate::surface_draw::Msg(wanted.clone(), IcedInput::Press)),
            "cycle activation projects the existing neutral Press"
        );
        let (items, dark, bounds) = (scene.items.clone(), scene.dark, scene.size);
        self.pane.state.panes.show(PANE, None, bounds, dark, items);
        assert_eq!(
            self.pane.scene().focus.as_ref(),
            Some(&wanted),
            "repaint keeps input focus"
        );
        self.capture();
        self.contrast(row);
    }

    fn size(&self, row: usize) -> (f64, f64) {
        let (_, _, width, height) = self.item(row).frame;
        (f64::from(width), f64::from(height))
    }

    fn pixel(&self, row: usize, x: f64, y: f64) -> [u8; 3] {
        let (left, top, width, height) = self.item(row).frame;
        assert!(
            left + width <= SIZE.0 && top + height <= SIZE.1,
            "cycle row outside the test window"
        );
        let at = ((top + y as u32) * SIZE.0 + left + x as u32) as usize * 4;
        [
            self.pane.pixels[at],
            self.pane.pixels[at + 1],
            self.pane.pixels[at + 2],
        ]
    }
}

#[rstest::fixture]
fn cycle() -> Cycle {
    Cycle {
        pane: Sidebar {
            state: State::default(),
            shared: Shared::new(),
            window: pane_window(),
            dark: false,
            pixels: Vec::new(),
        },
        rows: Vec::new(),
        targets: Vec::new(),
        painted: Rc::new(RefCell::new(Vec::new())),
    }
}

#[rstest::rstest]
fn the_cycle_list_row_owns_its_whole_ring_after_tab_and_none_after_a_click(mut cycle: Cycle) {
    assert_row_ring_conforms(&mut cycle);
    for dark in [false, true] {
        cycle.show(dark);
        for row in [0, cycle.rows() - 1] {
            cycle.key(row);
            cycle.click(row);
            let scene = cycle.pane.scene();
            let plain = render_focus(&scene.items, SIZE, dark, None);
            assert!(
                cycle.pane.pixels == plain,
                "a click after Tab leaves a cycle ring: row={row}, dark={dark}"
            );
            cycle.input(tab_event(), iced::event::Status::Captured);
            cycle.contrast(row);
        }
    }
}

#[rstest::rstest]
#[case::space(Named::Space, iced::keyboard::key::Code::Space)]
#[case::enter(Named::Enter, iced::keyboard::key::Code::Enter)]
fn space_and_enter_follow_the_cycle_rows_existing_show_binding(
    mut cycle: Cycle,
    #[case] key: Named,
    #[case] physical: iced::keyboard::key::Code,
) {
    let mut host = cycle.open(false);
    let membership = cycle.rows.clone();
    for row in [membership.len() - 1, 0] {
        let wanted = membership[row].clone();
        assert!(
            !matches!(
                host.shown_tree().get(&wanted).expect("real row").state,
                NodeState::Checked(true)
            ),
            "Show must change the selected preview"
        );
        cycle.key(row);
        let message = crate::shell::events::pane_input(
            key_event(key, physical),
            iced::event::Status::Ignored,
            cycle.pane.window,
        )
        .expect("native activation input");
        let task = update(&mut cycle.pane.state, message, &cycle.pane.shared);
        if let Some(actions) = iced_runtime::task::into_stream(task) {
            for action in block_on(actions.collect::<Vec<_>>()) {
                if let iced_runtime::Action::Output(message) = action {
                    cycle.send(message);
                }
            }
        }
        let controls: Vec<_> = cycle
            .pane
            .shared
            .take_events()
            .into_iter()
            .map(|event| match event {
                PaneEvent::Control(msg) => msg,
                other => panic!("unexpected cycle activation event: {other:?}"),
            })
            .collect();
        assert_eq!(
            controls,
            vec![crate::surface_draw::Msg(wanted.clone(), IcedInput::Press)],
            "keyboard emits the existing neutral Press once"
        );
        for crate::surface_draw::Msg(node, input) in controls {
            host.event(crate::input::to_neutral(&node, input));
            host.tick();
        }
        let tree = host.shown_tree();
        let rows: Vec<_> = tree
            .nodes()
            .filter(|node| node.kind == NodeKind::ListRow && node.look == Look::CycleRow)
            .collect();
        assert_eq!(
            rows.iter().map(|node| node.id.clone()).collect::<Vec<_>>(),
            membership,
            "Show does not change cycle membership or order"
        );
        let selected: Vec<_> = rows
            .iter()
            .filter(|node| matches!(node.state, NodeState::Checked(true)))
            .map(|node| node.id.clone())
            .collect();
        assert_eq!(
            selected,
            vec![wanted],
            "the existing Show binding selects the requested preview"
        );
        cycle.pane.state.panes.show(
            PANE,
            None,
            size(SIZE.0 as f32, SIZE.1 as f32),
            false,
            cycle.painted.take(),
        );
    }
}
