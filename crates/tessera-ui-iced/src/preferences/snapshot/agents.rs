// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

mod activate;

/// Exercise the fixture by default. A parity run supplies the shipped SVG through
/// TESSERA_ROBOT_SVG without linking a product extension.
#[test]
fn selected_agents_icon_at_both_scales() {
    use tessera_ui::extension::{IconBundle, register_icons};
    use tessera_ui_test_support::conformance::assert_only_selected;
    use tessera_ui_test_support::test_support::extension::{FAKE_ICONS, navigation_fixture};

    let mut icon = FAKE_ICONS.icons[0];
    let artwork = std::env::var_os("TESSERA_ROBOT_SVG");
    if let Some(path) = &artwork {
        icon.svg = std::fs::read(path).expect("read robot").leak();
        register_icons(IconBundle {
            icons: Box::leak(Box::new([icon])),
        })
        .expect("isolated registry");
    }
    let pages = navigation_fixture::register();
    let mut model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    navigation_fixture::update(&mut model, true);
    let sink = Rc::default();
    let mut host = super::super::tests::host_with_pages(model, Rc::clone(&sink), pages);
    for (slug, dark) in [
        ("pro", false),
        ("pro", true),
        ("agents", false),
        ("agents", true),
    ] {
        let section = SectionId::from_id(slug).expect("a registered page");
        host.set_dark(dark);
        host.open(section);
        host.resized(1120, 780);
        let items = sink.borrow();
        assert_only_selected(
            section,
            items.iter().filter_map(|item| {
                let Widget::Tab { open, .. } = &item.widget else {
                    return None;
                };
                Some((nav::section_of(&item.id)?, *open))
            }),
        );
        let mut tab = items
            .iter()
            .find(|item| item.id == nav::item_id(section))
            .unwrap()
            .clone();
        tab.frame.0 = 0;
        tab.frame.1 = 0;
        let Widget::Tab {
            icon: Some(crate::surface_draw::TabIcon::Svg(svg)),
            row,
            ..
        } = &tab.widget
        else {
            panic!("missing SVG of {slug}");
        };
        assert_eq!(*svg, icon.svg);
        for scale in [1, 2] {
            let pixels = render_scaled(
                std::slice::from_ref(&tab),
                (tab.frame.2, tab.frame.3),
                dark,
                None,
                scale,
            );
            check_icon(
                &pixels,
                tab.frame.2 * scale,
                row.padding.inline * scale,
                scale,
                artwork.is_some(),
            );
        }
    }
}

fn check_icon(pixels: &[u8], width: u32, left: u32, scale: u32, robot: bool) {
    let width = width as usize;
    let scale = scale as usize;
    let left = left as usize;
    let right = left + 16 * scale;
    let rgb = |index: usize| &pixels[index * 4..][..3];
    let fill = rgb(pixels.len() / 8 / width * width + width - 1 - left / 2);
    let contrast = |index| {
        rgb(index)
            .iter()
            .zip(fill)
            .map(|(a, b)| a.abs_diff(*b))
            .max()
            .unwrap()
    };
    let indices = 0..pixels.len() / 4;
    let text = indices
        .clone()
        .filter(|i| (right..width - left).contains(&(i % width)))
        .max_by_key(|i| contrast(*i))
        .unwrap();
    assert!(contrast(text) > 40);
    let threshold = contrast(text) / 3;
    let ink: Vec<_> = indices
        .filter(|i| (left..right).contains(&(i % width)) && contrast(*i) > threshold)
        .collect();
    let solid = ink
        .iter()
        .copied()
        .max_by_key(|i| contrast(*i))
        .expect("visible icon");
    assert!(
        rgb(solid)
            .iter()
            .zip(rgb(text))
            .all(|(a, b)| a.abs_diff(*b) <= 24)
    );
    let extent = |axis: fn(usize, usize) -> usize| {
        let values = ink.iter().map(|i| axis(*i, width));
        values.clone().max().unwrap() - values.min().unwrap() + 1
    };
    // The fixture is a quarter disc filling the canvas. The robot occupies
    // 21 by 17.3 units of the 24-unit grid.
    let (w, h) = if robot { (14, 12) } else { (16, 16) };
    assert!(extent(|i, w| i % w).abs_diff(w * scale) <= 1);
    assert!(extent(|i, w| i / w).abs_diff(h * scale) <= 2);
    let limit = if robot { 120 } else { 230 };
    assert!(ink.len() < limit * scale * scale, "solid placeholder");
}
