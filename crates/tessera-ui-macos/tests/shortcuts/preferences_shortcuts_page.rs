// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page as the tree of `tessera-ui` declares it, realized in AppKit: the filter is a
//! segmented control (the default is "Main", and a search selects no segment), one list holds the
//! rows the filter keeps, each row is the command name and the recorder of its combination, and
//! a search hit on a row the filter drops brings the row back and focuses its recorder.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    include!("preferences_shortcuts_page_support.rs");

    /// Under the default filter "Main" the page lists the main commands in one list, and the
    /// segment "Main" is selected; "All" lists more.
    fn main_filter_lists_only_the_main_commands_in_one_list(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        assert!(
            selected(&page, &text("ui-shortcuts-filter-primary")),
            "the page opens on Main"
        );
        let shown = recorders(&page);
        assert!(!shown.is_empty(), "the Main filter shows no row");
        let list = superview(&row_of(&shown[0]));
        for recorder in &shown {
            assert_eq!(
                superview(&row_of(recorder)),
                list,
                "\"{}\" is not in the one list",
                name_of(recorder)
            );
        }
        let main_names = names(&page);
        pick(&page, &text("ui-shortcuts-filter-all"));
        let all_names = names(&page);
        assert!(
            all_names.len() > main_names.len(),
            "All lists no more than Main: {all_names:?}"
        );
        assert!(
            main_names.iter().all(|name| all_names.contains(name)),
            "a main command is missing under All"
        );
        window.close();
    }

    /// The field has its placeholder and no caption above it.
    fn the_filter_has_no_visible_caption(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let _ = page_search(&page);
        let caption = text("ui-shortcuts-filter");
        assert!(
            shown_field(&page, &caption).is_none(),
            "the filter has a visible caption"
        );
        window.close();
    }

    /// While there is text the search ignores the filter, and no segment is selected.
    fn a_search_leaves_no_chip_pressed(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let main = text("ui-shortcuts-filter-primary");
        assert!(selected(&page, &main), "the page opens on Main");
        let search = page_search(&page);
        commit(&search, "layout");
        assert!(!selected(&page, &text("ui-shortcuts-filter-all")));
        assert!(!selected(&page, &main));
        commit(&search, "");
        assert!(selected(&page, &main));
        window.close();
    }

    /// Typing in the page's search shows the clear button; pressing it empties the box, hides
    /// the clear button, and restores the Main chip.
    fn the_clear_mark_of_the_search_empties_the_query(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let search = page_search(&page);
        let clear_label = text("ui-shortcuts-filter-clear");
        let clear_button = |page: &NSView| {
            find(page, &|view| {
                !view.isHiddenOrHasHiddenAncestor()
                    && view
                        .downcast_ref::<NSButton>()
                        .is_some_and(|button| button.title().to_string() == clear_label)
            })
            .and_then(|view| view.downcast::<NSButton>().ok())
        };
        assert!(
            clear_button(&page).is_none(),
            "an empty search has no clear button"
        );
        commit(&search, "layout");
        let main = text("ui-shortcuts-filter-primary");
        assert!(!selected(&page, &main), "a text is in the search");
        let clear = clear_button(&page).expect("a non-empty search shows its clear button");
        press(&clear);
        assert_eq!(
            search.stringValue().to_string(),
            "",
            "clearing empties the box"
        );
        assert!(
            clear_button(&page).is_none(),
            "clearing hides the clear button"
        );
        assert!(selected(&page, &main), "the page confirmed the empty text");
        window.close();
    }

    /// A typed query narrows the list to the rows that match it, and emptying it brings back
    /// every row the filter keeps.
    fn a_typed_query_narrows_the_list_to_the_matching_rows(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        pick(&page, &text("ui-shortcuts-filter-all"));
        let all = names(&page);
        assert!(all.len() > 1, "the page lists rows to narrow: {all:?}");
        let search = page_search(&page);
        commit(&search, "layout");
        let shown = names(&page);
        assert!(!shown.is_empty(), "the query keeps the rows that match it");
        assert!(
            shown.len() < all.len(),
            "the query drops the rows that do not match: {shown:?}"
        );
        for name in &shown {
            assert!(all.contains(name), "\"{name}\" is no row of the page");
        }
        commit(&search, "");
        let mut back = names(&page);
        let mut expected = all.clone();
        back.sort();
        expected.sort();
        assert_eq!(back, expected, "emptying the query brings every row back");
        window.close();
    }

    /// Two commands that hold one chord: the Conflicts filter counts them and keeps just their
    /// two rows, and each row says who holds the combination.
    fn two_commands_on_one_chord_make_a_conflict_list(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts_with(mtm, model_with_one_chord_on_two_commands);
        let page = page_of(&content_of(&window));
        let colliding = colliding_rows();
        pick(
            &page,
            &text_with("ui-shortcuts-filter-conflicts", &[("count", "2")]),
        );
        assert_eq!(
            recorders(&page).len(),
            2,
            "the conflict list is the two rows of the chord"
        );
        for (command, owner) in &colliding {
            let name = colliding
                .iter()
                .find(|(other, _)| other == command)
                .map(|(_, label)| label.clone())
                .expect("the row has a label");
            assert!(
                shown_field(&page, &name).is_some(),
                "the row of \"{name}\" is not listed"
            );
            let note = text_with("ui-shortcut-collision-occupied", &[("owner", owner)]);
            assert!(
                shown_field(&page, &note).is_some(),
                "no row says who holds the chord: \"{note}\""
            );
        }
        window.close();
    }

    /// The segments show what the core's nodes say: a change in the button that carries the
    /// order and the action of a chip leaves them as they are, and a new state of the core
    /// changes them.
    fn the_segments_follow_the_core_and_not_the_hidden_buttons(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let filter = filter(&page);
        let shown = |filter: &NSSegmentedControl| -> Vec<(String, bool, bool)> {
            (0..filter.segmentCount())
                .map(|at| {
                    (
                        filter
                            .labelForSegment(at)
                            .map(|label| label.to_string())
                            .unwrap_or_default(),
                        filter.isSelectedForSegment(at),
                        filter.isEnabledForSegment(at),
                    )
                })
                .collect()
        };
        let before = shown(&filter);
        assert!(before.iter().any(|(_, on, _)| *on), "a segment is on");

        // SAFETY: the control answers the host-test hook with the buttons of its chips.
        let hidden: Retained<objc2_foundation::NSArray<NSView>> =
            unsafe { msg_send![&*filter, tesseraHiddenChips] };
        assert_eq!(hidden.len(), before.len(), "one button per segment");
        for view in &hidden {
            let button = view.downcast_ref::<NSButton>().expect("a button");
            button.setTitle(&NSString::from_str("changed"));
            button.setState(if button.state() == 0 { 1 } else { 0 });
            button.setEnabled(!button.isEnabled());
        }
        spin();
        assert_eq!(shown(&filter), before, "the buttons are not the source");

        let all = text("ui-shortcuts-filter-all");
        pick(&page, &all);
        let after = shown(&filter);
        assert_ne!(
            after, before,
            "a new state of the core changes the segments"
        );
        assert!(selected(&page, &all));
        assert!(!selected(&page, &text("ui-shortcuts-filter-primary")));
        window.close();
    }

    /// No title of a subject stands above the rows: the filter names them.
    fn the_page_has_no_group_headings(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        pick(&page, &text("ui-shortcuts-filter-all"));
        for id in [
            "ui-shortcuts-group-layouts",
            "ui-shortcuts-group-windows",
            "ui-shortcuts-group-monitors",
            "ui-shortcuts-group-session",
        ] {
            assert!(shown_field(&page, &text(id)).is_none(), "{id}");
        }
        window.close();
    }

    /// Each row is at least as tall as the table says a row is.
    fn a_row_is_at_least_the_minimum_row_height(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let least = f64::from(AppKitTable.metric(Measure::MinRowHeight));
        let shown = recorders(&page);
        assert!(!shown.is_empty(), "the Main filter shows no row");
        for recorder in shown {
            let height = row_of(&recorder).frame().size.height;
            assert!(
                height >= least,
                "\"{}\" is {height} points tall",
                name_of(&recorder)
            );
        }
        window.close();
    }

    /// The count of results is for VoiceOver alone: it is never drawn. (That it is announced
    /// is UNRUN the Shortcuts tree and state declare no announcement.)
    fn the_result_count_is_not_drawn(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        commit(&page_search(&page), "layout");
        let localizer = Localizer::with_locale("en");
        for count in 1..=60u128 {
            let counted = localizer.text_with(
                "ui-nav-search-result-count",
                &tessera_i18n::FluentArgs::from_iter([("count", count)]),
            );
            assert!(
                shown_field(&page, &counted).is_none(),
                "\"{counted}\" is drawn"
            );
        }
        window.close();
    }

    /// A row with a combination draws one cap per key and no "Disabled" tag.
    fn a_row_with_a_shortcut_draws_its_keycaps(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let off = text("ui-shortcut-disabled");
        let shown = recorders(&page);
        assert!(!shown.is_empty(), "the Main filter shows no row");
        for recorder in shown {
            let caps = caps_of(&recorder);
            assert!(!caps.is_empty(), "a row with a shortcut draws no cap");
            assert!(
                !caps.contains(&off),
                "a row with a shortcut reads \"{off}\": {caps:?}"
            );
        }
        window.close();
    }

    /// The placeholder at rest and the typed text start at the same inset from the bezel.
    fn the_search_placeholder_starts_where_typing_does(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let field = page_search(&page_of(&content_of(&window)));
        window.makeFirstResponder(None);
        spin();
        let rest = first_ink(&field);
        window.makeFirstResponder(Some(&field));
        field.setStringValue(&NSString::from_str("Ex"));
        spin();
        let typed = first_ink(&field);
        assert!(
            rest.is_finite() && rest > 0.0 && (rest - typed).abs() <= 1.5,
            "the placeholder starts at {rest} pt, the typed text at {typed} pt"
        );
        window.close();
    }

    /// The sRGB components of `color` as the dark appearance draws it: a colour that picks
    /// its value by the appearance resolves in the appearance that draws it.
    fn srgb_in_dark(color: impl Fn() -> Retained<NSColor>) -> [f64; 3] {
        let parts = Cell::new([0.0; 3]);
        // SAFETY: reading AppKit constants.
        let dark = unsafe { NSAppearanceNameDarkAqua };
        let appearance = NSAppearance::appearanceNamed(dark).expect("the dark appearance");
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            let srgb = color()
                .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                .expect("an sRGB color");
            parts.set([
                srgb.redComponent(),
                srgb.greenComponent(),
                srgb.blueComponent(),
            ]);
        }));
        parts.get()
    }

    /// The search field of the page is the height the core's table gives a search field:
    /// The system's own search field is shorter than the table's height.
    fn the_search_field_is_tall_as_the_table_says(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let field = page_search(&page_of(&content_of(&window)));
        content_of(&window).layoutSubtreeIfNeeded();
        let height = field.frame().size.height;
        let wanted = f64::from(AppKitTable.metric(Measure::SearchHeight));
        assert!(
            (height - wanted).abs() <= 0.5,
            "the search field is {height} pt tall, the table says {wanted}"
        );
        window.close();
    }

    /// The chosen segment of the filter is the fill of a card, and not the accent of the
    /// system: in the dark theme the accent is a bright blue.
    fn the_chosen_segment_is_the_card_and_not_the_accent(mtm: MainThreadMarker) {
        let app = NSApplication::sharedApplication(mtm);
        let original = app.appearance();
        // SAFETY: AppKit owns the appearance name for the life of the process.
        let dark = NSAppearance::appearanceNamed(unsafe { NSAppearanceNameDarkAqua })
            .expect("Dark Aqua is available");
        app.setAppearance(Some(&dark));
        let (_adapter, window) = open_shortcuts(mtm);
        let control = filter(&page_of(&content_of(&window)));
        assert_eq!(
            control.selectedSegment(),
            0,
            "the first segment is the chosen one"
        );
        let ink = srgb_in_dark(|| {
            control
                .selectedSegmentBezelColor()
                .expect("the chosen segment has a fill of its own")
        });
        let card = DrawnValues::for_design(Design::MacOs).card.fill.dark;
        let expected = srgb_in_dark(|| tessera_ui_macos::peers::spec_color(card));
        app.setAppearance(original.as_deref());
        assert!(
            ink.iter()
                .zip(expected)
                .all(|(got, want)| (got - want).abs() <= 0.02),
            "the chosen segment fills {ink:?}, the card of the dark theme is {expected:?}"
        );
        window.close();
    }

    /// A row with no combination draws the "Disabled" tag alone, and the tag is on the screen
    /// the main thread draws.
    fn a_row_without_a_shortcut_draws_the_disabled_tag(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts_with(mtm, model_without_shortcuts);
        let page = page_of(&content_of(&window));
        let off = text("ui-shortcut-disabled");
        let shown = recorders(&page);
        assert!(!shown.is_empty(), "the Main filter shows no row");
        for recorder in shown {
            assert_eq!(
                caps_of(&recorder),
                vec![off.clone()],
                "a row without a shortcut"
            );
            assert!(painted(&recorder) > 0, "the tag draws nothing");
        }
        window.close();
    }

    /// Pressing the recorder asks for the combination in its place: the prompt takes the caps,
    /// the recorder holds the focus, and leaving it brings the caps back.
    fn recording_shows_the_prompt_and_leaving_ends_it(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let prompt = recorder_prompt();
        let recorder = recorders(&page).remove(0);
        let before = caps_of(&recorder);
        assert_ne!(before, vec![prompt.clone()], "an idle row shows the prompt");

        press(&control(&recorder, &text("ui-shortcut-change")).expect("a Change button"));
        assert_eq!(
            caps_of(&recorder),
            vec![prompt],
            "recording shows the prompt"
        );
        assert!(painted(&recorder) > 0, "the prompt draws nothing");
        let holds_focus = window.firstResponder().is_some_and(|focus| {
            std::ptr::eq(
                &*focus as *const _ as *const u8,
                &*recorder as *const _ as *const u8,
            )
        });
        assert!(holds_focus, "the recorder holds the focus while it records");

        // Leaving the field of the sheet that takes the keys ends the recording.
        let field = sheet_recorder(&window);
        field
            .window()
            .expect("the field sits in a sheet")
            .makeFirstResponder(None);
        spin();
        assert_eq!(caps_of(&recorder), before, "leaving brings the caps back");
        window.close();
    }

    /// A search that finds nothing shows a title and a hint in one group; one that finds rows
    /// shows neither.
    fn the_empty_state_is_a_title_and_a_hint_in_one_group(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let (title, hint) = (
            text("ui-shortcuts-empty-title"),
            text("ui-shortcuts-empty-hint"),
        );
        assert!(
            shown_field(&page, &title).is_none() && shown_field(&page, &hint).is_none(),
            "the empty state shows while rows are listed"
        );
        let search = page_search(&page);
        commit(&search, "layout");
        assert!(
            shown_field(&page, &title).is_none(),
            "the empty state shows over a search that finds rows"
        );
        commit(&search, "zzzz");
        let title_field = shown_field(&page, &title).expect("the empty state has its title");
        let hint_field = shown_field(&page, &hint).expect("the empty state has its hint");
        // Each text is a note: a stack that holds its label. The two notes stand in one group.
        let group = |label: &NSView| superview(label).and_then(|note| superview(&note));
        assert_eq!(
            group(&title_field),
            group(&hint_field),
            "the hint is not in the group of the title"
        );
        commit(&search, "");
        assert!(
            shown_field(&page, &title).is_none(),
            "clearing the search leaves the empty state"
        );
        window.close();
    }

    /// The Base combinations group is one group: its chip and what it is for share it, and the
    /// help appears in the same group once the chip opens it.
    fn the_bases_group_opens_its_help_in_place(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let model = default_model();
        let (name, note, hint) = (
            text("ui-shortcuts-bases-title"),
            tessera_ui::preferences::pages::shortcuts::active_bases_summary(&model)
                .unwrap_or_else(|| text("ui-shortcuts-bases-summary")),
            text("ui-shortcuts-bases-hint"),
        );
        // The group is a fold: its disclosure arrow has no title and is named by the fold's.
        let toggle = find(&page, &|view| {
            view.downcast_ref::<NSButton>().is_some_and(|button| {
                button.title().is_empty()
                    && view
                        .accessibilityLabel()
                        .is_some_and(|label| label.to_string() == name)
            })
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .unwrap_or_else(|| panic!("the page has no \"{name}\" fold arrow"));
        let note_field = shown_field(&page, &note).expect("the group shows its note");
        // The arrow sits in the header of the fold; the fold is the column of header and body.
        let header = superview(&toggle).expect("the arrow sits in the header of a fold");
        let group = superview(&header).expect("the header sits in a fold");
        assert!(
            note_field.isDescendantOf(&group),
            "the note is outside the group"
        );
        assert!(
            shown_field(&page, &hint).is_none(),
            "the help shows before the group is opened"
        );
        press(&toggle);
        let help = shown_field(&page, &hint).expect("opening the group shows its help");
        assert!(help.isDescendantOf(&group), "the help is outside the group");
        window.close();
    }

    /// An open fold is not a chosen card: its frame stays the separator, never the accent.
    fn an_open_bases_group_keeps_the_separator_frame(mtm: MainThreadMarker) {
        let (_adapter, window) = open_shortcuts(mtm);
        let page = page_of(&content_of(&window));
        let name = text("ui-shortcuts-bases-title");
        let toggle = find(&page, &|view| {
            view.downcast_ref::<NSButton>().is_some_and(|button| {
                button.title().is_empty()
                    && view
                        .accessibilityLabel()
                        .is_some_and(|label| label.to_string() == name)
            })
        })
        .and_then(|view| view.downcast::<NSButton>().ok())
        .unwrap_or_else(|| panic!("the page has no \"{name}\" fold arrow"));
        press(&toggle);
        let mut up = superview(&toggle);
        let frame = loop {
            let view = up.expect("the fold sits in no card");
            if let Some(card) = view.downcast_ref::<objc2_app_kit::NSBox>() {
                break card.borderColor();
            }
            up = superview(&view);
        };
        assert!(
            objc2_foundation::NSObjectProtocol::isEqual(&*frame, Some(&*NSColor::separatorColor())),
            "the open fold is framed in the accent"
        );
        window.close();
    }

    type Case = (&'static str, fn(MainThreadMarker));

    fn cases() -> [Case; 19] {
        [
            (
                "the_search_placeholder_starts_where_typing_does",
                the_search_placeholder_starts_where_typing_does,
            ),
            (
                "main_filter_lists_only_the_main_commands_in_one_list",
                main_filter_lists_only_the_main_commands_in_one_list,
            ),
            (
                "the_filter_has_no_visible_caption",
                the_filter_has_no_visible_caption,
            ),
            (
                "a_search_leaves_no_chip_pressed",
                a_search_leaves_no_chip_pressed,
            ),
            (
                "the_clear_mark_of_the_search_empties_the_query",
                the_clear_mark_of_the_search_empties_the_query,
            ),
            (
                "a_typed_query_narrows_the_list_to_the_matching_rows",
                a_typed_query_narrows_the_list_to_the_matching_rows,
            ),
            (
                "two_commands_on_one_chord_make_a_conflict_list",
                two_commands_on_one_chord_make_a_conflict_list,
            ),
            (
                "the_segments_follow_the_core_and_not_the_hidden_buttons",
                the_segments_follow_the_core_and_not_the_hidden_buttons,
            ),
            (
                "the_page_has_no_group_headings",
                the_page_has_no_group_headings,
            ),
            (
                "a_row_is_at_least_the_minimum_row_height",
                a_row_is_at_least_the_minimum_row_height,
            ),
            (
                "the_result_count_is_not_drawn",
                the_result_count_is_not_drawn,
            ),
            (
                "a_row_with_a_shortcut_draws_its_keycaps",
                a_row_with_a_shortcut_draws_its_keycaps,
            ),
            (
                "a_row_without_a_shortcut_draws_the_disabled_tag",
                a_row_without_a_shortcut_draws_the_disabled_tag,
            ),
            (
                "recording_shows_the_prompt_and_leaving_ends_it",
                recording_shows_the_prompt_and_leaving_ends_it,
            ),
            (
                "the_empty_state_is_a_title_and_a_hint_in_one_group",
                the_empty_state_is_a_title_and_a_hint_in_one_group,
            ),
            (
                "the_bases_group_opens_its_help_in_place",
                the_bases_group_opens_its_help_in_place,
            ),
            (
                "the_search_field_is_tall_as_the_table_says",
                the_search_field_is_tall_as_the_table_says,
            ),
            (
                "the_chosen_segment_is_the_card_and_not_the_accent",
                the_chosen_segment_is_the_card_and_not_the_accent,
            ),
            (
                "an_open_bases_group_keeps_the_separator_frame",
                an_open_bases_group_keeps_the_separator_frame,
            ),
        ]
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let tests = cases();
        let failed: Vec<&str> = tests
            .iter()
            .filter(|(name, case)| !run_case(mtm, name, || case(mtm)))
            .map(|(name, _)| *name)
            .collect();
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
