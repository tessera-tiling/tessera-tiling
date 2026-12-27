// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_core::layout::LayoutId;
use tessera_i18n::{Localizer, shipped_locales};

use super::super::*;
use crate::toolkit::component::{Level, NodeKind, Symbol, Tree};

/// A notice keeps the layout its message names, so the card thumbnail draws that layout.
#[test]
fn a_notice_carries_the_layout_its_message_names() {
    let localizer = Localizer::with_locale("en");
    for layout in LayoutId::ALL {
        for message in [
            HudMessage::LayoutChanged(layout),
            HudMessage::LayoutChangedIn {
                layout,
                detail: "Work",
            },
            HudMessage::GeometryRejected { layout },
        ] {
            let notice = HudNotice::new(message, &localizer);
            assert_eq!(notice.layout, Some(layout), "{message:?}");
            assert_eq!(notice.text, hud_text(message, &localizer), "{message:?}");
        }
    }
    for message in [
        HudMessage::ScopeChanged("Global"),
        HudMessage::PermissionGranted,
    ] {
        assert_eq!(
            HudNotice::new(message, &localizer).layout,
            None,
            "{message:?}"
        );
    }
    assert_eq!(HudNotice::told(Level::Info, "saved").layout, None);
}

/// The card the tree tests read: a layout, the place it applies to and a window count.
fn card(localizer: &Localizer) -> HudNotice {
    HudNotice::layout_card(LayoutId::Grid, Some("DP-1"), Some(3), localizer)
}

/// The tree's texts by node id, as `localizer` words them.
fn read(tree: &Tree, localizer: &Localizer) -> std::collections::BTreeMap<String, String> {
    texts(tree, localizer)
        .map(|(node, text)| (node.id.to_string(), text))
        .collect()
}

/// What a reader hears of `notice`: who speaks, how bad it is, then the whole announcement.
fn said(notice: &HudNotice, localizer: &Localizer) -> String {
    let id = match notice.level {
        Level::Warning => "hud-spoken-warning",
        Level::Failure => "hud-spoken-error",
        _ => return notice.text.clone(),
    };
    localizer.text_with_pairs(id, &[("text", notice.text.clone())])
}

/// The core builds the tree a HUD surface receives from the notice alone: the card, the
/// thumbnail of its layout and the lines under it, in that order.
#[test]
fn the_core_builds_the_card_tree_from_the_notice() {
    let tree = Hud::tree(&card(&Localizer::with_locale("en")));
    let shown: Vec<(String, NodeKind)> = tree
        .nodes()
        .map(|node| (node.id.to_string(), node.kind))
        .collect();
    assert_eq!(
        shown,
        [
            ("hud/hud".to_owned(), NodeKind::Hud),
            ("hud/hud/mark".to_owned(), NodeKind::Diagram),
            ("hud/hud/preview:layout-grid".to_owned(), NodeKind::Preview),
            ("hud/hud/lines".to_owned(), NodeKind::Group),
            ("hud/hud/lines/title".to_owned(), NodeKind::Info),
            ("hud/hud/lines/detail".to_owned(), NodeKind::Info),
        ]
    );
}

/// The root of the tree carries the line a screen reader speaks, in each language the notice
/// is built in.
#[test]
fn the_root_text_is_what_the_notice_says_in_both_languages() {
    for locale in ["en", "pt-BR"] {
        let localizer = Localizer::with_locale(locale);
        let notices = [
            card(&localizer),
            HudNotice::layout_card(LayoutId::Bsp, Some("Work"), None, &localizer),
            HudNotice::layout_card(LayoutId::Tall, None, Some(1), &localizer),
            HudNotice::layout_card(LayoutId::Tall, None, None, &localizer),
            HudNotice::new(HudMessage::ScopeChanged("Mail"), &localizer),
            HudNotice::new(HudMessage::PermissionRevoked, &localizer),
            HudNotice::told(Level::Info, "Could not save the rule"),
        ];
        for notice in notices {
            let shown = read(&Hud::tree(&notice), &localizer);
            assert_eq!(shown["hud/hud"], said(&notice, &localizer), "{locale}");
        }
    }
}

/// A plain notice (an error, a warning) is a finished string: its tree has the text as title
/// and as summary, carries it verbatim, and has no thumbnail.
#[test]
fn a_plain_notice_builds_a_tree_with_its_text_and_no_preview() {
    let notice = HudNotice::told(Level::Info, "Não foi possível salvar {a regra}");
    let tree = Hud::tree(&notice);
    let shown: Vec<(String, NodeKind)> = tree
        .nodes()
        .map(|node| (node.id.to_string(), node.kind))
        .collect();
    assert_eq!(
        shown,
        [
            ("hud/hud".to_owned(), NodeKind::Hud),
            ("hud/hud/mark".to_owned(), NodeKind::Diagram),
            ("hud/hud/lines".to_owned(), NodeKind::Group),
            ("hud/hud/lines/title".to_owned(), NodeKind::Info),
        ]
    );
    assert!(tree.nodes().all(|node| node.miniature.is_none()));
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let shown = read(&tree, &localizer);
        assert_eq!(shown["hud/hud"], said(&notice, &localizer), "{locale}");
        assert_eq!(shown["hud/hud/lines/title"], notice.text, "{locale}");
    }
}

/// The tree is built once and reads in whatever language the localizer of the moment
/// speaks: a language switch resolves the same tree again and needs no new one.
#[test]
fn the_same_tree_reads_in_the_language_of_the_moment() {
    let english = Localizer::with_locale("en");
    let portuguese = Localizer::with_locale("pt-BR");
    let tree = Hud::tree(&card(&english));
    let before = tree.clone();

    let in_english = read(&tree, &english);
    let in_portuguese = read(&tree, &portuguese);
    assert_ne!(
        in_english, in_portuguese,
        "each language words the card itself"
    );
    assert_eq!(tree, before, "resolving changed the tree");
    assert_eq!(
        tree,
        Hud::tree(&card(&portuguese)),
        "the language is not in the tree"
    );

    let native = card(&portuguese);
    assert_eq!(in_portuguese["hud/hud"], said(&native, &portuguese));
    assert_eq!(
        in_portuguese["hud/hud/lines/title"],
        native.title.as_deref().unwrap()
    );
    assert_eq!(
        Some(&in_portuguese["hud/hud/lines/detail"]),
        native.detail.as_ref()
    );
}

/// No text of the tree is left unresolved in any shipped locale: a message id missing from
/// a catalog renders as its own id and fails here.
#[test]
fn every_text_of_the_tree_reads_in_every_shipped_locale() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for notice in [
            card(&localizer),
            HudNotice::new(HudMessage::PermissionGranted, &localizer),
            HudNotice::told(Level::Info, "Finished text"),
        ] {
            let tree = Hud::tree(&notice);
            for (node, text) in texts(&tree, &localizer) {
                let id = &node.text.as_ref().expect("the node carries text").id;
                assert!(!text.is_empty(), "{id} is empty in {locale}");
                assert_ne!(&text, id, "{id} is not translated in {locale}");
            }
        }
    }
}

/// The lines of the tree read as what the notice draws, so a surface drawing the tree shows
/// what the notice says.
#[test]
fn the_lines_of_the_tree_read_as_what_the_notice_draws() {
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let notice = card(&localizer);
        let shown = read(&Hud::tree(&notice), &localizer);
        assert_eq!(
            shown["hud/hud/lines/title"],
            notice.title.as_deref().unwrap(),
            "{locale}"
        );
        assert_eq!(
            Some(shown["hud/hud/lines/detail"].as_str()),
            notice.detail.as_deref(),
            "{locale}"
        );
        assert_eq!(shown["hud/hud"], said(&notice, &localizer), "{locale}");
    }
}

#[test]
fn new_version_notice_offers_only_the_advertised_release() {
    let localizer = Localizer::with_locale("en");
    let notice = HudNotice::new(
        HudMessage::NewVersion {
            version: "2.0.0-alpha.10",
            running: "2.0.0-alpha.7",
        },
        &localizer,
    );
    assert!(!notice.unasked);
    assert!(notice.text.contains("2.0.0-alpha.10"));
    assert!(notice.text.contains("2.0.0-alpha.7"));
    let (button, None) = notice.actions.expect("release notes button") else {
        panic!("unexpected second action");
    };
    assert_eq!(button.label.resolve(&localizer), "See what is new");
    assert_eq!(
        button.action,
        crate::tray::TrayAction::NewVersionNotes("2.0.0-alpha.10".into())
    );
}

/// A warning and a failure lead with a sign of their own shape, and a reader hears who speaks
/// and how bad it is before the announcement, in every language. Good news has no sign.
#[test]
fn a_card_shows_and_says_how_bad_its_news_is() {
    let sign = |notice: &HudNotice| {
        let tree = Hud::tree(notice);
        crate::toolkit::hud::HudParts::of(&tree)
            .expect("the tree of a notice")
            .sign()
    };
    for locale in shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        let mut good = HudNotice::told(Level::Info, "saved");
        good.unasked = true;
        let bad = HudNotice::new(HudMessage::IgnoredSettings(2), &localizer);
        let worse = HudNotice::new(HudMessage::SizesUnsaved, &localizer);
        assert_eq!(sign(&good), None);
        assert_eq!(sign(&bad), Some(Level::Warning));
        assert_eq!(sign(&worse), Some(Level::Failure));
        let plain = |text: &str| text.replace(['\u{2068}', '\u{2069}'], "");
        let lead = |notice: &HudNotice| {
            let spoken = plain(&spoken_text(&Hud::tree(notice), &localizer));
            let lead = spoken
                .strip_suffix(plain(&notice.text).as_str())
                .unwrap_or_else(|| panic!("{locale}: {spoken}"));
            assert!(lead.starts_with("Tessera"), "{locale}: {spoken}");
            lead.to_owned()
        };
        assert!(
            lead(&good) != lead(&bad) && lead(&bad) != lead(&worse),
            "{locale}"
        );
    }
}

/// The answer to a shortcut comes with every press, and a text that names Tessera needs no name.
#[test]
fn an_answer_and_news_that_names_tessera_are_said_as_they_stand() {
    let localizer = Localizer::with_locale("en");
    let mut named = HudNotice::told(Level::Info, "Tessera is up to date");
    named.unasked = true;
    for notice in [card(&localizer), named] {
        assert_eq!(spoken_text(&Hud::tree(&notice), &localizer), notice.text);
    }
}

/// The system draws its notification without the sign: an error says so with its first word.
#[test]
fn a_system_notification_names_an_error() {
    let localizer = Localizer::with_locale("en");
    let body = |notice: &HudNotice| {
        let tree = crate::toolkit::tray::notification_of("Tessera", notice);
        let (_, body) = crate::toolkit::tray::notification_text(&tree, &localizer).unwrap();
        body.replace(['\u{2068}', '\u{2069}'], "")
    };
    let failed = HudNotice::new(HudMessage::SizesUnsaved, &localizer);
    assert_eq!(body(&failed), format!("Error: {}", failed.text));
    let warned = HudNotice::new(HudMessage::IgnoredSettings(2), &localizer);
    assert_eq!(
        body(&warned),
        warned.text.replace(['\u{2068}', '\u{2069}'], "")
    );
}

/// The card draws who speaks once: on the thumbnail, or beside the text when it has none.
#[test]
fn every_card_has_the_mark_of_tessera_once() {
    let localizer = Localizer::with_locale("en");
    for notice in [card(&localizer), HudNotice::told(Level::Info, "saved")] {
        let marks = Hud::tree(&notice)
            .nodes()
            .filter(|node| node.symbol == Some(Symbol::BrandMark))
            .count();
        assert_eq!(marks, 1, "{notice:?}");
    }
}

/// The text without the isolation marks that surround a value.
fn plain(text: &str) -> String {
    text.replace(['\u{2068}', '\u{2069}'], "")
}

/// A layout card, an answer to a command, each level nobody asked for, a question and the card of
/// a window session.
fn every_card(localizer: &Localizer) -> Vec<(bool, crate::toolkit::component::Tree)> {
    use crate::hud::{Hud, NoticeAction};
    let unasked = |message| {
        let mut notice = HudNotice::new(message, localizer);
        notice.unasked = true;
        (true, Hud::tree(&notice))
    };
    let mut question = HudNotice::new(HudMessage::WindowCount(2), localizer);
    question.actions = Some((
        NoticeAction {
            label: crate::toolkit::component::TextRef::verbatim("Open".to_owned()),
            action: crate::tray::TrayAction::SessionCard(crate::working_set::CardEvent::Close),
        },
        None,
    ));
    let session = crate::working_set::Card {
        title: "Work".into(),
        placed: 1,
        total: 2,
        lines: vec!["Mail".into()],
        action: Some("Cancel".into()),
        close: None,
        speak: true,
    };
    let layout = HudNotice::layout_card(LayoutId::Tall, Some("Desk"), Some(3), localizer);
    vec![
        (false, Hud::tree(&layout)),
        (
            false,
            Hud::tree(&HudNotice::new(HudMessage::TilingSwitched(true), localizer)),
        ),
        unasked(HudMessage::WindowCount(3)),
        unasked(HudMessage::IgnoredSettings(1)),
        unasked(HudMessage::SizesUnsaved),
        (true, Hud::tree(&question)),
        (false, session.tree()),
    ]
}

/// The badge says who speaks to the eye, so no line repeats the name; a reader still hears it
/// first in a notice nobody asked for.
#[test]
fn no_line_of_a_card_is_only_the_name_and_an_unasked_notice_still_says_it() {
    use crate::hud::{spoken_text, texts};
    for locale in tessera_i18n::shipped_locales() {
        let localizer = Localizer::with_locale(locale);
        for (named, tree) in every_card(&localizer) {
            let lines: Vec<String> = texts(&tree, &localizer)
                .filter(|(node, _)| node.id != tree.root().id)
                .map(|(_, text)| plain(&text))
                .collect();
            assert!(!lines.is_empty(), "{locale}: the card has lines");
            for line in &lines {
                assert_ne!(line.trim(), crate::APP_NAME, "{locale}: {lines:?}");
            }
            let said = plain(&spoken_text(&tree, &localizer));
            assert!(
                !named || said.starts_with(crate::APP_NAME),
                "{locale}: {said}"
            );
        }
    }
}

#[test]
fn every_card_has_one_brand_mark() {
    use crate::toolkit::component::Symbol;
    let localizer = Localizer::with_locale("en");
    for (_, tree) in every_card(&localizer) {
        let marks = tree
            .nodes()
            .filter(|node| node.symbol == Some(Symbol::BrandMark))
            .map(|node| (node.id.to_string(), node.text.is_none()));
        assert_eq!(
            marks.collect::<Vec<_>>(),
            [("hud/hud/mark".to_owned(), true)]
        );
    }
}
