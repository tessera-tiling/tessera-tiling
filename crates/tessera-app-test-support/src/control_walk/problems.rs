// SPDX-License-Identifier: GPL-3.0-or-later
//! What the open window offers while the configuration has a problem.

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

/// The button of a problem notice leads to the page with the title of "Issues" in focus.
#[test]
fn the_button_of_a_problem_notice_opens_the_issues() {
    use tessera_app::wiring::{Input, Reply};
    use tessera_ui::preferences::window_controller::WindowCommand;
    let running = Desk::public("not-a-setting: 1", tessera_ui::Platform::Linux).set_up();
    let mut bench = Bench::open(&running, SectionId::Mouse);
    let started = bench.app.borrow_mut().handle(Input::Start).result;
    started.expect("the session starts");
    bench.clock.advance(std::time::Duration::from_secs(3));
    let told = bench.app.borrow_mut().handle(Input::Tick).feedback;
    let notice = told.iter().find(|notice| notice.unasked);
    let (button, _) = notice
        .and_then(|notice| notice.actions.clone())
        .expect("a button");
    let reply = bench
        .app
        .borrow_mut()
        .handle(Input::Tray(button.action))
        .result;
    let Ok(Reply::OpenPage(Some(section))) = reply else {
        panic!("the button opens a page, not {reply:?}");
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
    let english = tessera_i18n::Localizer::with_locale("en");
    assert_eq!(title.text.as_ref().unwrap().resolve(&english), "Issues");
}
