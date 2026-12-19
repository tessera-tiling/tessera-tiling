// SPDX-License-Identifier: GPL-3.0-or-later
use super::fixture::*;
use crate::support;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_selection_bar_shows_only_with_a_selection() {
    gtk4::test_synced(|| {
        let (window, changes) = present("selection", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let count = |text: &str| label_showing(root, text).is_some();
        assert!(!count("1 selected window"), "nothing selected, no bar");

        select(root, 1);
        assert!(count("1 selected window"));
        select(root, 2);
        assert!(count("2 selected windows"));

        // The same "Move to…" as a row's, for every selected window.
        choose(&selection_move(root), "Workspace 2");
        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)]);
        assert!(
            texts(root).contains(&"2 windows moved to Workspace 2.".to_owned()),
            "{:?}",
            texts(root)
        );
        assert!(
            !count("2 selected windows"),
            "the moved windows leave the selection"
        );

        // Clearing the selection hides the bar too.
        press_card(&card(root, 1));
        select(root, 1);
        assert!(count("1 selected window"));
        button_labelled(root, "Clear selection").emit_clicked();
        assert!(!count("1 selected window"));
        assert!(!row_select(root, "1").is_active());
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_move_stays_selected_and_is_reported() {
    gtk4::test_synced(|| {
        let (window, changes) = present("partial", windows(), &[2]);
        let root = window.upcast_ref::<gtk4::Widget>();
        select(root, 1);
        select(root, 2);
        choose(&selection_move(root), "Workspace 2");

        assert_eq!(moves(&changes), vec![(1, 1), (2, 1)]);
        assert!(
            texts(root).contains(
                &"1 window moved to Workspace 2. 1 could not be moved and stays selected."
                    .to_owned()
            ),
            "{:?}",
            texts(root)
        );
        assert!(row_select(root, "2").is_active());
        assert!(support::find_widget(root, &|w| w.widget_name() == "1").is_none());
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_session_that_cannot_list_windows_says_so() {
    gtk4::test_synced(|| {
        let (window, _) = present("unsupported", OpenWindows::Unsupported, &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let unavailable = Localizer::with_locale("en").text("ui-areas-unsupported");
        assert!(label_showing(root, &unavailable).is_some());
        assert!(
            find_named(root, "session.board").is_some(),
            "the cards stay"
        );
        assert!(
            find_named(root, "session.windows").is_some(),
            "the reason is where the list would be"
        );
        window.close();
    });
}

/// [`present`], but the session keeps the value the follow switch is set to, as the
/// application's snapshot does: the page reads it back after each change.
fn present_following(id: &str) -> (gtk4::ApplicationWindow, Changes) {
    gtk4::init().expect("GTK display");
    let app = support::application(format!(
        "app.tesseratiling.test.preferences_areas_page.{id}"
    ));
    let session = Rc::new(RefCell::new(model()));
    let changes: Changes = Rc::default();
    let sink = Rc::clone(&changes);
    let reading = Rc::clone(&session);
    let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
        &app,
        &tessera_ui_gtk_toolkit::preferences::PlainLook,
        &tessera_ui_gtk_toolkit::PreferencesServices::new(
            Rc::new(move || reading.borrow().clone()),
            Rc::new(move |change| {
                if let PreferencesChange::SetFollowSpaceThrownWindows(on) = change {
                    session.borrow_mut().general.follow_space_thrown_windows = on;
                }
                sink.borrow_mut().push(change);
                Ok(())
            }),
        )
        .with_open_windows(Rc::new(windows)),
    );
    window.present();
    support::settle();
    (window, changes)
}

pub(super) fn follows() -> PreferencesModel {
    let mut model = model();
    model.general.follow_space_thrown_windows = true;
    model
}

fn follow_unoffered() -> PreferencesModel {
    let mut model = model();
    model.general.unavailable.insert(
        tessera_ui::preferences::edit::ControlId::FollowThrown
            .id()
            .to_owned(),
        "Cannot follow".to_owned(),
    );
    model
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_follow_switch_lives_on_this_page() {
    gtk4::test_synced(|| {
        let (window, changes) = present("follow", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(support::find_present(root, "layouts.follow-space").is_none());
        let follow = support::named::<gtk4::Switch>(root, "session.follow-space");
        assert!(!follow.is_active(), "the switch shows the model's value");
        follow.set_active(true);
        assert_eq!(
            *changes.borrow(),
            [PreferencesChange::SetFollowSpaceThrownWindows(true)]
        );
        // The monitors live on the Layouts page now.
        assert!(support::find_present(root, "session.session-group").is_none());
        window.close();

        let (window, _) = present_with("follow-on", follows, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(support::named::<gtk4::Switch>(root, "session.follow-space").is_active());
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_refused_follow_puts_the_switch_back_and_asks_the_session_once() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let app =
            support::application("app.tesseratiling.test.preferences_areas_page.follow-refused");
        let changes: Changes = Rc::default();
        let sink = Rc::clone(&changes);
        let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &tessera_ui_gtk_toolkit::PreferencesServices::new(
                Rc::new(model),
                Rc::new(move |change| {
                    sink.borrow_mut().push(change);
                    Err(ChangeFailure::Rejected("refused".to_owned()))
                }),
            )
            .with_open_windows(Rc::new(windows)),
        );
        window.present();
        support::settle();
        let root = window.upcast_ref::<gtk4::Widget>();
        let follow = support::named::<gtk4::Switch>(root, "session.follow-space");

        follow.set_active(true);
        support::settle();

        // The page writes the value of the tree back to the switch, and the toolkit reports
        // that write: it is not a second change.
        assert!(
            !follow.is_active(),
            "the refused switch shows the value the session has"
        );
        assert_eq!(
            *changes.borrow(),
            [PreferencesChange::SetFollowSpaceThrownWindows(true)]
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_session_that_cannot_follow_shows_no_follow_switch() {
    gtk4::test_synced(|| {
        let (window, _) = present_with("follow-unoffered", follow_unoffered, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        assert!(support::find_present(root, "session.follow-space").is_none());
        assert!(
            !texts(root).contains(&Localizer::with_locale("en").text("ui-section-areas-on-move")),
            "a group with no switch is left out"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_follow_caption_says_what_the_switch_does_in_its_present_state() {
    gtk4::test_synced(|| {
        let (window, _changes) = present_following("follow-caption");
        let root = window.upcast_ref::<gtk4::Widget>();
        let en = Localizer::with_locale("en");
        let off = en.text("ui-tooltip-follow-space-thrown-windows");
        let on = en.text("ui-tooltip-follow-space-thrown-windows-on");
        let follow = support::named::<gtk4::Switch>(root, "session.follow-space");

        assert!(!follow.is_active());
        assert!(texts(root).contains(&off));
        assert!(!texts(root).contains(&on));

        follow.set_active(true);
        assert!(
            texts(root).contains(&on),
            "the caption describes the switch on"
        );
        assert!(!texts(root).contains(&off));

        follow.set_active(false);
        assert!(texts(root).contains(&off), "and off again");
        assert!(!texts(root).contains(&on));
        window.close();
    });
}
