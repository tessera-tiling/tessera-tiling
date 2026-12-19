// SPDX-License-Identifier: GPL-3.0-or-later
//! Escape in a percentage entry (the resize interval of Preferences → Layouts) puts the last
//! confirmed value back and is consumed only when it had something to put back: with the
//! confirmed value already shown, the key is the window's and closes it. Each look draws its
//! own entry around the same cycle, so the test runs once per compiled look.
//!
//! Needs a display and an X input focus: the `x11-bare` live session runs `cargo test -p
//! tessera-ui-adwaita --test preferences_percent_entry_escape`.

use crate::support;

use crate::support::{en, find_named, looks, press_keys, section_stack, settle};
use gtk4::prelude::*;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn escape_restores_a_draft_percentage_and_only_then_is_consumed() {
    // xdotool types into the focused X surface: no X session, no Escape to send.
    if !support::test_env::require_profile(
        "escape_restores_a_draft_percentage_and_only_then_is_consumed",
        support::DISPLAY_PROFILES,
    ) {
        return;
    }
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app =
                support::application(format!("app.tesseratiling.test.percent_escape.{style}"));

            let snapshot = || {
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer())
            };
            let confirmed = snapshot().layouts.window_resize_step.to_string();
            crate::support::configure_with_snapshot(&app, look, snapshot(), snapshot, |_| Ok(()));
            app.activate_action("preferences", None);
            settle();

            let window = app
                .windows()
                .into_iter()
                .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .expect("the preferences window is open");
            let root = window.child().expect("the window has a root");
            section_stack(&root).set_visible_child_name(SectionId::Layouts.id());
            settle();
            // The resize interval sits in the "new windows" fold, closed until the reader opens
            // it: `find_named` presses the closed headers, as a reader does.

            let entry = find_named(&root, "layouts.resize-interval")
                .expect("the resize interval entry is anchored in the Layouts tab");
            let text = || {
                entry
                    .clone()
                    .downcast::<gtk4::Editable>()
                    .expect("the anchored control is editable")
                    .text()
                    .to_string()
            };
            assert_eq!(
                text(),
                confirmed,
                "{style}: the entry shows the confirmed value"
            );

            // The row says what the step does and writes the value as a number with a "%":
            // the description and the unit are labels the reader sees, in the row of the title.
            // The core's row holds the title line, the description note and the unit as
            // siblings (`pages/rows.rs`, `row_at`), so the row is the nearest widget that
            // holds the title and the description both.
            let description = en("ui-tooltip-window-resize-interval");
            let row = std::iter::once(entry.clone())
                .chain(support::ancestors(&entry))
                .find(|widget| {
                    let mut texts = Vec::new();
                    support::texts_under(widget, &mut texts);
                    [
                        en("ui-label-window-resize-interval"),
                        description.to_owned(),
                    ]
                    .iter()
                    .all(|wanted| texts.contains(wanted))
                })
                .unwrap_or_else(|| {
                    panic!("{style}: no row holds the title and the description of the entry")
                });
            let mut labels = Vec::new();
            support::collect_labels(&row, &mut labels);
            let shown = |wanted: &str| {
                labels
                    .iter()
                    .any(|label| label.text() == wanted && support::is_shown(label.upcast_ref()))
            };
            assert!(
                shown(&description),
                "{style}: the row shows its description"
            );
            assert!(shown("%"), "{style}: the value is followed by a visible %");
            assert!(
                !text().contains('%'),
                "{style}: the entry holds the number alone"
            );

            // A draft the reader has not confirmed is a text the core refused (no number): the
            // row keeps it. Escape puts the confirmed value back and is spent doing so, so the
            // window stays. A number the core accepts goes to the session and is no draft.
            let draft = "12a";
            assert_ne!(draft, confirmed);
            entry.grab_focus();
            settle();
            entry
                .clone()
                .downcast::<gtk4::Editable>()
                .expect("the anchored control is editable")
                .set_text(draft);
            settle();
            // The AdwEntryRow tells the core its text on Enter (`entry-activated`, `entry` in
            // `peers.rs`), as the GTK entry does on every change: until then the core holds no
            // draft. The reader's Enter reports the text, and the core refuses it.
            if entry.type_().name() == "AdwEntryRow" {
                entry.emit_by_name::<()>("entry-activated", &[]);
                settle();
            }
            press_keys(&window, &["Escape"]);
            settle();
            assert_eq!(
                text(),
                confirmed,
                "{style}: Escape restores the confirmed value"
            );
            assert!(
                window.is_visible(),
                "{style}: the Escape that restored a draft is consumed, not the window's"
            );

            // Nothing to restore: the key goes on to the window, which closes.
            press_keys(&window, &["Escape"]);
            settle();
            assert!(
                !window.is_visible(),
                "{style}: an Escape with the confirmed value already shown closes the window"
            );
            window.destroy();
        }
    });
}

/// The row of the resize interval says its title once: the field that sits in the row draws no
/// title of its own beside the one the row draws above the description.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_percentage_row_says_its_title_once() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app = support::application(format!("app.tesseratiling.test.percent_title.{style}"));
            let snapshot = || {
                PreferencesModel::from_config(Settings::default(), &crate::support::en_localizer())
            };
            crate::support::configure_with_snapshot(&app, look, snapshot(), snapshot, |_| Ok(()));
            app.activate_action("preferences", None);
            settle();
            let window = app
                .windows()
                .into_iter()
                .find_map(|window| window.downcast::<gtk4::ApplicationWindow>().ok())
                .expect("the preferences window is open");
            let root = window.child().expect("the window has a root");
            section_stack(&root).set_visible_child_name(SectionId::Layouts.id());
            settle();
            let entry = find_named(&root, "layouts.resize-interval")
                .expect("the resize interval entry is anchored in the Layouts tab");
            let title = en("ui-label-window-resize-interval");
            let description = en("ui-tooltip-window-resize-interval");
            let row = std::iter::once(entry.clone())
                .chain(support::ancestors(&entry))
                .find(|widget| {
                    let mut texts = Vec::new();
                    support::texts_under(widget, &mut texts);
                    texts.contains(&title) && texts.contains(&description.to_owned())
                })
                .unwrap_or_else(|| {
                    panic!("{style}: no row holds the title and the description of the entry")
                });
            let mut labels = Vec::new();
            support::collect_labels(&row, &mut labels);
            let shown: Vec<_> = labels
                .iter()
                .filter(|label| support::is_shown(label.upcast_ref()))
                .map(|label| label.text().to_string())
                .collect();
            assert_eq!(
                shown.iter().filter(|text| **text == title).count(),
                1,
                "{style}: the row says its title once: {shown:?}"
            );
            window.destroy();
        }
    });
}
