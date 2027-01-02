// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced window draws the values the core holds: a `WindowController` over the iced page
//! set commands `Render` and `Refresh`, a host that obeys them the way the provider does puts
//! the page tree in the mirror, and the mirror shows the session's value, the draft the page
//! keeps, and the confirmed value again after a refusal or an Escape.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::notices::state::NoticesState;
use tessera_ui::preferences::pages::page_set::PageSet;
use tessera_ui::preferences::window_controller::{WindowCommand, WindowController, WindowInput};
use tessera_ui::preferences::{SessionTerms, WindowSession};
use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{Direction, Rect, Size, Viewport};
use tessera_ui::toolkit::realize::Realizer;
use tessera_ui::{ChangeFailure, PreferencesChange, PreferencesModel};
use tessera_ui_iced::{IcedFactory, IcedProfile, MirrorStore, view};
use tessera_ui_tables::iced::IcedTable;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::{contributed_page_tree, layout_suggestion_page_tree};

const MIN_WIDTH: &str = "layouts.min-width";

/// What the session answers to a change: it takes it into the model, or refuses it.
type Answer = Rc<dyn Fn(&PreferencesChange) -> Result<(), ChangeFailure>>;

/// The provider's side of the window: the controller and the mirror the iced view reads.
struct Window {
    controller: WindowController,
    realizer: Realizer<IcedFactory>,
    store: MirrorStore,
    localizer: Rc<Localizer>,
    model: Rc<RefCell<PreferencesModel>>,
    answer: Answer,
    commands: Vec<WindowCommand>,
}

impl Window {
    fn new(model: PreferencesModel, answer: Answer) -> Self {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let model = Rc::new(RefCell::new(model));
        let window = NodeId::root(Surface::Preferences);
        let content = window.child("content");
        let snapshot = Rc::clone(&model);
        let session = WindowSession::new(
            Rc::clone(&localizer),
            Rc::new(|_| Ok(())),
            Rc::new(move || snapshot.borrow().clone()),
            NoticesState::new(window.clone(), content.clone(), true, false),
        );
        let controller = WindowController::sharing(
            session.shared_notices(),
            SessionTerms::default(),
            Rc::clone(&localizer),
        )
        .with_pages(Box::new(PageSet::<IcedProfile>::new(
            session, window, content,
        )));
        let store = MirrorStore::new();
        Self {
            controller,
            realizer: Realizer::new(IcedFactory::new(store.clone())),
            store,
            localizer,
            model,
            answer,
            commands: Vec::new(),
        }
    }

    /// Hands `input` to the controller and obeys every command until it asks nothing more.
    fn handle(&mut self, input: WindowInput) {
        let mut inputs = vec![input];
        while let Some(input) = inputs.pop() {
            let mut commands = Vec::new();
            self.controller.handle(input, &mut commands);
            for command in commands {
                match &command {
                    WindowCommand::Present | WindowCommand::Show(_) | WindowCommand::Render => {
                        self.render();
                    }
                    WindowCommand::Refresh(node) => self.realizer.refresh(node),
                    WindowCommand::Submit(change) => {
                        let outcome = (self.answer)(change);
                        if outcome.is_ok() {
                            self.model.borrow_mut().general.window_minimum_width = match change {
                                PreferencesChange::SetWindowMinimumWidth(width) => *width,
                                other => panic!("only the width changes here: {other:?}"),
                            };
                        }
                        inputs.push(WindowInput::ChangeAnswered(change.clone(), outcome));
                    }
                    _ => {}
                }
                self.commands.push(command);
            }
        }
    }

    fn render(&mut self) {
        let page = self.controller.page().expect("the window has a page set");
        view::draw(
            &mut self.realizer,
            page.tree(),
            &IcedTable,
            Viewport {
                size: Size {
                    width: 900,
                    height: 800,
                },
                compact: false,
            },
            Direction::Ltr,
            &DrawnValues::DEFAULT,
            &self.localizer,
            |_, width| Size { width, height: 24 },
        )
        .expect("the page realizes");
    }

    /// The number control of the row `row`, as the mirror holds it.
    fn number(&self, row: &str) -> (NodeId, u32, Option<String>) {
        let node = self
            .store
            .nodes()
            .into_iter()
            .find(|node| node.kind == NodeKind::Number && node.id.key("row") == Some(row))
            .unwrap_or_else(|| panic!("the mirror holds the number of {row}"));
        match node.state {
            NodeState::Number(number) => (node.id, number.value, number.draft),
            other => panic!("{row} is a number: {other:?}"),
        }
    }

    fn refreshed(&self, node: &NodeId) -> bool {
        self.commands
            .iter()
            .any(|command| matches!(command, WindowCommand::Refresh(id) if id == node))
    }
}

fn model(width: u32) -> PreferencesModel {
    let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
    model.general.window_minimum_width = width;
    model
}

fn opened(width: u32, answer: Answer) -> Window {
    let mut window = Window::new(model(width), answer);
    window.handle(WindowInput::Open { page: None });
    window.handle(WindowInput::SectionPicked(SectionId::Layouts));
    window
}

#[test]
fn render_puts_the_session_value_in_the_mirror() {
    let window = opened(320, Rc::new(|_| Ok(())));

    let (_, value, draft) = window.number(MIN_WIDTH);

    assert_eq!((value, draft), (320, None));
}

#[test]
fn an_accepted_change_reaches_the_mirror() {
    let mut window = opened(320, Rc::new(|_| Ok(())));
    let (node, _, _) = window.number(MIN_WIDTH);

    window.handle(WindowInput::Edit(node, Edit::Number(700)));

    assert_eq!(window.number(MIN_WIDTH).1, 700);
}

#[test]
fn a_refused_change_is_refreshed_back_to_the_session_value() {
    let mut window = opened(
        320,
        Rc::new(|_| Err(ChangeFailure::Rejected("refused".to_owned()))),
    );
    let (node, _, _) = window.number(MIN_WIDTH);

    window.handle(WindowInput::Edit(node.clone(), Edit::Number(700)));

    assert!(window.refreshed(&node), "the core asks for a refresh");
    assert_eq!(window.number(MIN_WIDTH).1, 320);
}

#[test]
fn escape_refreshes_a_draft_back_to_the_session_value() {
    let mut window = opened(320, Rc::new(|_| Ok(())));
    let (node, _, _) = window.number(MIN_WIDTH);
    window.handle(WindowInput::Edit(
        node.clone(),
        Edit::Text("12a".to_owned()),
    ));
    assert_eq!(window.number(MIN_WIDTH).2.as_deref(), Some("12a"));

    window.handle(WindowInput::Escape);

    assert!(window.refreshed(&node), "the core asks for a refresh");
    assert_eq!(window.number(MIN_WIDTH), (node, 320, None));
}

/// The layout suggestion notice and rows reach the mirror with the kind and the words the core
/// resolves for each node.
#[rstest::rstest]
#[case::broken_configuration(tessera_ui_test_support::conformance::broken_configuration_tree())]
#[case::welcome_window(tessera_ui_test_support::conformance::welcome_window_tree())]
#[case::integration(tessera_ui_test_support::conformance::integration_page_tree())]
#[case::layout_suggestion(layout_suggestion_page_tree::<IcedProfile>())]
#[case::swap_bands(tessera_ui_test_support::conformance::swap_bands_tree())]
#[case::problems(tessera_ui_test_support::conformance::problem_trees()[0].clone())]
#[case::file_sheet(tessera_ui_test_support::conformance::problem_trees()[1].clone())]
#[case::contributed_page(contributed_page_tree())]
#[case::rule_monitor(tessera_ui_test_support::conformance::control_and_rule_form_tree())]
fn the_tree_reaches_the_mirror_with_the_core_words(#[case] tree: Tree) {
    let localizer = Localizer::with_locale("en");
    let store = MirrorStore::default();
    let mut realizer = Realizer::new(IcedFactory::new(store.clone()));
    view::draw(
        &mut realizer,
        &tree,
        &IcedTable,
        Viewport {
            size: Size {
                width: 900,
                height: 800,
            },
            compact: false,
        },
        Direction::Ltr,
        &DrawnValues::DEFAULT,
        &localizer,
        |_, width| Size { width, height: 24 },
    )
    .expect("the tree realizes");
    let anywhere = Position::Frame(Rect {
        x: 0,
        y: 0,
        width: 1,
        height: 1,
    });

    let (core, mirror): (Vec<_>, Vec<_>) = tree
        .realized_nodes(false)
        .map(|node| {
            let core = ResolvedNode::of(
                node,
                None,
                0,
                anywhere,
                &localizer,
                Rc::new(DrawnValues::DEFAULT),
            );
            let mirror = store
                .get(&node.id)
                .map(|peer| (peer.kind, peer.text, peer.options, peer.selected));
            (
                (
                    node.id.clone(),
                    Some((core.kind, core.text, core.options, core.selected)),
                ),
                (node.id.clone(), mirror),
            )
        })
        .unzip();

    assert!(
        core.iter()
            .any(|(_, node)| matches!(node, Some((_, Some(_), _, _)))),
        "the tree holds words"
    );
    assert_eq!(mirror, core);
    for node in tree
        .nodes()
        .filter(|n| n.id.key("level").is_some() && n.kind == NodeKind::Chip)
    {
        use tessera_ui::accent::AccentPaint;
        use tessera_ui::toolkit::names::Color;
        let (track, fill, _) = DrawnValues::DEFAULT.levels();
        let selected = node.state == NodeState::Checked(true);
        for dark in [false, true] {
            let style = view::button_style_at(&store, &node.id, dark).expect("level button");
            let (background, text_color) = if selected {
                let [r, g, b, _] = view::role(fill, dark).into_rgba8();
                let [cr, cg, cb, _] = view::role(track, dark).into_rgba8();
                let (action_fill, action_ink) =
                    AccentPaint::new([r, g, b], dark, [cr, cg, cb]).action(true);
                (
                    iced::Color::from_rgb8(action_fill[0], action_fill[1], action_fill[2]),
                    iced::Color::from_rgb8(action_ink[0], action_ink[1], action_ink[2]),
                )
            } else {
                (view::role(track, dark), view::role(Color::Text, dark))
            };
            assert_eq!(style.background, Some(iced::Background::Color(background)));
            assert_eq!(style.text_color, text_color);
        }
    }
}

#[test]
fn integration_band_asks_before_delivering_exactly_one_change() {
    use tessera_ui::preferences::pages::dialogs::confirm_button_id;
    let mut session = model(430);
    tessera_ui::preferences::capture::missing_integration(&mut session);
    let mut window = Window::new(session, Rc::new(|_| unreachable!()));
    window.handle(WindowInput::Open {
        page: Some(SectionId::Session.id().into()),
    });
    let id = window
        .store
        .nodes()
        .into_iter()
        .find(|n| n.id.key("action") == Some("install"))
        .unwrap()
        .id;
    for yes in [false, true] {
        window.handle(WindowInput::Edit(id.clone(), Edit::Press));
        let q = &window.controller.question().unwrap().root().id;
        let answer = if yes {
            confirm_button_id(q)
        } else {
            q.child("cancel")
        };
        window.handle(WindowInput::Edit(answer, Edit::Press));
        assert!(window.controller.question().is_none());
        assert_eq!(
            window
                .commands
                .iter()
                .filter(|cmd| matches!(cmd, WindowCommand::RunIntegration(_)))
                .count(),
            usize::from(yes)
        );
    }
}

#[test]
fn undo_notice_keyboard_and_long_question() {
    tessera_ui_test_support::conformance::assert_undo_conforms::<IcedProfile>();
}

#[test]
fn hud_notice_text_and_signs_have_contrast() {
    let card = DrawnValues::DEFAULT.hud;
    for card in [card, card.with_more_contrast()] {
        tessera_ui_test_support::conformance::hud::assert_hud_notice_contrast(card, |spec| {
            spec.resolve(true)
        });
    }
}

#[test]
fn page_notice_looks_and_values() {
    use tessera_ui::toolkit::{component::Level, names::Color};
    let localizer = Localizer::with_locale("en");
    let store = MirrorStore::new();
    let mut realizer = Realizer::new(IcedFactory::new(store.clone()));
    tessera_ui_test_support::conformance::assert_page_notices(
        &DrawnValues::DEFAULT,
        0,
        0,
        |tree, level| {
            view::draw(
                &mut realizer,
                tree,
                &IcedTable,
                Viewport {
                    size: Size {
                        width: 900,
                        height: 800,
                    },
                    compact: false,
                },
                Direction::Ltr,
                &DrawnValues::DEFAULT,
                &localizer,
                |_, width| Size { width, height: 24 },
            )
            .expect("notice");
            let id = &tree.root().id;
            let (mark, ink, name) = view::notice_parts(&store, id);
            let expected = match level {
                Level::Info => ("ℹ", Color::Accent),
                Level::Warning => ("⚠", Color::Warning),
                Level::Failure => ("!", Color::Danger),
                Level::Success => ("✓", Color::Success),
            };
            assert_eq!((mark.as_str(), ink), expected);
            assert_eq!(store.len(), tree.nodes().count());
            (id.clone(), name)
        },
    );
}
