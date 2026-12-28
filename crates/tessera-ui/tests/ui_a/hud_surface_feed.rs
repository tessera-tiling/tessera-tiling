// SPDX-License-Identifier: GPL-3.0-or-later
//! The seam between the notification path and a HUD surface: the surface is
//! handed the tree of the notice, with its texts still `TextRef`s, and resolves
//! them with its own `Localizer`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;
use tessera_ui::toolkit::component::Level;

use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudNotice, HudPlacement, HudSurface, texts};
use tessera_ui::notification::{HudNotificationStrategy, NotificationStrategy};
use tessera_ui::toolkit::component::Tree;

/// A surface that keeps every tree it is shown.
struct Spy(Rc<RefCell<Vec<Tree>>>);

impl HudSurface for Spy {
    fn place_within(&self, _area: tessera_core::geometry::Rect) {}
    fn show(&self, tree: &Tree) {
        self.0.borrow_mut().push(tree.clone());
    }
    fn destroy(&self) {}
    fn set_timeout(&self, _timeout: Duration) {}
    fn placement(&self) -> HudPlacement {
        HudPlacement::Surface
    }
}

fn deliver(notice: &HudNotice) -> Vec<Tree> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let hud = Hud::from_surface(Box::new(Spy(Rc::clone(&seen))));
    let strategy = HudNotificationStrategy::new(Rc::new(RefCell::new(Some(hud))), || {
        tessera_core::geometry::Rect::new(0, 0, 1000, 800)
    });
    strategy
        .try_deliver("Tessera", notice)
        .expect("the HUD is up");
    seen.take()
}

fn read(tree: &Tree, localizer: &Localizer) -> Vec<(String, String)> {
    texts(tree, localizer)
        .map(|(node, text)| (node.id.to_string(), text))
        .collect()
}

#[test]
fn a_layout_notice_reaches_the_surface_as_its_tree() {
    let (en, pt) = (
        Localizer::with_locale("en"),
        Localizer::with_locale("pt-BR"),
    );
    let notice = HudNotice::layout_card(LayoutId::Tall, Some("Work"), Some(2), &en);

    let shown = deliver(&notice);

    assert_eq!(
        shown,
        [Hud::tree(&notice)],
        "the surface gets the notice's tree"
    );
    let ids: Vec<_> = read(&shown[0], &en).into_iter().map(|(id, _)| id).collect();
    assert_eq!(
        ids,
        [
            "hud/hud",
            "hud/hud/preview:layout-tall",
            "hud/hud/lines/title",
            "hud/hud/lines/detail"
        ]
    );
    assert!(
        shown[0].nodes().any(|node| node.miniature.is_some()),
        "a layout draws its thumbnail"
    );
    let words = |localizer| {
        read(&shown[0], localizer)
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
    };
    assert_eq!(words(&en)[0], notice.text);
    // The language switch: the same tree, read by another localizer, says it in the other language.
    let portuguese = HudNotice::layout_card(LayoutId::Tall, Some("Work"), Some(2), &pt);
    assert_eq!(words(&pt)[0], portuguese.text);
    assert_ne!(words(&pt), words(&en));
    assert_eq!(
        Hud::tree(&portuguese),
        shown[0],
        "the language is not in the tree"
    );
}

#[test]
fn a_plain_notice_reaches_the_surface_as_a_card_without_thumbnail() {
    let en = Localizer::with_locale("en");
    let notice = HudNotice::told(Level::Info, "Saved");

    let shown = deliver(&notice);

    assert_eq!(shown, [Hud::tree(&notice)]);
    assert!(shown[0].nodes().all(|node| node.miniature.is_none()));
    assert_eq!(
        read(&shown[0], &en)[0],
        ("hud/hud".to_owned(), "Saved".to_owned())
    );
}

/// The driver shows its card on every frame, so the press has to go through it: a layer that hides
/// by itself is on the screen again one frame later.
#[test]
fn a_press_takes_the_card_away_for_good() {
    use std::cell::Cell;
    use std::sync::Arc;
    use tessera_core::geometry::Rect;
    use tessera_ui::hud::{
        HUD_CARD, HUD_TIMEOUT, HudDriver, HudInput, HudWindowLayer, NoticeAction,
    };
    use tessera_ui::toolkit::appearance::EnvironmentAppearance;
    use tessera_ui::toolkit::component::TextRef;
    use tessera_ui::toolkit::names::ColorScheme;
    use tessera_ui::tray::TrayAction;
    use tessera_ui_test_support::conformance::ManualTimers;

    struct Panel(Rc<Cell<bool>>, Arc<std::sync::Mutex<Vec<&'static str>>>);
    impl HudWindowLayer for Panel {
        fn show_at(&mut self, _: Rect) {
            self.0.set(true);
        }
        fn set_presentation(&mut self, _: f64, _: f64) {}
        fn hide(&mut self) {
            self.1.lock().unwrap().push("hide");
            self.0.set(false);
        }
        fn destroy(&mut self) {
            self.0.set(false);
        }
    }
    struct Dark;
    impl EnvironmentAppearance for Dark {
        fn color_scheme(&self) -> ColorScheme {
            ColorScheme::Dark
        }
    }

    let notice = HudNotice::told(Level::Info, "Problem").with_actions(
        NoticeAction {
            label: TextRef::verbatim("Open"),
            action: TrayAction::OpenPreferences,
        },
        None,
        &Localizer::with_locale("en"),
    );
    let (tx, rx) = std::sync::mpsc::channel();
    let input = HudInput::default();
    let order = Arc::new(std::sync::Mutex::new(Vec::new()));
    let called = Arc::clone(&order);
    input.bind(Arc::new(move |action| {
        called.lock().unwrap().push("dispatch");
        let _ = tx.send(action);
    }));
    let visible = Rc::new(Cell::new(false));
    let driver = HudDriver::new(
        Panel(Rc::clone(&visible), Arc::clone(&order)),
        HUD_CARD,
        HUD_TIMEOUT,
    );
    let press = driver.on_press(input.arm(&Hud::tree(&notice)));
    let indexed = driver.on_indexed_press(input.current());
    let timers = ManualTimers::default();
    driver.trigger(Rect::new(0, 0, 200, 80).unwrap(), &timers, &Dark);
    timers.tick();
    assert!(visible.get(), "the card is on the screen");
    indexed(4);
    assert!(visible.get(), "an invalid button does not dismiss the card");
    assert!(order.lock().unwrap().is_empty());

    indexed(0);
    assert_eq!(*order.lock().unwrap(), ["hide", "dispatch"]);
    assert!(!timers.tick(), "no frame is left");
    assert!(!visible.get(), "the pressed card stays away");
    press();
    assert_eq!(
        rx.try_iter().collect::<Vec<_>>(),
        [TrayAction::OpenPreferences]
    );

    drop(driver);
    assert_eq!(
        Rc::strong_count(&visible),
        1,
        "the press keeps no layer alive"
    );
}
