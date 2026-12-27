// SPDX-License-Identifier: GPL-3.0-or-later
use super::fixture::*;
use crate::support;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_board_is_named_without_a_visible_label() {
    // No caption is shown above the cards; the
    // board keeps its accessible name.
    gtk4::test_synced(|| {
        let (window, _) = present("board-name", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let en = Localizer::with_locale("en");
        let name = en.text("ui-areas-area");

        // The anchor sits on the list of cards the search focuses; the name is the group's, the
        // box around it.
        let list = support::named::<gtk4::FlowBox>(root, "session.board");
        let board = list.parent().expect("the list of cards sits in the board");
        assert!(
            support::accessible_label_is(&board, &name),
            "the board is named by a Label property"
        );
        assert!(
            !texts(root).contains(&name),
            "no visible caption above the cards"
        );
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_area_is_a_card_with_its_layout_and_window_count() {
    gtk4::test_synced(|| {
        let (window, _) = present("cards", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();

        assert_eq!(board_cards(root).len(), 3, "one card per area, no more");
        for (area, tiled, floating) in [(0, 2, 0), (1, 0, 1), (2, 0, 0)] {
            let card = card(root, area);
            assert!(
                support::accessible_label_is(
                    &card,
                    &card_label(&format!("Workspace {}", area + 1), tiled, floating)
                ),
                "card {area} is named after its area, windows and layout"
            );
            assert!(
                find_by::<gtk4::DropDown>(&card, |_| true).is_some(),
                "card {area} holds its layout choice"
            );
        }
        assert!(card(root, 0).has_css_class("tessera-area-current"));

        // The card the session is on lists its windows; pressing another swaps the list.
        let lists = |app: &str| {
            texts(&support::named::<gtk4::Widget>(root, "session.windows"))
                .iter()
                .any(|text| text.starts_with(app))
        };
        assert!(lists("Firefox") && lists("Docs"));
        assert!(!lists("Calc"));
        press_card(&card(root, 1));
        assert!(lists("Calc"));
        assert!(!lists("Firefox"));

        press_card(&card(root, 2));
        assert!(
            texts(&support::named::<gtk4::Widget>(root, "session.windows"))
                .iter()
                .any(|text| text.contains("No windows here")),
            "an area with no window says so"
        );

        // The search narrows by application or title.
        press_card(&card(root, 0));
        let search = support::named::<gtk4::Entry>(root, "session.window-search");
        search.set_text("inbox");
        press_card(&card(root, 0));
        assert!(lists("Mail"));
        assert!(!lists("Firefox"));
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_card_tells_arranged_from_floating_and_the_list_has_a_heading_and_an_empty_state() {
    gtk4::test_synced(|| {
        let (window, _) = present("card-lines", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let en = Localizer::with_locale("en");

        let first = texts(&card(root, 0));
        assert!(
            first.iter().any(|text| text.contains("2 windows")),
            "the card counts its windows: {first:?}"
        );
        let second = texts(&card(root, 1));
        assert!(
            second.iter().any(|text| text.contains("1 floating")),
            "the card counts its floating windows: {second:?}"
        );
        assert!(
            texts(root).contains(&"Windows in Workspace 1".to_owned()),
            "the list is headed by the card it shows"
        );

        press_card(&card(root, 2));
        assert!(texts(root).contains(&"Windows in Workspace 3".to_owned()));
        let shown = texts(root);
        for text in [
            en.text("ui-areas-empty-area"),
            en.text("ui-areas-empty-hint"),
        ] {
            assert!(shown.contains(&text), "an empty area says {text:?}");
        }

        press_card(&card(root, 0));
        support::named::<gtk4::Entry>(root, "session.window-search").set_text("nothing like it");
        let shown = texts(root);
        for text in [
            en.text("ui-areas-empty-search"),
            en.text("ui-areas-empty-search-hint"),
        ] {
            assert!(
                shown.contains(&text),
                "a search that finds nothing says {text:?}"
            );
        }
        window.close();
    });
}

/// How many cards the core's board rule puts on a line of the page `board` sits on.
fn columns_the_core_declares(board: &gtk4::FlowBox) -> usize {
    let page = board
        .ancestor(gtk4::ScrolledWindow::static_type())
        .expect("the board is on a scrolled page");
    let cards: Vec<_> = (0..)
        .map_while(|index| board.child_at_index(index))
        .collect();
    let width = u32::try_from(page.width()).expect("the page has a width");
    board_layout(
        WindowSpec::PREFERENCES.viewport(Size { width, height: 0 }),
        cards.len(),
    )
    .columns
}

/// How many cards share the first line of `board`.
fn first_line(board: &gtk4::FlowBox) -> usize {
    let y = |index: i32| {
        board
            .child_at_index(index)
            .expect("a card")
            .compute_bounds(board)
            .expect("the card has bounds")
            .y()
    };
    (0..)
        .map_while(|index| board.child_at_index(index).map(|_| index))
        .take_while(|index| (y(*index) - y(0)).abs() < 1.0)
        .count()
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn two_area_cards_share_a_line_at_400_px() {
    // The grid puts two cards on a line at 430 px. The cards on the first line are
    // the columns the core's rule gives the page, wide and narrow.
    gtk4::test_synced(|| {
        let (window, _) = present("two-columns-wide", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let board = support::named::<gtk4::FlowBox>(root, "session.board");
        let holds_the_core_columns = |board: &gtk4::FlowBox, what: &str, expected: usize| {
            support::settle_until(what, || {
                columns_the_core_declares(board) == expected && first_line(board) == expected
            });
        };
        holds_the_core_columns(&board, "the wide page holds three cards a line", 3);
        window.close();

        gtk4::init().expect("GTK display");
        let app = support::application(
            "app.tesseratiling.test.preferences_areas_page.two-columns-narrow",
        );
        let narrow = tessera_ui_gtk_toolkit::present_preferences_with_services(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &tessera_ui_gtk_toolkit::PreferencesServices::new(Rc::new(model), Rc::new(|_| Ok(())))
                .with_open_windows(Rc::new(windows)),
        );
        narrow.set_visible(false);
        tessera_ui_gtk_toolkit::preferences::hold_width(&narrow, 400);
        narrow.present();
        support::settle();
        // `window.width()` leaves out the client-side shadow, so a window held at 400 reads
        // 390: any width up to 400 is the width the test names.
        assert!(
            support::wait_until(|| narrow.width() > 0 && narrow.width() <= 400),
            "the window is at 400 px (width={}, min_width={})",
            narrow.width(),
            narrow.preferred_size().0.width()
        );
        let board = support::named::<gtk4::FlowBox>(narrow.upcast_ref(), "session.board");
        holds_the_core_columns(&board, "the first two cards share a line at 400 px", 2);
        let third = board.child_at_index(2).expect("a third card");
        let first = board.child_at_index(0).expect("a first card");
        assert!(
            third.compute_bounds(&board).expect("bounds").y()
                > first.compute_bounds(&board).expect("bounds").y() + 1.0,
            "the third card goes on the line below"
        );
        narrow.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_area_card_holds_its_layout_choice_and_the_here_pill() {
    // One card holds the thumbnail, the name with the pill,
    // the counts and the layout choice.
    gtk4::test_synced(|| {
        let (window, _) = present("card-shape", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let here = Localizer::with_locale("en").text("ui-areas-here");

        let first = card(root, 0);
        assert!(first.has_css_class("tessera-drawn-card"));
        assert_eq!(first.accessible_role(), gtk4::AccessibleRole::ToggleButton);
        assert!(first.is_focusable(), "a card takes the focus");
        assert!(
            find_by::<gtk4::DrawingArea>(&first, |_| true).is_some(),
            "the card draws its thumbnail"
        );
        assert!(find_by::<gtk4::DropDown>(&first, |_| true).is_some());
        assert!(
            label_showing(&first, &here).is_some(),
            "the session's card has the pill"
        );
        assert!(
            label_showing(&card(root, 1), &here).is_none(),
            "only the card of the area the session is on has the pill"
        );
        assert!(first.has_css_class("tessera-area-current"));

        press_card(&card(root, 1));
        assert!(card(root, 1).has_css_class("tessera-area-current"));
        assert!(
            !card(root, 0).has_css_class("tessera-area-current"),
            "the mark follows the card the list shows"
        );
        window.close();
    });
}

#[test]
fn the_thumbnail_is_given_the_initial_of_each_window() {
    // A letter in each cell, the main pane first, the floating after.
    use tessera_ui::preferences::AreaInitials;
    use tessera_ui::preview::{CellKind, thumbnail_cells};
    use tessera_ui::toolkit::drawn::DrawnValues;

    let initials = AreaInitials {
        tiled: vec!["F".into(), "M".into()],
        floating: vec!["C".into()],
    };
    let cells = thumbnail_cells(
        tessera_core::layout::LayoutId::Tall,
        &initials,
        &DrawnValues::DEFAULT,
    );
    let drawn: Vec<(&str, CellKind)> = cells
        .iter()
        .map(|cell| (cell.letter.as_str(), cell.kind))
        .collect();
    assert_eq!(
        drawn,
        [
            ("F", CellKind::Main),
            ("M", CellKind::Tiled),
            ("C", CellKind::Floating)
        ]
    );
    assert!(
        thumbnail_cells(
            tessera_core::layout::LayoutId::Tall,
            &AreaInitials::default(),
            &DrawnValues::DEFAULT
        )
        .is_empty(),
        "an empty area draws no cell"
    );
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_card_shows_its_layout_and_changing_it_is_a_change() {
    gtk4::test_synced(|| {
        let (window, changes) = present("card-layout", windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let layout =
            find_by::<gtk4::DropDown>(&card(root, 1), |_| true).expect("the layout choice");
        let first_layout = layout.selected();

        press_card(&card(root, 1));
        support::settle();
        assert!(
            changes.borrow().is_empty(),
            "choosing which card the list shows changes nothing in the session"
        );

        layout.set_selected(first_layout + 1);
        support::settle_until("the layout of the second area is requested", || {
            changes.borrow().iter().any(|change| {
                matches!(
                    change,
                    PreferencesChange::SetWorkspaceLayout { workspace: 1, .. }
                )
            })
        });
        support::settle_layout();
        assert!(matches!(
            changes.borrow().as_slice(),
            [PreferencesChange::SetWorkspaceLayout { workspace: 1, .. }]
        ));
        window.close();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_layout_that_could_not_be_saved_reports_its_own_message_and_stays_chosen() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display");
        let app = support::application("app.tesseratiling.test.preferences_areas_page.not-saved");
        let window = tessera_ui_gtk_toolkit::present_preferences_with_services(
            &app,
            &tessera_ui_gtk_toolkit::preferences::PlainLook,
            &tessera_ui_gtk_toolkit::PreferencesServices::new(
                Rc::new(model),
                Rc::new(|change| match change {
                    PreferencesChange::SetWorkspaceLayout { .. } => Err(ChangeFailure::NotSaved {
                        message: "X".to_owned(),
                        detail: "disk full".to_owned(),
                    }),
                    _ => Ok(()),
                }),
            )
            .with_open_windows(Rc::new(windows)),
        );
        window.present();
        support::settle();
        let root = window.upcast_ref::<gtk4::Widget>();
        let layout =
            find_by::<gtk4::DropDown>(&card(root, 0), |_| true).expect("the layout choice");
        let before = layout.selected();

        layout.set_selected(before + 1);
        support::settle();

        // The band the core declares says the message first and what it means after it.
        assert!(
            texts(root)
                .iter()
                .any(|text| text.lines().next() == Some("X")),
            "the failure reports its own message: {:?}",
            texts(root)
        );
        // The page keeps a value the session could not write, for "Save again".
        assert_eq!(layout.selected(), before + 1);
        window.close();
    });
}

/// A cycle of two and an area on a layout outside it.
fn cycle_model() -> PreferencesModel {
    use tessera_core::layout::LayoutId;
    let mut model = model();
    model.layouts.active_cycle = vec![LayoutId::Tall, LayoutId::Wide];
    model.workspace_layout_rows[1].layout = LayoutId::Grid;
    model
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_card_combo_offers_the_cycle_plus_the_layout_in_use() {
    use tessera_core::layout::LayoutId;
    gtk4::test_synced(|| {
        let (window, changes) = present_with("card-combo", cycle_model, windows(), &[]);
        let root = window.upcast_ref::<gtk4::Widget>();
        let english = Localizer::with_locale("en");
        let names = |ids: &[LayoutId]| -> Vec<String> {
            ids.iter()
                .map(|id| tessera_ui::preferences::layout_label(*id, &english))
                .collect()
        };
        let combo = |area: usize| {
            find_by::<gtk4::DropDown>(&card(root, area), |_| true).expect("the layout choice")
        };

        // On a layout of the cycle: the cycle, the layout in use selected.
        assert_eq!(entries(&combo(0)), names(&[LayoutId::Tall, LayoutId::Wide]));
        assert_eq!(combo(0).selected(), 0);

        // Outside the cycle: the cycle, then that layout, selected. Not the 18 layouts.
        assert_eq!(
            entries(&combo(1)),
            names(&[LayoutId::Tall, LayoutId::Wide, LayoutId::Grid])
        );
        assert_eq!(combo(1).selected(), 2);

        // The index maps back through the same list.
        combo(1).set_selected(0);
        support::settle();
        combo(2).set_selected(1);
        support::settle();
        let set: Vec<_> = changes
            .borrow()
            .iter()
            .filter_map(|change| match change {
                PreferencesChange::SetWorkspaceLayout { workspace, layout } => {
                    Some((*workspace, *layout))
                }
                _ => None,
            })
            .collect();
        assert_eq!(set, [(1, LayoutId::Tall), (2, LayoutId::Wide)]);
        window.close();
    });
}
