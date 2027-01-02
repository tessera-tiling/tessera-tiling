// SPDX-License-Identifier: GPL-3.0-or-later
//! What each section's controls report: the command of the primary control,
//! the rejection of invalid input, and the refusal the session shows.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::ControlId;
use tessera_ui::preferences::navigation::{SECTIONS, SectionId};
use tessera_ui::{PreferencesChange, build_search_index};

use super::edits::record_chord;
use super::session::{NOT_ON_THE_PAGE, Session, for_each, offered_index};
use crate::support;
use support::{find_named, find_stack, settle};

/// The window has exactly the declared sections, in order, and every
/// searchable control of every section is a widget of it.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn every_section_and_searchable_control_is_built() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}");
        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));
        let stack = find_stack(&session.root()).expect("section stack");
        let pages = stack.pages();
        let slugs: Vec<_> = (0..pages.n_items())
            .map(|i| {
                pages
                    .item(i)
                    .and_downcast::<gtk4::StackPage>()
                    .expect("stack page")
                    .name()
                    .map(|name| name.to_string())
                    .unwrap_or_default()
            })
            .collect();
        // The order is pinned in `tessera-ui`; the window follows the model.
        let expected: Vec<_> = SECTIONS.iter().map(|s| s.slug).collect();
        assert_eq!(slugs, expected, "{tag}: sections and their order");

        // A control in a closed fold is on its page once the fold is open.
        for slug in &expected {
            session.show(slug);
        }
        let index = offered_index(locale);
        let missing: Vec<_> = index
            .entries()
            .iter()
            .filter(|entry| {
                !NOT_ON_THE_PAGE.contains(&entry.key.as_str())
                    && find_named(&session.root(), &entry.anchor).is_none()
            })
            .map(|entry| entry.anchor.clone())
            .collect();
        assert!(missing.is_empty(), "{tag}: controls not built: {missing:?}");
    });
}

/// A switch whose toggle every section's primary control must report, with the
/// change that proves it.
struct SwitchRow {
    section: SectionId,
    anchor: &'static str,
    reports: fn(&PreferencesChange, bool) -> bool,
}

fn switch_rows() -> Vec<SwitchRow> {
    vec![
        SwitchRow {
            section: SectionId::Layouts,
            anchor: ControlId::RestoreLayouts.id(),
            reports: |change, on| *change == PreferencesChange::SetRestoreLayoutsOnLaunch(on),
        },
        SwitchRow {
            section: SectionId::Rules,
            anchor: ControlId::RuleSmallWindows.id(),
            reports: |change, _| matches!(change, PreferencesChange::SetRules(_)),
        },
        SwitchRow {
            section: SectionId::Mouse,
            anchor: ControlId::PointerWarp.id(),
            reports: |change, on| *change == PreferencesChange::SetMouseFollowsFocus(on),
        },
        SwitchRow {
            section: SectionId::About,
            anchor: ControlId::DebugShowInfo.id(),
            reports: |change, on| *change == PreferencesChange::SetDebugLayoutInfo(on),
        },
        SwitchRow {
            section: SectionId::Spacing,
            anchor: ControlId::SmartMargins.id(),
            reports: |change, on| *change == PreferencesChange::SetSmartWindowMargins(on),
        },
        SwitchRow {
            section: SectionId::Layouts,
            anchor: ControlId::NewWindowsToMain.id(),
            reports: |change, on| *change == PreferencesChange::SetNewWindowsToMain(on),
        },
        SwitchRow {
            section: SectionId::Session,
            anchor: ControlId::FollowThrown.id(),
            reports: |change, on| *change == PreferencesChange::SetFollowSpaceThrownWindows(on),
        },
        SwitchRow {
            section: SectionId::Session,
            anchor: ControlId::ReturnMonitor.id(),
            reports: |change, on| *change == PreferencesChange::SetReturnMonitor(on),
        },
        SwitchRow {
            section: SectionId::Spacing,
            anchor: ControlId::DisablePadding.id(),
            reports: |change, on| {
                *change == PreferencesChange::SetDisablePaddingOnBuiltinDisplay(on)
            },
        },
        SwitchRow {
            section: SectionId::Application,
            anchor: ControlId::ShowTrayIcon.id(),
            reports: |change, on| *change == PreferencesChange::SetHideMenuBarIcon(!on),
        },
        SwitchRow {
            section: SectionId::Spacing,
            anchor: ControlId::IgnoreMenuBar.id(),
            reports: |change, on| *change == PreferencesChange::SetIgnoreMenuBar(on),
        },
        SwitchRow {
            section: SectionId::Application,
            anchor: ControlId::LayoutHud.id(),
            reports: |change, on| *change == PreferencesChange::SetEnablesLayoutHud(on),
        },
        SwitchRow {
            section: SectionId::Application,
            anchor: ControlId::LayoutHudSpace.id(),
            reports: |change, on| {
                *change == PreferencesChange::SetEnablesLayoutHudOnSpaceChange(on)
            },
        },
        SwitchRow {
            section: SectionId::Application,
            anchor: ControlId::WindowCountHud.id(),
            reports: |change, on| *change == PreferencesChange::SetEnablesWindowCountHud(on),
        },
        SwitchRow {
            section: SectionId::Layouts,
            anchor: ControlId::OverflowHudWarning.id(),
            reports: |change, on| *change == PreferencesChange::SetOverflowHudWarning(on),
        },
        // Last: the smart margins and the size wait for the margins, and a switch off disables them.
        SwitchRow {
            section: SectionId::Spacing,
            anchor: ControlId::OuterMargins.id(),
            reports: |change, on| *change == PreferencesChange::SetWindowMargins(on),
        },
    ]
}

/// Start at login is on in a window nobody changed, and turning it off reports the opt-out.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_autostart_switch_is_on_by_default_and_turns_off() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.autostart");
        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));
        session.show(SectionId::Application.id());
        let control = session.toggle(&tag, "application.autostart");
        assert!(control.property::<bool>("active"), "{tag}: on by default");
        session.reported.borrow_mut().clear();

        control.set_property("active", false);
        settle();

        assert_eq!(
            *session.reported.borrow(),
            [PreferencesChange::SetAutostart(false)],
            "{tag}: the opt-out is reported"
        );
    });
}

/// The first shortcut row of the window: its anchor from the index.
fn first_shortcut_anchor(locale: &str) -> String {
    build_search_index(&Localizer::with_locale(locale))
        .entries_for(SectionId::Shortcuts)
        .first()
        .expect("the shortcuts section lists an action")
        .anchor
        .clone()
}

/// Each section's primary control reports its command; the shortcut entry
/// reports the accelerator the reader typed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_section_primary_control_dispatches_its_command() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.dispatch");
        let localizer = Localizer::with_locale(locale);
        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));

        for row in switch_rows() {
            session.show(row.section.id());
            let control = session.toggle(&tag, row.anchor);
            let before = control.property::<bool>("active");
            session.reported.borrow_mut().clear();

            control.set_property("active", !before);
            settle();

            assert!(
                session
                    .reported
                    .borrow()
                    .iter()
                    .any(|change| (row.reports)(change, !before)),
                "{tag}: {} reported {:?}",
                row.anchor,
                session.reported.borrow()
            );
            // The window shows what the model says: a change the model takes shows at once.
            let mut probe = super::session::model_with_looks(&localizer);
            if let Some(change) = session
                .reported
                .borrow()
                .iter()
                .find(|change| (row.reports)(change, !before))
                && super::session::apply_confirmed(&mut probe, change)
            {
                settle();
                assert_eq!(
                    session.toggle(&tag, row.anchor).property::<bool>("active"),
                    !before,
                    "{tag}: {} keeps the accepted value",
                    row.anchor
                );
            }
        }

        session.show("shortcuts");
        let anchor = first_shortcut_anchor(locale);
        let control = session.named(&tag, &anchor);
        session.reported.borrow_mut().clear();
        let draft = "<Control><Alt>Return";
        record_chord(&control, draft);
        settle();
        assert!(
            session.reported.borrow().iter().any(|change| matches!(
                change,
                PreferencesChange::SetShortcut { accelerator, .. }
                    if accelerator == "<Control><Alt>Return"
            )),
            "{tag}: {anchor} reported {:?}",
            session.reported.borrow()
        );
    });
}

/// Invalid input never reaches the session, shows a localized message, keeps
/// the window on its section and keeps what was already confirmed.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn invalid_input_is_rejected_visibly_and_state_survives() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.invalid");
        let localizer = Localizer::with_locale(locale);
        let rejection = localizer.text("error-ui-window-resize-interval");
        assert_ne!(
            rejection, "error-ui-window-resize-interval",
            "{locale}: the catalog words the rejection"
        );

        let session = Session::open(&tag, locale, Rc::clone(look), Ok(()));

        // A confirmed edit that the later rejections must not disturb.
        session.show("mouse");
        let confirmed = session.toggle(&tag, ControlId::PointerWarp.id());
        let before = confirmed.property::<bool>("active");
        confirmed.set_property("active", !before);
        settle();
        session.reported.borrow_mut().clear();

        session.show("layouts");
        let entry = session.named(&tag, ControlId::ResizeInterval.id());

        let shown_rejection = || session.texts().iter().any(|text| text == &rejection);
        assert!(!shown_rejection(), "{tag}: no message before the edit");

        let draft = "12x";
        // The reader types the text and confirms it: the state judges it then.
        super::edits::type_into(&entry, draft, true);

        assert!(
            support::wait_until(shown_rejection),
            "{tag}: the localized rejection is shown under the entry; visible: {:?}",
            session.texts()
        );
        let current_text = if let Some(gtk_entry) = entry.downcast_ref::<gtk4::Entry>() {
            gtk_entry.text().to_string()
        } else if let Some(editable) = entry.downcast_ref::<gtk4::Editable>() {
            editable.text().to_string()
        } else {
            String::new()
        };
        assert_eq!(
            current_text, draft,
            "{tag}: the rejected draft stays in the entry"
        );
        session.assert_alive(&tag, "layouts");

        assert!(
            session.reported.borrow().is_empty(),
            "{tag}: invalid input reached the session: {:?}",
            session.reported.borrow()
        );
        session.show("mouse");
        assert_eq!(
            session
                .toggle(&tag, ControlId::PointerWarp.id())
                .property::<bool>("active"),
            !before,
            "{tag}: the confirmed edit survived the rejections"
        );
    });
}

/// A change the session refuses goes back to the confirmed value in every
/// section's primary control, and the refusal is shown.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_session_refusal_is_visible_and_reverts_in_every_section() {
    for_each(|locale, style, look| {
        let tag = format!("{style}.{locale}.refused");
        let localizer = Localizer::with_locale(locale);
        let session = Session::open(
            &tag,
            locale,
            Rc::clone(look),
            Err(tessera_ui::ChangeFailure::Rejected("disk full".to_owned())),
        );

        for row in switch_rows() {
            session.show(row.section.id());
            let control = session.toggle(&tag, row.anchor);
            let before = control.property::<bool>("active");

            control.set_property("active", !before);
            settle();

            assert_eq!(
                control.property::<bool>("active"),
                before,
                "{tag}: {} shows the refused value",
                row.anchor
            );
            let not_saved = localizer.text("ui-preference-draft-not-saved");
            assert!(
                session
                    .texts()
                    .iter()
                    .any(|text| text.contains(&not_saved) && text.contains("disk full")),
                "{tag}: {} refusal is not visible: {:?}",
                row.anchor,
                session.texts()
            );
            session.assert_alive(&tag, row.section.id());
        }
    });
}
