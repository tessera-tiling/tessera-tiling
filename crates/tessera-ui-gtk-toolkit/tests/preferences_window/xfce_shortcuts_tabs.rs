// SPDX-License-Identifier: GPL-3.0-or-later
//! The Shortcuts page of the Xfce look against the prototype's Xfce page: the group tabs are one
//! `.linked` block (glued tabs inside one border, the active one pressed grey) that wraps
//! instead of widening the page, and a command row steps 52 px. Two commands on one chord list as
//! the Conflicts tab, and the About "Issues" card puts "View in Shortcuts" under their count.

use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

use support::{descendants, new_pages, section_stack, settle, settle_layout};

/// The Shortcuts page of the Xfce look in a window `width` px wide.
fn open_at(width: i32) -> (support::OpenPreferences, gtk4::Widget) {
    gtk4::init().expect("GTK display is available");
    let open = new_pages(Rc::new(PlainLook::xfce()))
        .id(&format!("shortcutTabs.xfce{width}"))
        .model(|model| {
            model.drawn =
                tessera_ui::toolkit::drawn::DrawnValues::for_design(tessera_ui::Design::Xfce);
        })
        .size(width, 900)
        .open();
    for _ in 0..4 {
        settle();
    }
    section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Shortcuts.id());
    for _ in 0..4 {
        settle();
    }
    settle_layout();
    let page = open.page(SectionId::Shortcuts);
    (open, page)
}

/// The segmented control of the group tabs and its tabs, left to right, top to bottom.
fn tabs_of(page: &gtk4::Widget) -> (gtk4::Widget, Vec<gtk4::ToggleButton>) {
    let strip = support::find_widget(page, &|w| w.has_css_class("tessera-area-segc"))
        .expect("the page has its group tabs");
    let mut tabs: Vec<gtk4::ToggleButton> = descendants(&strip)
        .into_iter()
        .filter_map(|w| w.downcast::<gtk4::ToggleButton>().ok())
        .filter(|tab| tab.is_mapped())
        .collect();
    let at = |tab: &gtk4::ToggleButton| tab.compute_bounds(&strip).expect("bounds");
    tabs.sort_by(|a, b| {
        let (a, b) = (at(a), at(b));
        (a.y(), a.x()).partial_cmp(&(b.y(), b.x())).expect("finite")
    });
    (strip, tabs)
}

/// The colour of the pixel `(dx, dy)` into `widget`, as the window paints it.
fn pixel(
    painted: &(Vec<u8>, usize, usize),
    strip: &gtk4::Widget,
    widget: &gtk4::Widget,
    (dx, dy): (f32, f32),
) -> [u8; 3] {
    let bounds = widget.compute_bounds(strip).expect("bounds");
    crate::style_look_parity::pixel_rgb(
        &painted.0,
        painted.1,
        (bounds.x() + dx).max(0.0) as usize,
        (bounds.y() + dy).max(0.0) as usize,
    )
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_group_tabs_are_glued_in_one_bordered_block_with_the_active_one_pressed() {
    gtk4::test_synced(|| {
        let (open, page) = open_at(900);
        let (strip, tabs) = tabs_of(&page);
        assert!(
            tabs.len() >= 7,
            "the group tabs are all there: {}",
            tabs.len()
        );
        let at = |tab: &gtk4::ToggleButton| tab.compute_bounds(&strip).expect("bounds");

        // Glued: on a line, each tab starts where the one before it ends.
        for pair in tabs.windows(2) {
            let (before, after) = (at(&pair[0]), at(&pair[1]));
            if (before.y() - after.y()).abs() < 1.0 {
                assert!(
                    (after.x() - (before.x() + before.width())).abs() <= 1.0,
                    "tabs touch: one ends at {}, the next starts at {}",
                    before.x() + before.width(),
                    after.x()
                );
            }
        }

        let painted = crate::style_look_parity::paint("the group tabs", &open.window, &strip);
        let sample =
            |widget: &gtk4::Widget, offset: (f32, f32)| pixel(&painted, &strip, widget, offset);
        // One bordered block: its left edge is a line, not the card colour inside it.
        let first = tabs[0].upcast_ref::<gtk4::Widget>();
        let border = sample(first, (0.0, 10.0));
        let inside = sample(first, (6.0, 3.0));
        assert!(
            border.iter().zip(inside).any(|(a, b)| a.abs_diff(b) > 12),
            "the block has a border line: {border:?} against {inside:?}"
        );

        // The active tab is pressed (darker than the others at rest).
        let active: Vec<_> = tabs.iter().filter(|tab| tab.is_active()).collect();
        assert_eq!(active.len(), 1, "one tab is active");
        let rest = tabs
            .iter()
            .find(|tab| !tab.is_active())
            .expect("a tab at rest");
        let (pressed, rested) = (
            sample(active[0].upcast_ref(), (6.0, 3.0)),
            sample(rest.upcast_ref(), (6.0, 3.0)),
        );
        let ink = |rgb: [u8; 3]| rgb.iter().map(|c| u32::from(*c)).sum::<u32>();
        assert!(
            ink(pressed) + 12 < ink(rested),
            "the active tab is pressed grey: {pressed:?} against {rested:?} at rest"
        );
        for channel in 0..3 {
            assert!(
                pressed[channel].abs_diff(pressed[(channel + 1) % 3]) <= 8,
                "pressed is a grey: {pressed:?}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_group_tabs_wrap_inside_the_block_when_the_window_is_narrow() {
    gtk4::test_synced(|| {
        let (_open, page) = open_at(430);
        let (strip, tabs) = tabs_of(&page);
        let width = strip.width() as f32;
        let at = |tab: &gtk4::ToggleButton| tab.compute_bounds(&strip).expect("bounds");
        let lines: std::collections::BTreeSet<i32> =
            tabs.iter().map(|tab| at(tab).y().round() as i32).collect();
        assert!(lines.len() >= 2, "the tabs wrap onto lines: {lines:?}");
        for tab in &tabs {
            let bounds = at(tab);
            assert!(
                bounds.x() >= 0.0 && bounds.x() + bounds.width() <= width + 1.0,
                "a tab stays inside the block ({} of {width})",
                bounds.x() + bounds.width()
            );
        }
        assert!(
            page.width() <= 430,
            "wrapping keeps the page inside the window"
        );
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_shortcut_rows_step_52_px() {
    gtk4::test_synced(|| {
        let (_open, page) = open_at(900);
        // Only rows whose name stays on one line: a wrapped name (font-dependent) legitimately grows its row.
        let mut rows: Vec<(f32, bool)> = descendants(&page)
            .into_iter()
            .filter(|w| w.has_css_class("tessera-shortcut-row") && w.is_mapped())
            .map(|row| {
                let wrapped = descendants(&row).iter().any(|c| {
                    c.downcast_ref::<gtk4::Label>()
                        .is_some_and(|l| l.is_mapped() && l.layout().line_count() > 1)
                });
                (row.compute_bounds(&page).expect("bounds").y(), wrapped)
            })
            .collect();
        rows.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("finite"));
        assert!(rows.len() >= 4, "the page lists command rows: {rows:?}");
        for pair in rows.windows(2).filter(|p| !p[0].1).take(3) {
            let step = pair[1].0 - pair[0].0;
            assert!(
                (step - 52.0).abs() <= 1.0,
                "a command row steps {step} px, not 52: {rows:?}"
            );
        }
    });
}

const CHORD: &str = "<Alt>k";

/// The first two commands, each with the label of the other (who holds its chord).
fn colliding() -> [(String, String); 2] {
    use tessera_ui::preferences::sections::describe_command_shortcuts;
    let localizer = tessera_i18n::Localizer::with_locale("en");
    let rows = describe_command_shortcuts(
        &localizer,
        &tessera_ui::PreferencesModel::from_config(
            tessera_settings::Settings::default(),
            &localizer,
        ),
    );
    [
        (rows[0].command.clone(), rows[1].label.clone()),
        (rows[1].command.clone(), rows[0].label.clone()),
    ]
}

/// The session reported that two commands hold one chord.
fn one_chord_on_two_commands(model: &mut tessera_ui::PreferencesModel) {
    for (command, owner) in colliding() {
        model
            .shortcuts
            .command_accelerators
            .insert(command.clone(), CHORD.to_owned());
        model
            .shortcuts
            .collisions
            .push(tessera_ui::preferences::ShortcutCollisionRow {
                command,
                accelerator: CHORD.to_owned(),
                owner,
            });
    }
}

fn en_with(id: &str, args: &[(&'static str, &str)]) -> String {
    let mut fluent = tessera_i18n::FluentArgs::new();
    for (name, value) in args {
        fluent.set(*name, *value);
    }
    tessera_i18n::Localizer::with_locale("en").text_with(id, &fluent)
}

fn label_texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    support::texts_under(root, &mut texts);
    texts
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_two_commands_on_one_chord_make_a_conflict_list() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let open = new_pages(Rc::new(PlainLook::xfce()))
            .id("shortcutConflicts.xfce")
            .model(one_chord_on_two_commands)
            .open();
        section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::Shortcuts.id());
        for _ in 0..4 {
            settle();
        }
        let page = open.page(SectionId::Shortcuts);
        let caption = en_with("ui-shortcuts-filter-conflicts", &[("count", "2")]);
        let tab = support::find_widget(&page, &|w| {
            w.is::<gtk4::ToggleButton>() && label_texts(w).contains(&caption)
        })
        .expect("the tabs count two conflicts")
        .downcast::<gtk4::ToggleButton>()
        .expect("a tab");
        tab.emit_clicked();
        settle();
        let rows: Vec<_> = descendants(&page)
            .into_iter()
            .filter(|w| w.has_css_class("tessera-shortcut-row") && w.is_mapped())
            .collect();
        assert_eq!(rows.len(), 2, "the list is the two commands of the chord");
        for (_, owner) in colliding() {
            let note = en_with("ui-shortcut-collision-occupied", &[("owner", &owner)]);
            assert!(
                rows.iter().any(|row| label_texts(row).contains(&note)),
                "no row says who holds the chord: {note:?}"
            );
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn xfce_notices_card_puts_see_in_shortcuts_under_the_conflict_count() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        for width in [430, 680] {
            let open = new_pages(Rc::new(PlainLook::xfce()))
                .id(&format!("aboutNotices.xfce{width}"))
                .model(one_chord_on_two_commands)
                .size(width, 900)
                .open();
            section_stack(open.window.upcast_ref()).set_visible_child_name(SectionId::About.id());
            for _ in 0..4 {
                settle();
            }
            settle_layout();
            let page = open.page(SectionId::About);
            let title = en_with("ui-section-debug-problems", &[]);
            assert_eq!(title, "Issues");
            assert!(
                label_texts(&page).contains(&title),
                "{width}: the card is titled Issues"
            );
            let count_text = en_with("ui-debug-conflicts-count", &[("count", "2")]);
            let count = support::find_widget(&page, &|w| {
                w.downcast_ref::<gtk4::Label>()
                    .is_some_and(|l| l.text() == count_text)
            })
            .unwrap_or_else(|| panic!("{width}: the card counts two conflicts"));
            let see: gtk4::Button = support::named(&page, &support::open_shortcuts_node());
            assert!(
                label_texts(see.upcast_ref())
                    .contains(&en_with("ui-button-debug-open-shortcuts", &[])),
                "{width}: the action says View in Shortcuts"
            );
            let at = |w: &gtk4::Widget| w.compute_bounds(&page).expect("bounds");
            let (count, see) = (at(&count), at(see.upcast_ref()));
            assert!(
                see.y() >= count.y() + count.height() - 1.0,
                "{width}: the action sits at {} under a count ending at {}",
                see.y(),
                count.y() + count.height()
            );
        }
    });
}
