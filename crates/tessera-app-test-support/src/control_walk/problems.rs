// SPDX-License-Identifier: GPL-3.0-or-later
//! What the open window offers while the configuration has a problem.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_app::wiring::{Input, Reply};
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudInput, HudNotice, HudPlacement, HudPress, HudSurface};
use tessera_ui::preferences::pages::dialogs::confirm_button_id;
use tessera_ui::preferences::window_controller::WindowCommand;
use tessera_ui::toolkit::component::Tree;
use tessera_ui::tray::TrayAction;
use tessera_ui::{Hud, HudNotificationStrategy, NotificationStrategy as _, Platform};

use super::*;

/// While the file is broken no control writes a setting, each control that the broken file turns
/// off says why, and the report can still be copied.
#[test]
fn broken_configuration_walk() {
    let platform = tessera_ui::Platform::MacOs;
    let healthy = Desk::public("", platform);
    let broken = Desk::public("window-max-count: ]", platform);
    let mut turned_off = 0;
    for &section in SectionId::all() {
        let usable = Bench::open(&healthy.set_up(), section).enabled();
        let running = broken.set_up();
        let start = Bench::open(&running, section);
        for node in start.tree().nodes() {
            if !node.enabled {
                if usable.contains(&node.id) {
                    turned_off += 1;
                    assert!(node.disabled_reason.is_some(), "{} says no reason", node.id);
                }
                continue;
            }
            for (edit, _) in inputs(node) {
                let mut bench = Bench::open(&running, section);
                bench.sent.clear();
                bench.edit(&(node.id.clone(), edit));
                for (change, _) in bench.sent {
                    assert!(!change.writes_preference(), "{} sent {change:?}", node.id);
                }
            }
        }
    }
    assert!(turned_off > 20, "{turned_off}");

    let running = broken.set_up();
    let mut about = Bench::open(&running, SectionId::About);
    let copy = about
        .tree()
        .nodes()
        .find(|node| {
            node.anchor.as_deref() == Some(tessera_ui::preferences::pages::about::DEBUG_COPY)
        })
        .expect("the page has the button of the report")
        .clone();
    assert!(copy.enabled);
    about.asked.clear();
    about.edit(&(copy.id, Edit::Press));
    assert!(!about.asked.is_empty(), "the window copies the report");
}

/// The notice that a session on a file with an unknown setting shows after its start.
fn notice_at_start(bench: &Bench) -> HudNotice {
    let started = bench.app.borrow_mut().handle(Input::Start).result;
    started.expect("the session starts");
    bench.clock.advance(std::time::Duration::from_secs(3));
    let told = bench.app.borrow_mut().handle(Input::Tick).feedback;
    told.into_iter()
        .find(|notice| notice.unasked)
        .expect("the notice of the problem")
}

/// `action` leads to the page with the title of "Issues" in focus.
fn assert_opens_the_issues(bench: &mut Bench, action: TrayAction) {
    let reply = bench.app.borrow_mut().handle(Input::Tray(action)).result;
    let Ok(Reply::OpenPage(Some(section))) = reply else {
        panic!("the notice opens a page, not {reply:?}");
    };
    let mut commands: Vec<WindowCommand> = Vec::new();
    let page = Some(section.id().to_owned());
    bench
        .window
        .handle(WindowInput::Open { page }, &mut commands);
    assert_eq!(bench.window.shown(), SectionId::About);
    let Some(WindowCommand::Focus(issues)) = commands.last() else {
        panic!("the page takes the focus: {commands:?}");
    };
    let tree = bench.tree();
    let title = tree.get(&issues.child("heading"));
    let title = title.expect("the focused group starts with its title");
    assert_eq!(title.text.as_ref().unwrap().resolve(&english()), "Issues");
}

fn english() -> Localizer {
    Localizer::with_locale("en")
}

#[test]
fn the_button_of_a_problem_notice_opens_the_issues() {
    let running = Desk::public("not-a-setting: 1", Platform::Linux).set_up();
    let mut bench = Bench::open(&running, SectionId::Mouse);
    let (button, _) = notice_at_start(&bench).actions.expect("a button");
    assert_opens_the_issues(&mut bench, button.action);
}

/// Where the system shows no notification, the card says the same words, and a click anywhere on
/// it does what its button does.
#[test]
fn a_click_on_the_card_of_a_problem_opens_the_issues() {
    #[derive(Default)]
    struct Card {
        input: HudInput,
        shown: Rc<RefCell<Option<(Tree, HudPress)>>>,
    }
    impl HudSurface for Card {
        fn input(&self) -> Option<&HudInput> {
            Some(&self.input)
        }
        fn show(&self, tree: &Tree) {
            *self.shown.borrow_mut() = Some((tree.clone(), self.input.arm(tree)));
        }
        fn destroy(&self) {}
        fn set_timeout(&self, _: std::time::Duration) {}
        fn placement(&self) -> HudPlacement {
            HudPlacement::Surface
        }
        fn place_within(&self, _: Rect) {}
    }

    let running = Desk::public("not-a-setting: 1", Platform::Linux).set_up();
    let mut bench = Bench::open(&running, SectionId::Mouse);
    let notice = notice_at_start(&bench);
    let surface = Card::default();
    let shown = Rc::clone(&surface.shown);
    let hud = Rc::new(RefCell::new(Some(Hud::from_surface(Box::new(surface)))));
    let (pressed, presses) = std::sync::mpsc::channel();
    HudNotificationStrategy::new(hud, || Rect::new(0, 0, 1920, 1080))
        .with_callback(Arc::new(move |action| pressed.send(action).unwrap()))
        .try_deliver("Tessera", &notice)
        .expect("the card shows the notice");

    let (card, click) = shown.take().expect("the card is shown");
    let lines: Vec<String> = card
        .nodes()
        .filter(|node| node.kind == NodeKind::Info)
        .filter_map(|node| Some(node.text.as_ref()?.resolve(&english())))
        .collect();
    assert_eq!(lines.join("\n"), notice.text);
    assert!(click.activate(), "the card takes the click");
    let action = presses.try_recv().expect("the click asks for something");
    assert_opens_the_issues(&mut bench, action);
}

/// Presses the button of the open sheet that reads the file again. The running session answers
/// here: the bench alone would say yes without a read.
fn read_again(bench: &mut Bench) -> Result<(), ChangeFailure> {
    let sheet = bench.window.question().expect("the sheet is open").root();
    let button = confirm_button_id(&sheet.id);
    let mut commands: Vec<WindowCommand> = Vec::new();
    let press = WindowInput::Edit(button, Edit::Press);
    bench.window.handle(press, &mut commands);
    let asked = commands.into_iter().find_map(|command| match command {
        WindowCommand::Submit(change) => Some(change),
        _ => None,
    });
    let change = asked.expect("the button asks the session");
    assert_eq!(change, PreferencesChange::ReloadConfiguration);
    let answer = (bench.on_change)(change.clone());
    bench.input(WindowInput::ChangeAnswered(change, answer.clone()));
    answer
}

/// The reader corrects the file by hand and has it read from the sheet. A mistake on the way is
/// named on the page and keeps the row; the corrected file takes the sheet and the row away.
#[test]
fn the_sheet_reads_the_file_that_was_corrected_by_hand() {
    let running = Desk::public("not-a-setting: 1", Platform::Linux).set_up();
    let mut bench = Bench::open(&running, SectionId::About);
    let row = |bench: &Bench| {
        let page = bench.window.finished_page().expect("the page is open");
        let mut nodes = page.nodes();
        nodes
            .find(|node| node.kind == NodeKind::Button && node.id.key("row") == Some("file"))
            .map(|node| node.id.clone())
    };
    let button = row(&bench).expect("the problem has a row with a button");
    bench.edit(&(button, Edit::Press));

    std::fs::write(&running.config, "layouts: [tall").unwrap();
    let refused = read_again(&mut bench).expect_err("the file is broken");
    let said = bench.window.notices().toast().expect("the page answers");
    let said = said.text.as_ref().unwrap().resolve(&english());
    assert_eq!(said, refused.message());
    assert!(said.contains("line 1"), "{said}");
    assert!(row(&bench).is_some(), "the problem is still there");
    assert!(bench.window.question().is_some(), "the sheet stays");

    std::fs::write(&running.config, "layouts: [tall]\n").unwrap();
    read_again(&mut bench).expect("the file is correct");
    assert!(bench.window.question().is_none(), "the sheet goes");
    assert_eq!(row(&bench), None, "the row goes");
    let read = english().text("ui-problem-read");
    let page = bench.window.finished_page().unwrap();
    assert!(
        page.nodes()
            .filter_map(|node| node.text.as_ref())
            .any(|text| text.resolve(&english()) == read),
        "the page says that the file was read"
    );
}
