// SPDX-License-Identifier: GPL-3.0-or-later
//! A contributed page as the generic tree host draws it, each node under its id: the entry
//! whose text and press reach the session, the anchored buttons, a refusal said inline with
//! the text kept and the focus back in the entry, and the listener line the page follows.
//!
//! The section is registered for the whole process, so each test runs in a child of its own.

use std::sync::Arc;

use crate::support::fixtures::{OpenWindow, Probe};
use crate::support::{self, rerun};
use tessera_i18n::{Localizer, ids};
use tessera_ui::extension::SectionContribution;
use tessera_ui::preferences::McpListenerState;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_test_support::test_support::extension::{
    FAKE_CHOOSE, FAKE_SECTION, FAKE_SECTIONS, FAKE_SUBMIT, FakeSection, fake_entry_id,
    fake_folder_id, fake_listener_id, fake_page_id, fake_reason_id, fake_submit_id,
    fake_text_change, offer_fake_page,
};

const CHILD: &str = "TESSERA_QT_FAKE_SECTION_CHILD";

/// Whether this is the child run of `test`; the parent starts it and asserts it passed.
fn in_the_child(test: &str) -> bool {
    if std::env::var_os(CHILD).is_some() {
        return true;
    }
    let name = format!("{}::{test}", module_path!());
    let status = rerun::rerun_with_env(&["--exact", &name], &[(CHILD, "1".as_ref())], &[]);
    assert!(status.success(), "{name} failed in its child run: {status}");
    false
}

fn page() -> NodeId {
    fake_page_id(
        &NodeId::root(Surface::Preferences)
            .child("window")
            .child("content"),
    )
}

/// The object name of the node `at` names on the fake page.
fn node(at: impl Fn(&NodeId) -> NodeId) -> String {
    at(&page()).to_string()
}

/// Whether the window draws the node `object` now; a node the tree leaves out is not drawn.
fn drawn(open: &OpenWindow, object: &str) -> bool {
    open.root.text_of(object, "visible").as_deref() == Some("true")
}

fn sections() -> Vec<Arc<dyn SectionContribution>> {
    tessera_ui::register_sections(&FAKE_SECTIONS).expect("the child registers the section once");
    vec![Arc::new(FakeSection)]
}

/// The window built by `builder`, shown on the fake page.
fn shown(open: OpenWindow) -> OpenWindow {
    open.show(FAKE_SECTION);
    assert!(
        support::until(|| open
            .panel()
            .is_some_and(|panel| panel.contains("SettingsPanel"))),
        "the fake page never loaded"
    );
    assert!(
        support::until(|| drawn(&open, &node(fake_entry_id))),
        "the fake page never drew its entry"
    );
    open
}

crate::support::qt_tests! {
    /// The desktop style of KDE draws an icon through KDE's own loader. For a name that no theme
    /// has, it takes the application icon, whose name is the beginning of it: a filled square.
    fn the_row_of_a_contributed_section_draws_its_icon_in_the_style_of_kde() {
        const STYLE: &str = "QT_QUICK_CONTROLS_STYLE";
        const KDE: &str = "org.kde.desktop";
        let test = "the_row_of_a_contributed_section_draws_its_icon_in_the_style_of_kde";
        if std::env::var_os(CHILD).is_none() {
            let name = format!("{}::{test}", module_path!());
            let envs = [(CHILD, "1".as_ref()), (STYLE, KDE.as_ref())];
            let status = rerun::rerun_with_env(&["--exact", &name], &envs, &[]);
            assert!(status.success(), "{name} failed in its child run: {status}");
            return;
        }
        let open = shown(OpenWindow::builder().sections(sections()).edit(offer_fake_page).open());
        let row = open
            .app()
            .sections()
            .iter()
            .position(|section| *section == FAKE_SECTION)
            .expect("the sidebar lists the fake section");
        let icon = format!("section-{row}-icon");
        let content = format!("section-{row}-content");
        let [left, top, width, height] = open.root.item_rect(&icon).expect("the row has an icon");
        let [x, y, ..] = open.root.item_rect(&content).expect("the row has a content");
        let alpha = |at: f64| {
            open.root
                .item_pixel(&content, left - x + width * at, top - y + height * at)
                .map(|pixel| f64::from(pixel[0]) / 255.0)
                .expect("the content is drawn")
        };
        // The icon is a quarter of a disc around its upper left corner.
        assert!(alpha(0.8) < 0.01, "the lower right corner is empty: {}", alpha(0.8));
        // As strong as the secondary text, in every version of Kirigami.
        let muted = open.number(&icon, "opacity");
        assert!((0.4..0.95).contains(&muted), "the icon is weaker than the text: {muted}");
        assert!((alpha(0.3) - muted).abs() < 0.01, "the disc is muted: {}", alpha(0.3));
    }

    fn pro_pages_follow_without_moving_the_open_page() {
        use tessera_ui::preferences::navigation::SectionId;
        use tessera_ui::preferences::window_controller::WindowInput;
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
        if !in_the_child("pro_pages_follow_without_moving_the_open_page") {
            return;
        }
        let open = OpenWindow::builder().sections(register()).edit(|model| {
            update(model, false);
        }).open();
        let activate = update(&mut open.held.borrow_mut(), false)[0].0;
        let app = open.app();
        assert!(open.root.set_text("preferences", "compactWidth", "2000"));
        support::settle();
        let choose = |index: usize| {
            let page = app.sections()[index];
            let title = page.title(&Localizer::with_locale("en"));
            assert!(open.root.activate("section-choice", i32::try_from(index).unwrap()));
            assert!(support::until(|| {
                app.controller().shown() == page && open.text("page-title", "text") == title
            }));
        };
        for page in [activate, SectionId::Layouts, SectionId::Spacing, SectionId::Mouse, SectionId::About] {
            for active in [true, false] {
                choose(app.sections().iter().position(|id| *id == page).unwrap());
                let title = open.text("page-title", "text");
                assert_eq!(app.controller().shown(), page);
                let expected = update(&mut open.held.borrow_mut(), active);
                app.post(WindowInput::ModelChanged);
                support::settle();
                let order = app.sections();
                for (id, offered) in expected {
                    assert_eq!(order.contains(&id), offered);
                }
                assert_eq!(open.text("page-title", "text"), title);
                assert_eq!(open.text("section-choice", "count"), order.len().to_string());
                let index = order.iter().position(|id| *id == page).unwrap();
                assert_eq!(open.text("section-choice", "currentIndex"), index.to_string());
                for (index, id) in order.iter().enumerate() {
                    choose(index);
                    assert_eq!(app.controller().shown(), *id);
                    assert_eq!(open.text("page-title", "text"), id.title(&Localizer::with_locale("en")));
                }
            }
        }
    }

    fn pro_pages_follow_the_license_in_an_open_window() {
        use tessera_ui::preferences::window_controller::WindowInput;
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
        if !in_the_child("pro_pages_follow_the_license_in_an_open_window") {
            return;
        }
        let words = Localizer::with_locale("en");
        let open = OpenWindow::builder().sections(register()).edit(|model| {
            update(model, false);
        }).open();
        let pages = update(&mut open.held.borrow_mut(), false);
        let activate = pages[0].0;
        let sync = pages[1].0;
        let query = sync.title(&words);
        let app = open.app();
        app.post(WindowInput::SectionPicked(activate));
        support::settle();
        let base = open.text("sections", "count").parse::<usize>().unwrap();
        for active in [true, false] {
            assert!(open.root.set_text("search", "text", &query));
            support::settle();
            let expected = update(&mut open.held.borrow_mut(), active);
            app.post(WindowInput::ModelChanged);
            support::settle();
            let count = base + expected.iter().skip(1).filter(|(_, visible)| *visible).count();
            assert_eq!(open.text("sections", "count"), count.to_string());
            assert_eq!(open.text("section-choice", "count"), count.to_string());
            assert_eq!(open.text("page-title", "text"), activate.title(&words));
            let hits = open.text("search-results", "count").parse::<usize>().unwrap();
            assert_eq!((0..hits).any(|i| open.root.text_of(
                &format!("search-result-{i}-section"), "text"
            ).as_ref() == Some(&query)), active);
            assert!(open.root.set_text("search", "text", ""));
            let shown = if active { sync } else { activate };
            let index = app.sections().iter().position(|id| *id == shown).unwrap();
            assert_eq!(open.text(&format!("section-{index}-title"), "text"), shown.title(&words));
            assert!(open.root.set_text("preferences", "compactWidth", "2000"));
            support::settle();
            assert!(open.root.activate("section-choice", i32::try_from(index).unwrap()));
            support::settle();
            assert_eq!(open.text("section-choice", "currentText"), shown.title(&words));
            assert_eq!(open.text("page-title", "text"), shown.title(&words));
            assert!(open.root.set_text("preferences", "compactWidth", "1"));
            support::settle();
        }
    }

    fn only_the_agents_row_is_selected() {
        use tessera_ui_test_support::conformance::assert_only_selected;
        use tessera_ui_test_support::test_support::extension::navigation_fixture::{register, update};
        if !in_the_child("only_the_agents_row_is_selected") {
            return;
        }
        let open = OpenWindow::builder().sections(register()).edit(|model| {
            update(model, true);
        }).open();
        let app = open.app();
        let pages = app.sections();
        let agents = *pages.iter().find(|id| id.id() == "agents").expect("agents");
        open.show(agents);
        support::settle();
        assert_only_selected(agents, pages.iter().enumerate().map(|(index, id)| {
            let selected = open.root.accessible_selected(&format!("section-{index}")).expect("sidebar item");
            (*id, selected)
        }));
    }

    fn a_contributed_page_draws_its_entry_and_buttons_under_a_head_in_its_words() {
        if !in_the_child("a_contributed_page_draws_its_entry_and_buttons_under_a_head_in_its_words") {
            return;
        }
        let sections = sections();
        for locale in ["en", "pt-BR"] {
            let localizer = Localizer::with_locale(locale);
            let open = shown(OpenWindow::builder().locale(locale).sections(sections.clone()).edit(offer_fake_page).open());
            assert_eq!(
                open.text("page-title", "text"),
                localizer.text(ids::UI_TAB_APPLICATION),
                "{locale}"
            );
            assert_eq!(open.text(&node(fake_submit_id), "text"), FAKE_SUBMIT, "{locale}");
            assert_eq!(open.text(&node(fake_folder_id), "text"), FAKE_CHOOSE, "{locale}");
            use tessera_ui_test_support::test_support::extension::{check_connection_sheet, CARDS, CONNECT, DONE};
            use tessera_ui::preferences::pages::dialogs::sheet_id;
            let sheet=sheet_id(&page(),"guide");
            check_connection_sheet(|text|{
                let id=if text==CONNECT {page().child("connect")}else{sheet.child("done")};
                open.click(&id.to_string(),text);
                assert!(support::until(||drawn(&open,&sheet.child("done").to_string())==(text==CONNECT)));
            },|text|{
                let id=if text==DONE{sheet.child("done")}else{sheet.keyed("card",CARDS.iter().position(|t|*t==text).unwrap().to_string())}.to_string();
                drawn(&open,&id) && open.text(&id,"text")==text
            });
            assert!(support::until(|| open.text(&page().child("connect").to_string(),"activeFocus") == "true"));
            assert_eq!(open.text(&node(fake_entry_id),"text"), CARDS[0]);
            assert!(!drawn(&open, &node(fake_reason_id)), "{locale}");
        }
    }

    /// Qt clears the mark of a checkable button on a press. The page takes no press on the entry
    /// that is already chosen, so the mark must come back from the tree.
    fn a_press_on_the_chosen_level_or_card_leaves_the_mark() {
        if !in_the_child("a_press_on_the_chosen_level_or_card_leaves_the_mark") {
            return;
        }
        let open = shown(OpenWindow::builder().sections(sections()).edit(offer_fake_page).open());
        let level = |key: &str| page().child("panel").child("levels").keyed("level", key).to_string();
        let sheet = tessera_ui::preferences::pages::dialogs::sheet_id(
            &page(),
            "guide",
        );
        let card = |rank: &str| sheet.keyed("card", rank).to_string();
        let check = |chosen: String, other: String, selects_other: bool| {
            for (name, moves) in [(&chosen, false), (&other, selects_other)] {
                assert!(open.root.emit(name, "toggle"), "{name}");
                open.click(name, "press an entry");
                support::settle();
                assert_eq!(open.text(&chosen, "checked"), (!moves).to_string(), "after {name}");
                assert_eq!(open.text(&other, "checked"), moves.to_string(), "after {name}");
            }
        };
        check(level("selected"), level("other"), true);
        open.click(&page().child("connect").to_string(), "open the sheet");
        assert!(support::until(|| drawn(&open, &card("0"))));
        check(card("0"), card("1"), false);
    }

    /// The outline stands out from the page in the accent of the theme and in a free one, and the
    /// ring of the keyboard shows inside it.
    fn the_chosen_level_shows_its_outline_and_its_focus_ring() {
        use crate::support::fixtures::{KEY_TAB, PinnedAccent, PinnedScheme};
        use tessera_ui::accent::parse_hex_rgb;
        use tessera_ui::wcag::contrast_ratio;
        use tessera_ui_qt::platform::bridge::{Announcement, announce};
        if !in_the_child("the_chosen_level_shows_its_outline_and_its_focus_ring") {
            return;
        }
        let sections = sections();
        let _accent = PinnedAccent::new((0x3d, 0xae, 0xe9));
        for dark in [false, true] {
            let _scheme = PinnedScheme::new(dark);
            let open = shown(OpenWindow::builder().sections(sections.clone()).edit(offer_fake_page).open());
            let level = |key: &str| page().child("panel").child("levels").keyed("level", key).to_string();
            let chosen = level("selected");
            let [outline, ring] = ["outline", "ring"].map(|part| format!("{chosen}-{part}"));
            assert!(!drawn(&open, &ring), "the ring shows without the keyboard");
            let reached = (0..80).any(|_| {
                let _ = open.root.press_key("", KEY_TAB, 0, "");
                support::settle();
                open.text(&chosen, "visualFocus") == "true"
            });
            assert!(reached, "Tab never reaches the chosen level");
            let [start, line] = [(&ring, "x"), (&outline, "border.width")].map(|(part, name)| open.text(part, name).parse::<f64>().unwrap());
            assert!(start >= line.ceil(), "the ring at {start} shares a pixel with the outline of {line}");
            let (r, g, b) = tessera_ui_qt::platform::shim::window_background();
            for free in [None, Some([0x3d, 0xae, 0xe9]), Some([0xff, 0xff, 0x00])] {
                announce(Announcement::FreeAccent(free));
                support::settle();
                let ink = |part: &str| parse_hex_rgb(&open.text(part, "border.color")).expect("opaque RGB");
                let (edge, mark) = (ink(&outline), ink(&ring));
                let ratio = contrast_ratio(edge.map(f64::from), [r, g, b].map(f64::from));
                assert!(ratio >= 3.0, "{free:?}, dark={dark}: the outline has {ratio}:1");
                assert_ne!(edge, mark, "{free:?}, dark={dark}");
                assert_eq!(open.root.items_painting(&outline, edge), Some(1), "{free:?}, dark={dark}: no outline");
                assert_eq!(open.root.items_painting(&ring, mark), Some(1), "{free:?}, dark={dark}: no ring");
            }
            announce(Announcement::FreeAccent(None));
            assert!(!drawn(&open, &format!("{}-outline", level("other"))));
        }
    }

    fn a_search_answer_focuses_a_button_of_the_page_itself() {
        if !in_the_child("a_search_answer_focuses_a_button_of_the_page_itself") {
            return;
        }
        let open = shown(OpenWindow::builder().sections(sections()).edit(offer_fake_page).open());
        let connect = page().child("connect").to_string();
        assert_ne!(open.root.text_of(&connect, "activeFocus").as_deref(), Some("true"));
        let section = i32::try_from(open.page_of(FAKE_SECTION)).unwrap();
        assert!(open.root.invoke_text("selectSection", "fake.connect", section));
        assert!(
            support::until(|| open.root.text_of(&connect, "activeFocus").as_deref() == Some("true")),
            "the button takes the focus"
        );
    }

    fn a_typed_text_and_the_press_reach_the_session() {
        if !in_the_child("a_typed_text_and_the_press_reach_the_session") {
            return;
        }
        let open = shown(OpenWindow::builder().sections(sections()).edit(offer_fake_page).open());
        assert!(open.root.set_text(&node(fake_entry_id), "text", "draft"));
        assert!(open.root.emit(&node(fake_entry_id), "textEdited"));
        support::settle();
        open.click(&node(fake_submit_id), "the fake page has its Apply button");
        assert!(
            support::until(|| open.sent().contains(&fake_text_change("draft"))),
            "the text reaches the session: {:?}",
            open.sent()
        );
    }

    fn a_refused_text_is_said_inline_and_the_entry_keeps_it() {
        if !in_the_child("a_refused_text_is_said_inline_and_the_entry_keeps_it") {
            return;
        }
        let open = shown(
            OpenWindow::builder()
                .refuse(Some("The text was refused."))
                .sections(sections()).edit(offer_fake_page)
                .open(),
        );
        open.root.set_text(&node(fake_entry_id), "text", "bogus");
        open.root.emit(&node(fake_entry_id), "textEdited");
        support::settle();
        open.click(&node(fake_submit_id), "apply a typed text");
        assert!(
            support::until(|| drawn(&open, &node(fake_reason_id))
                && open.text(&node(fake_reason_id), "text") == "The text was refused."),
            "the refused text never said why inline"
        );
        assert_eq!(open.text(&node(fake_entry_id), "text"), "bogus");
    }

    fn a_refused_text_returns_the_focus_to_the_entry_and_is_heard() {
        if !in_the_child("a_refused_text_returns_the_focus_to_the_entry_and_is_heard") {
            return;
        }
        let open = shown(
            OpenWindow::builder()
                .refuse(Some("The text was refused."))
                .sections(sections()).edit(offer_fake_page)
                .open(),
        );
        open.root.set_text(&node(fake_entry_id), "text", "bogus");
        open.root.emit(&node(fake_entry_id), "textEdited");
        support::settle();
        let before = open.app().heard().seq;
        open.click(&node(fake_submit_id), "apply a typed text");
        let entry = node(fake_entry_id);
        assert!(
            support::until(|| open.app().heard().focus == entry),
            "the focus never returned to the entry: {:?}",
            open.app().heard()
        );
        assert!(open.app().heard().seq > before);
    }

    fn an_accepted_text_leaves_no_refusal() {
        if !in_the_child("an_accepted_text_leaves_no_refusal") {
            return;
        }
        let open = shown(OpenWindow::builder().sections(sections()).edit(offer_fake_page).open());
        open.root.set_text(&node(fake_entry_id), "text", "fine");
        open.root.emit(&node(fake_entry_id), "textEdited");
        support::settle();
        open.click(&node(fake_submit_id), "apply a typed text");
        assert!(support::until(|| open.sent().contains(&fake_text_change("fine"))));
        support::settle();
        assert!(!drawn(&open, &node(fake_reason_id)));
        assert_eq!(open.text(&node(fake_entry_id), "text"), "fine");
    }

    fn the_listener_line_follows_the_session_while_the_page_is_shown() {
        if !in_the_child("the_listener_line_follows_the_session_while_the_page_is_shown") {
            return;
        }
        let running = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let read = Arc::clone(&running);
        let open = shown(
            OpenWindow::builder()
                .live(move |model| {
                    if read.load(std::sync::atomic::Ordering::SeqCst) {
                        model.general.mcp_listener = McpListenerState::Running;
                    }
                })
                .sections(sections()).edit(offer_fake_page)
                .open(),
        );
        assert!(!drawn(&open, &node(fake_listener_id)));
        running.store(true, std::sync::atomic::Ordering::SeqCst);
        assert!(
            support::until(|| drawn(&open, &node(fake_listener_id))),
            "the page never followed the running listener"
        );
    }

    fn tab_walk() {
        use crate::support::fixtures::{KEY_BACKTAB, KEY_TAB, SHIFT};
        if !in_the_child("tab_walk") {
            return;
        }
        let open = OpenWindow::builder().sections(sections()).open();
        let model = open.held.borrow().clone();
        for &section in tessera_ui::SectionId::all() {
            if !section.offered(&model) {
                continue;
            }
            open.show(section);
            assert!(open.root.tab_focus(true).1, "{section:?}: focus navigation");
            for (key, modifiers) in [(KEY_TAB, 0), (KEY_BACKTAB, SHIFT)] {
                let mut seen = std::collections::HashSet::new();
                let mut entered = false;
                loop {
                    let _ = open.root.press_key("", key, modifiers, "");
                    support::settle();
                    let (id, navigation, page) = open.root.tab_focus(false);
                    assert_ne!(id, 0, "{section:?} lost focus");
                    if navigation {
                        assert!(entered, "{section:?} key={key} skipped page");
                        eprintln!("{section:?} key={key} presses={}", seen.len() + 1);
                        break;
                    }
                    entered |= page;
                    assert!(seen.insert(id), "{section:?} key={key} repeated item {id}");
                }
            }
        }
    }
}
