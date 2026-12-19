// SPDX-License-Identifier: GPL-3.0-or-later
//! The About identity card and the Session card are the nodes of the core tree: each fact of
//! the environment and of the snapshot shows the text the tree gives it, in the order the tree
//! declares, and the libadwaita look draws them without a palette of its own.
//!
//! It needs a display, never `:0`:
//! the `x11` live session runs `cargo test -p tessera-ui-adwaita --test preferences -- about::environment_chips --test-threads=1`.

use crate::support;

use std::rc::Rc;

use crate::support::{find_named, looks, settle};
use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_settings::Settings;
use tessera_ui::PreferencesModel;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::pages::about::page;
use tessera_ui::preferences::{AboutPaneModel, AboutState, SessionKind, WindowManagerId};
use tessera_ui::toolkit::component::{NodeKind, NodeState, TreeNode};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui_gtk_toolkit::present_preferences;

/// The classes the plain look's own palette gives the card (the tinted chip, the brand tile and
/// the brand-coloured chip); a libadwaita page takes its colours from the system.
/// (`tessera-about-mark` is added by the shared factory for the mark widget, with no adwaita CSS.)
const LOCAL_PALETTE_CLASSES: [&str; 2] = ["tessera-tag", "tessera-tag-brand"];

fn environment() -> AboutPaneModel {
    AboutPaneModel {
        ui_provider: "GTK 4 · libadwaita".into(),
        toolkit_version: String::new(),
        session: SessionKind::desktop(Some("GNOME"), Some("wayland")),
        window_manager: WindowManagerId::GnomeShell,
        language: "English".into(),
    }
}

/// The model the card is opened with: the environment, and a snapshot of two monitors.
fn model(locale: &str, about: AboutPaneModel) -> PreferencesModel {
    let mut model =
        PreferencesModel::from_config(Settings::default(), &Localizer::with_locale(locale));
    model.active_tab = SectionId::About;
    model.about = about;
    model.debug.diagnostic_summary = Some(tessera_ui::preferences::DiagnosticSummary {
        layout: tessera_core::layout::LayoutId::Wide,
        scope: tessera_ui::ScopeChoice::AllOutputs,
        arrangement: tessera_ui::ArrangementChoice::Shared,
        main_pane_count: 1,
        main_pane_ratio: 0.5,
        outputs: vec!["DP-1".into(), "HDMI-1".into()],
        window_count: 3,
        managed_window_count: 3,
        tiling_enabled: true,
        divergences: vec![],
        geometry_outcomes: vec![],
        missing_operations: vec![],
        observation_failures: vec![],
        workspace_layout_warnings: vec![],
        workspace_assignment_diagnostics: vec![],
        config_warnings: vec![],
    });
    model
}

/// The page the core declares for `model`.
fn declared(model: &PreferencesModel, localizer: &Rc<Localizer>) -> TreeNode {
    let content = NodeId::root(Surface::Preferences)
        .child("window")
        .child("content");
    page(
        &content,
        &AboutState::new(model.clone(), Rc::clone(localizer)),
        model,
    )
}

/// The rows of a card of the page, each as the title the tree gives it and the text its value
/// shows: the data the session reported, else the catalog words of the node.
fn rows(card: &TreeNode, localizer: &Localizer) -> Vec<(String, String)> {
    card.children
        .iter()
        .filter(|node| node.kind == NodeKind::ListRow)
        .map(|row| {
            let title = row.text.as_ref().expect("a row has a title");
            let value = &row.children[0];
            let shown = match &value.state {
                NodeState::Text(data) => data.clone(),
                _ => value
                    .text
                    .as_ref()
                    .expect("a value says what it is")
                    .resolve(localizer),
            };
            (title.resolve(localizer), shown)
        })
        .collect()
}

/// The labels under `root`, in tree order, as their texts.
fn label_texts(root: &gtk4::Widget) -> Vec<String> {
    let mut texts = Vec::new();
    support::texts_under(root, &mut texts);
    texts
}

/// The page of the About section of `window`.
fn page_of(window: &gtk4::ApplicationWindow) -> gtk4::Widget {
    let stack = support::find_stack_with(window.upcast_ref(), "about").expect("the section stack");
    stack.set_visible_child_name("about");
    settle();
    stack.child_by_name("about").expect("the About page")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn each_fact_shows_the_value_the_tree_gives_it() {
    crate::support::synced(|| {
        let mut departures = Vec::new();
        for (style, look) in looks() {
            for locale in ["en", "pt-BR"] {
                gtk4::init().expect("GTK display is available");
                let app = support::application(format!(
                    "app.tesseratiling.test.aboutChips.{style}.{locale}"
                ));
                let model = model(locale, environment());
                let window = present_preferences(&app, &*look, &model, Rc::new(|_| {}));
                window.present();
                settle();
                support::settle_for(10, std::time::Duration::from_millis(50));

                let localizer = Rc::new(Localizer::with_locale(locale));
                let tree = declared(&model, &localizer);
                let identity = tree
                    .children
                    .iter()
                    .find(|card| card.id == tree.id.keyed("card", "identity"))
                    .expect("the identity card");
                let session = tree
                    .children
                    .iter()
                    .find(|group| group.id == tree.id.keyed("group", "session"))
                    .and_then(|group| {
                        group
                            .children
                            .iter()
                            .find(|card| card.id == group.id.child("card"))
                    })
                    .expect("the Session card");
                let page = page_of(&window);
                let shown = label_texts(&page);

                for (title, value) in rows(identity, &localizer)
                    .into_iter()
                    .chain(rows(session, &localizer))
                {
                    if !shown.contains(&value) {
                        departures.push(format!(
                            "{style} {locale}: the page lacks {value:?} for {title:?}"
                        ));
                    }
                }
                let places: Vec<Option<usize>> = rows(identity, &localizer)
                    .iter()
                    .map(|(_, value)| shown.iter().position(|text| text == value))
                    .collect();
                if !places
                    .iter()
                    .flatten()
                    .zip(places.iter().flatten().skip(1))
                    .all(|(before, after)| before < after)
                {
                    departures.push(format!(
                        "{style} {locale}: the facts leave the order of the tree: {places:?}"
                    ));
                }

                let root: gtk4::Widget = window.clone().upcast();
                for (anchor, value) in [
                    ("about.interface", "GTK 4 · libadwaita".to_owned()),
                    ("about.session", "GNOME · Wayland".to_owned()),
                    (
                        "about.window-manager",
                        localizer.text("ui-about-gnome-shell-extension"),
                    ),
                    ("about.language", "English".to_owned()),
                ] {
                    let Some(fact) = find_named(&root, anchor) else {
                        departures.push(format!("{style} {locale}: no widget named {anchor}"));
                        continue;
                    };
                    let mut texts = Vec::new();
                    support::texts_under(&fact, &mut texts);
                    if let Some(label) = fact.downcast_ref::<gtk4::Label>() {
                        texts.push(label.text().to_string());
                    }
                    if fact.find_property("subtitle").is_some()
                        && let Some(subtitle) = fact.property::<Option<String>>("subtitle")
                    {
                        texts.push(subtitle);
                    }
                    if !texts.contains(&value) {
                        departures.push(format!(
                            "{style} {locale}: {anchor} does not carry {value:?}: {texts:?}"
                        ));
                    }
                }
                window.close();
            }
        }
        assert!(
            departures.is_empty(),
            "the facts depart from the tree:\n{}",
            departures.join("\n")
        );
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_fact_the_session_did_not_report_shows_the_words_of_the_tree() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app = support::application(format!("app.tesseratiling.test.aboutBlank.{style}"));
            let model = model("en", AboutPaneModel::default());
            let window = present_preferences(&app, &*look, &model, Rc::new(|_| {}));
            window.present();
            settle();

            let unknown = crate::support::en("ui-about-unknown");
            let shown = label_texts(&page_of(&window));
            let count = shown.iter().filter(|text| **text == unknown).count();
            assert_eq!(
                count, 4,
                "{style}: each of the four facts says it was not reported: {shown:?}"
            );
            window.close();
        }
    })
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_version_line_opens_without_a_selection() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            gtk4::init().expect("GTK display is available");
            let app = support::application(format!("app.tesseratiling.test.aboutVersion.{style}"));
            let model = model("en", environment());
            let window = present_preferences(&app, &*look, &model, Rc::new(|_| {}));
            window.present();
            settle();
            support::settle_for(10, std::time::Duration::from_millis(50));

            let root: gtk4::Widget = window.clone().upcast();
            let version = find_named(&root, "about.version")
                .and_then(|widget| widget.downcast::<gtk4::Label>().ok())
                .unwrap_or_else(|| panic!("{style}: the version label"));
            let english = Rc::new(crate::support::en_localizer());
            let line = declared(&model, &english)
                .children
                .iter()
                .find(|card| card.id.key("card") == Some("identity"))
                .and_then(|card| find_key(card, "line", "0"))
                .and_then(|line| line.text.clone())
                .expect("the version line")
                .resolve(&english);
            assert_eq!(version.text(), line, "{style}: the tree's version line");
            assert_eq!(
                version.selection_bounds(),
                None,
                "{style}: the version line opens without a selection"
            );
            window.close();
        }
    })
}

/// The libadwaita page draws the card with the colours of the system: none of the classes the
/// plain look's palette gives the chips and the brand tile is on the page.
#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_libadwaita_page_has_no_palette_of_its_own() {
    crate::support::synced(|| {
        for (style, look) in looks() {
            if style != "adwaita" {
                continue;
            }
            gtk4::init().expect("GTK display is available");
            let app = support::application("app.tesseratiling.test.aboutPalette");
            let model = model("en", environment());
            let window = present_preferences(&app, &*look, &model, Rc::new(|_| {}));
            window.present();
            settle();
            support::settle_for(10, std::time::Duration::from_millis(50));

            let page = page_of(&window);
            let mut local = Vec::new();
            support::walk(&page, &mut |widget| {
                for class in LOCAL_PALETTE_CLASSES {
                    if widget.has_css_class(class) {
                        local.push(format!("{} has {class}", widget.widget_name()));
                    }
                }
            });
            assert!(local.is_empty(), "{style}: a local palette: {local:?}");
            window.close();
        }
    })
}
fn find_key<'a>(node: &'a TreeNode, key: &str, value: &str) -> Option<&'a TreeNode> {
    if node.id.key(key) == Some(value) {
        return Some(node);
    }
    node.children
        .iter()
        .find_map(|child| find_key(child, key, value))
}
