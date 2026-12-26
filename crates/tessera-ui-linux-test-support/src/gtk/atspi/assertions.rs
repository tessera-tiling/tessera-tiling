// SPDX-License-Identifier: GPL-3.0-or-later
//! Accessibility assertions shared by the GTK-family providers.

use super::*;

/// Every section of the model, not a hand-picked pair, is a tab panel named by its title to the
/// reader: in `tree`, or once the reader opens it. GTK 4.20+ hides a page from readers once another
/// is shown (4.18 kept every page), so a page already left is shown again and the tree read again.
pub fn assert_every_section_is_a_named_tab_panel(
    tree: &Node,
    stack: &gtk4::Stack,
    localizer: &tessera_i18n::Localizer,
    look: &str,
) {
    let named = |t: &Node, name: &str| t.with_role("tab panel").iter().any(|p| p.name == name);
    for section in tessera_ui::SectionId::all().iter().copied() {
        let name = section.title(localizer);
        if named(tree, &name) {
            continue;
        }
        stack.set_visible_child_name(section.id());
        if let Err(e) = tree_when(Duration::from_secs(15), super::super::settle, |t| {
            named(t, &name)
        }) {
            panic!("[{look}] no tab panel named {name:?} for section {section:?}, even shown: {e}");
        }
    }
}

/// The controls every look must expose to a screen reader: the window, the close button, the
/// section tabs and the HUD switch, each by role, localized name and state, and no unnamed switch.
pub fn assert_preferences_tree(tree: &Node, localizer: &tessera_i18n::Localizer, look: &str) {
    let title = localizer.text("ui-preferences-title");
    let windows = tree.with_role("window");
    assert!(
        windows.iter().any(|w| w.name == title),
        "[{look}] no window named {title:?}; windows: {:?}",
        windows.iter().map(|w| &w.name).collect::<Vec<_>>()
    );

    let interactive = |node: &Node| {
        [STATE_SENSITIVE, STATE_FOCUSABLE, STATE_SHOWING]
            .iter()
            .all(|s| node.has(*s))
    };

    // The organization switch sits in the window header, outside every page; it is named for
    // readers by the catalog text and must be a showing switch.
    let organize = localizer.text("ui-header-tiling-switch");
    assert!(
        tree.with_role("switch")
            .iter()
            .any(|s| s.name == organize && interactive(s)),
        "[{look}] the window header exposes no sensitive, focusable, showing switch named {organize:?}"
    );

    // The footer button and the window-control button share the name; one must be usable.
    let close = localizer.text("ui-button-close");
    assert!(
        tree.with_role("button")
            .iter()
            .any(|b| b.name == close && interactive(b)),
        "[{look}] no sensitive, focusable, showing button named {close:?}; states: {:#x?}",
        tree.with_role("button")
            .iter()
            .filter(|b| b.name == close)
            .map(|b| b.states())
            .collect::<Vec<_>>()
    );

    let tabs = tree.with_role("tab panel");
    for key in ["ui-tab-rules", "ui-tab-about-diagnostics"] {
        let name = localizer.text(key);
        assert!(
            tabs.iter().any(|t| t.name == name),
            "[{look}] no tab panel named {name:?}"
        );
    }

    let switches = tree.with_role("switch");
    assert!(!switches.is_empty(), "[{look}] no switch in the tree");
    for switch in &switches {
        assert!(
            !switch.name.trim().is_empty(),
            "[{look}] a switch has no accessible name"
        );
    }
    let hud = localizer.text("ui-label-enables-layout-hud");
    let hud_switch = switches
        .iter()
        .find(|s| s.name == hud)
        .unwrap_or_else(|| panic!("[{look}] no switch named {hud:?}"));
    assert!(
        interactive(hud_switch),
        "[{look}] the HUD switch {hud:?} is not sensitive, focusable and showing"
    );
    assert!(
        hud_switch.has(STATE_CHECKED),
        "[{look}] the HUD switch defaults to on but is not checked"
    );
}

/// The windows a session lists for the Session page of the probes: one, on the first workspace,
/// so the page draws its list (`session.windows`).
pub fn listed_session_windows() -> tessera_ui::preferences::OpenWindows {
    use tessera_ui::preferences::{OpenWindowRow, OpenWindows, WindowPlacement};
    OpenWindows::Listed(vec![OpenWindowRow {
        identity: tessera_core::model::ApplicationIdentity::from_wm_class("Firefox"),
        app_name: None,
        size: None,
        app: "Firefox".to_owned(),
        instance: "firefox".to_owned(),
        title: Some("Docs".to_owned()),
        placement: Some(WindowPlacement::new(
            tessera_core::layout::WindowId::new(1),
            0,
        )),
        workspace: Some(0),
    }])
}

/// The Session page of a window system that cannot list windows (`OpenWindows::Unsupported`)
/// draws no list, so a reader must still find the title of the list and the reason there is
/// none, both as text in the section's tab panel, and no control named for a list that is not
/// there. Call it with the tree read while that page is shown.
pub fn assert_unavailable_session_page(
    tree: &Node,
    localizer: &tessera_i18n::Localizer,
    look: &str,
) {
    use tessera_ui::preferences::navigation::SectionId;
    let title = SectionId::Session.title(localizer);
    let problems = unavailable_session_page_problems(tree, localizer);
    assert!(
        problems.is_empty(),
        "[{look}] the {title:?} page without a window list: {problems:#?}"
    );
}

/// What the Session page of a window system that cannot list windows still lacks: the title of
/// the list, the reason there is none, and the list that must not be there. Empty when the page
/// is complete. The wait for the page and the assertion on it read the same condition, so the
/// page is read once it is really there.
pub fn unavailable_session_page_problems(
    tree: &Node,
    localizer: &tessera_i18n::Localizer,
) -> Vec<String> {
    use tessera_ui::preferences::navigation::SectionId;
    let title = SectionId::Session.title(localizer);
    let Some(panel) = tree
        .with_role("tab panel")
        .into_iter()
        .find(|panel| panel.name == title)
    else {
        return vec![format!("no tab panel named {title:?}")];
    };
    let list_title = tessera_ui::preferences::heading_text("", localizer);
    let reason = localizer.text("ui-areas-unsupported");
    let mut problems = Vec::new();
    // The title is a heading (it declares its level), the reason a label; a reader trims the
    // trailing space the empty name leaves in the title.
    for (what, text, roles) in [
        ("title of the list", &list_title, ["heading", "label"]),
        ("reason", &reason, ["label", "label"]),
    ] {
        if !roles.iter().any(|role| {
            panel
                .with_role(role)
                .iter()
                .any(|node| node.name.trim() == text.trim())
        }) {
            problems.push(format!(
                "no text of the {what}: {text:?}; headings: {:?}, labels: {:?}",
                panel
                    .with_role("heading")
                    .iter()
                    .map(|node| node.name.as_str())
                    .collect::<Vec<_>>(),
                panel
                    .with_role("label")
                    .iter()
                    .map(|node| node.name.as_str())
                    .collect::<Vec<_>>()
            ));
        }
    }
    if panel
        .with_role("list")
        .iter()
        .any(|list| list.name == list_title)
    {
        problems.push(format!("a list named {list_title:?} while none is listed"));
    }
    problems
}

/// The anchors libadwaita draws as one row with the control inside (`AdwSpinRow`, an action row).
const ROW_ANCHORS: [&str; 4] = [
    "layouts.min-width",
    "layouts.min-height",
    "layouts.max-count",
    "layouts.custom-layouts-folder",
];
/// A page of the preferences window as a screen reader reads it: the section's tab panel holds
/// at least one heading, and every control the section declares for the search (its anchors) is
/// there under its localized label (`headings` false skips the heading check for a look that cannot yet meet it), as a control and not only as the text of a row. Pages are
/// built when first shown, so the caller selects the section before reading the tree. An anchor
/// the model does not offer (`SearchIndex::offered`: the per-monitor switch with one monitor)
/// has no row, so it is not asserted; nor
/// is an anchor in `except`, a control the page draws only in another state (the fields of the
/// sides while "Adjust each side" is off).
pub fn assert_section_tree(
    tree: &Node,
    localizer: &tessera_i18n::Localizer,
    model: &tessera_ui::PreferencesModel,
    section: tessera_ui::preferences::navigation::SectionId,
    look: &str,
    headings: bool,
    except: &[&str],
) {
    use tessera_ui::preferences::navigation::SectionAnchors;
    // The facts of the About card are text, not controls. The version and the license are one
    // label (`about.version`); each fact of the environment is a row of the core's tree: a label
    // that names it and, next in the page's reading order, the label that states its value, or
    // the catalog's words for a value the session did not report.
    const VERSION: &str = "about.version";
    const FACTS: [&str; 4] = [
        "about.interface",
        "about.session",
        "about.window-manager",
        "about.language",
    ];
    /// Single choices drawn as a column of radios: the caption is a label, the radios the controls.
    const RADIO_COLUMNS: [&str; 5] = [
        "application.notification-style",
        "application.mcp-mode",
        "application.mcp-tools-scope",
        "spacing.look",
        "window-rules.blacklist",
    ];
    const CONTROLS: [&str; 11] = [
        "switch",
        "combo box",
        "spin button",
        "slider",
        "text box",
        "button",
        "toggle button",
        "radio",
        "password text",
        // The search field of the Session page's window list.
        "search box",
        // The list of windows of the Session page.
        "list",
    ];
    let title = section.title(localizer);
    let panel = tree
        .with_role("tab panel")
        .into_iter()
        .find(|p| p.name == title)
        .unwrap_or_else(|| panic!("[{look}] no tab panel named {title:?}"));
    // libadwaita draws group titles without a heading role.
    assert!(
        !headings || !panel.with_role("heading").is_empty(),
        "[{look}] the {title:?} page has no heading"
    );
    let SectionAnchors::Controls(anchors) = section.descriptor().anchors else {
        return;
    };
    let index = tessera_ui::preferences::navigation::build_search_index(localizer).offered(model);
    let offered = index.entries_for(section);
    let mut problems = Vec::new();
    for anchor in anchors {
        // Its control is the window-header switch, asserted on the whole window tree.
        if anchor.key == "application.tiling" {
            continue;
        }
        // The state of the page the caller reads does not draw this control (`except`), or the
        // model does not offer it.
        if except.contains(&anchor.key) || !offered.iter().any(|entry| entry.key == anchor.key) {
            continue;
        }
        // A search entry handing the reader to another control's anchor
        // (`session.windows-monitors` → `session.windows`) names no control of its own.
        if anchor.anchor != anchor.key {
            continue;
        }
        // A search alias of a control another anchor of the page names by its own id
        // (`agents.tools` for `application.mcp-tools-scope`): that anchor asserts the control.
        if tessera_ui::preferences::navigation::control_of_key(anchor.key)
            .map(tessera_ui::preferences::edit::ControlId::id)
            .is_some_and(|id| id != anchor.key && anchors.iter().any(|other| other.key == id))
        {
            continue;
        }
        // A search-result label (`ui-search-entry-*`, the search-index wording) is not the
        // page's caption: the control keeps the name of its own label. A control the table names
        // itself (`control_label_id`: the caption of its button, which the GTK look speaks while
        // libadwaita speaks the row title) is read under either name. The list of the Session
        // page's windows is named by its live heading (the shown area), never by the anchor text.
        let label_id = if anchor.label_id.as_str().starts_with("ui-search-entry-") {
            tessera_ui::preferences::navigation::control_of_key(anchor.key)
                .map_or(anchor.label_id, |control| control.label_id())
        } else {
            anchor.label_id
        };
        let label = localizer.text(label_id);
        let alternative = anchor
            .control_label_id
            .map(|own| localizer.text(own))
            .or_else(|| {
                (anchor.key == "session.windows")
                    .then(|| tessera_ui::preferences::heading_text("", localizer))
            })
            // The areas board has no caption: its accessible name is the
            // area's, as the cards inside it.
            .or_else(|| (anchor.key == "session.board").then(|| localizer.text("ui-areas-area")));
        let mut radios_showing = 0;
        panel.walk(&mut |n| {
            if n.role == "radio" && n.has(STATE_SHOWING) {
                radios_showing += 1;
            }
        });
        let mut steppers_showing = 0;
        panel.walk(&mut |n| {
            if n.role == "button" && ["\u{2212}", "+"].contains(&n.name.as_str()) {
                steppers_showing += 1;
            }
        });
        let mut named = Vec::new();
        panel.walk(&mut |n| {
            let is_named = if anchor.key == VERSION {
                n.role == "label"
                    && (n.name.starts_with(&format!("{label}: "))
                        || n.name.starts_with(&format!("{label} ")))
            } else if FACTS.contains(&anchor.key) {
                // The tag of a fact is one label: "<name>: <value>".
                n.role == "label" && n.name.starts_with(&format!("{label}: "))
            } else {
                // The areas board and radio-option groups are named groups, not controls.
                // libadwaita draws a number, a folder or an action as a row (`AdwSpinRow`,
                // `AdwActionRow`) that reads as a list item named by the row's title and holds
                // the control: the native row stays (AGENTS.md), so it is the named stop.
                let adwaita_row =
                    look == "adwaita" && n.role == "list item" && ROW_ANCHORS.contains(&anchor.key);
                let role_ok = if matches!(
                    anchor.key,
                    "session.board"
                        | "application.notification-style"
                        | "application.mcp-mode"
                        | "application.mcp-tools-scope"
                ) {
                    n.role == "group"
                } else {
                    CONTROLS.contains(&n.role.as_str())
                };
                // A column of radios has no control of its own: its caption is the label over
                // the radios, one per option, each named by its option.
                let caption_of_radios = RADIO_COLUMNS.contains(&anchor.key)
                    && n.role == "label"
                    && n.name == label
                    && radios_showing >= 2;
                // A stepper is the buttons "−" and "+" described by its caption, the label.
                let caption_of_stepper = anchor.key == "session.main-pane-count"
                    && n.role == "label"
                    && n.name == label
                    && steppers_showing >= 2;
                // A number beside a slider is named "<label> (<unit>)"; a box-only number keeps
                // its title as its name and its unit as its description.
                let with_unit = (n.role == "spin button" || adwaita_row)
                    && n.name
                        .strip_prefix(label.as_str())
                        .is_some_and(|rest| rest.starts_with(" (") && rest.ends_with(')'));
                (n.name == label || with_unit || alternative.as_deref() == Some(n.name.as_str()))
                    && (role_ok || adwaita_row || caption_of_radios || caption_of_stepper)
            };
            if is_named {
                named.push(n);
            }
        });
        if named.is_empty() {
            let mut other_roles = Vec::new();
            panel.walk(&mut |n| {
                if n.name.contains(label.as_str()) || n.role == "label" {
                    other_roles.push(format!("{}:{:?}", n.role, n.name));
                }
            });
            problems.push(format!(
                "no control named {label:?} ({}); nodes of that name have the roles {other_roles:?}",
                anchor.key
            ));
        } else if !named.iter().any(|n| n.has(STATE_SHOWING)) {
            problems.push(format!(
                "every control named {label:?} is hidden ({})",
                anchor.key
            ));
        } else if FACTS.contains(&anchor.key) {
            // The row of the fact names it and states its value: the value is the label that
            // follows the name in the page's reading order.
            let stated = match anchor.key {
                "about.interface" => model.about.ui_provider.clone(),
                "about.session" => model.about.session.text(localizer),
                "about.window-manager" => model.about.window_manager.text(localizer),
                _ => model.about.language.clone(),
            };
            let value = if stated.is_empty() {
                localizer.text("ui-about-unknown")
            } else {
                stated
            };
            let want = format!("{label}: {value}");
            let states_its_value = named
                .iter()
                .any(|tag| tag.name == want && tag.has(STATE_SHOWING));
            if !states_its_value {
                problems.push(format!("no tag {want:?} shows the fact ({})", anchor.key));
            }
        }
        // A limit drawn as a box alone keeps its unit for a reader: the unit is in the
        // description of the stop its title names.
        let unit = match anchor.key {
            "layouts.min-width" | "layouts.min-height" => Some(localizer.text(
                tessera_ui::preferences::length_unit_message_on(model.general.terms),
            )),
            "layouts.max-count" => Some(localizer.text(tessera_i18n::ids::UI_UNIT_WINDOWS)),
            _ => None,
        };
        if let Some(unit) = unit {
            let shown: Vec<&Node> = named
                .iter()
                .copied()
                .filter(|n| n.has(STATE_SHOWING))
                .collect();
            if !shown.is_empty() && !shown.iter().any(|n| n.description.contains(&unit)) {
                let read: Vec<String> = shown
                    .iter()
                    .map(|n| format!("{}:{:?} described {:?}", n.role, n.name, n.description))
                    .collect();
                problems.push(format!(
                    "the unit {unit:?} describes no stop named {label:?} ({}): {read:?}",
                    anchor.key
                ));
            }
        }
    }
    let mut controls = Vec::new();
    panel.walk(&mut |n| {
        if (CONTROLS.contains(&n.role.as_str()) || n.role == "group") && !n.name.is_empty() {
            controls.push((n.role.clone(), n.name.clone()));
        }
    });
    assert!(
        problems.is_empty(),
        "[{look}] the {title:?} page: {problems:#?}; controls named on the page: {controls:?}"
    );
}

/// With the default `NotificationStyle::System` the HUD options are not offered: the overlay
/// switches are built hidden, so no switch carrying the HUD name may be showing to a reader.
pub fn assert_hud_switch_not_exposed(tree: &Node, localizer: &tessera_i18n::Localizer, look: &str) {
    let hud = localizer.text("ui-label-enables-layout-hud");
    let showing = tree
        .with_role("switch")
        .iter()
        .filter(|s| s.name == hud && s.has(STATE_SHOWING))
        .count();
    assert_eq!(
        showing, 0,
        "[{look}] the HUD switch {hud:?} is showing although notification_style is System"
    );
}
