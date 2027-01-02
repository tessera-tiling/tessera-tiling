// SPDX-License-Identifier: Elastic-2.0
//! The Pro section in the core navigation: its key pictogram, and its caption and label read
//! again in each language, and the search rows of the licence status.

use tessera_i18n::Localizer;
use tessera_pro::preferences::GROUP;
use tessera_pro::preferences::pro::SECTION;

use crate::registered;

/// The shell tree holds message ids, so the same tree reads "Pro" and "Activate" in English and
/// "Pro" and "Ativar" in Portuguese, and the shown section stays checked.
#[test]
fn the_navigation_relocalizes_its_pro_caption_and_activate_label() {
    tessera_pro::i18n::register();
    registered();
    use tessera_ui::preferences::pages::{nav, shell};
    use tessera_ui::toolkit::component::NodeState;

    let tree = shell::shell_with(|_| true, SECTION, None, &shell::ShellOptions::default());
    let caption = tree
        .get(&nav::list_id().keyed("group", tessera_pro::i18n::ids::UI_NAV_LABEL_PRO.as_str()))
        .expect("the Pro group has a caption");
    let activate = tree.get(&nav::item_id(SECTION)).unwrap();
    assert_eq!(activate.state, NodeState::Checked(true));
    for (locale, pro, label) in [("en", "Pro", "Activate"), ("pt-BR", "Pro", "Ativar")] {
        let localizer = Localizer::with_locale(locale);
        assert_eq!(caption.text.as_ref().unwrap().resolve(&localizer), pro);
        assert_eq!(activate.text.as_ref().unwrap().resolve(&localizer), label);
    }
    assert_eq!(GROUP.title(&Localizer::with_locale("pt-BR")), "Pro");
}

#[test]
fn the_activate_section_shows_a_key() {
    registered();
    assert_eq!(SECTION.glyph(), Some("⚿"));
    assert_eq!(
        SECTION.icon_name(),
        "app.tesseratiling.Tessera-pro-symbolic"
    );
}

/// The Pro page draws the key field and Activate while no licence is stored, and Remove only
/// while one is: the search offers the same Pro rows the page draws.
#[test]
fn the_offered_search_lists_the_pro_rows_of_the_licence_status() {
    registered();
    use tessera_pro::access::{FeatureAccess, FreeReason, ProStatus};

    let localizer = Localizer::with_locale("en");
    let anchors = |status: ProStatus| -> Vec<String> {
        let mut model = tessera_ui::PreferencesModel::new(&localizer);
        tessera_pro::preferences::set_access(&mut model, &FeatureAccess::offered(status));
        tessera_ui::preferences::navigation::build_search_index(&localizer)
            .offered(&model)
            .entries()
            .iter()
            .filter(|entry| entry.section == SECTION)
            .map(|entry| entry.anchor.clone())
            .collect()
    };

    assert_eq!(
        anchors(ProStatus::Free(FreeReason::Absent)),
        ["pro.activate", "pro.buy", "pro.recover"]
    );
    assert_eq!(
        anchors(ProStatus::Licensed { holder: None }),
        ["pro.remove", "pro.recover"]
    );
}

#[test]
fn every_pro_section_ships_its_icon() {
    for descriptor in tessera_pro::preferences::SECTIONS {
        let icon = tessera_pro::preferences::ICONS
            .icon(descriptor.icon_name)
            .unwrap_or_else(|| panic!("{} ships no icon", descriptor.slug));
        assert!(icon.svg.starts_with(b"<svg") || icon.svg.starts_with(b"<?xml"));
        if descriptor.slug == "agents" {
            assert_eq!(icon.sf_symbol, None);
            assert_eq!(descriptor.glyph, None);
            assert_eq!(icon.glyph, "\u{E99A}");
            let svg = std::str::from_utf8(icon.svg).expect("SVG text");
            assert!(svg.contains(r#"fill="currentColor""#));
            assert!(!svg.contains("stroke"));
            // The iced interface reads only these commands.
            let path = svg.split(" d=\"").nth(1).expect("one path");
            let path = path.split('"').next().expect("the end of the path");
            for word in path.split(' ').filter(|word| word.parse::<f32>().is_err()) {
                assert!(["M", "L", "A", "Z"].contains(&word), "{word}");
            }
        } else {
            assert!(icon.sf_symbol.is_some_and(|name| !name.is_empty()));
        }
        assert!(!icon.glyph.is_empty());
    }
}
