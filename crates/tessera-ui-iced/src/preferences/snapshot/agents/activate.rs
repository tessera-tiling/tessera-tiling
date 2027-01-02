// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::preferences::tests::host_with_pages;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::assert_only_selected;
use tessera_ui_test_support::test_support::extension::{FAKE_ICONS, navigation_fixture};

#[rstest::rstest]
#[case::light_1x(false, 1)]
#[case::light_2x(false, 2)]
#[case::dark_1x(true, 1)]
#[case::dark_2x(true, 2)]
fn activate_has_its_declared_icon_and_is_the_only_painted_selection(
    #[case] dark: bool,
    #[case] scale: u32,
) {
    let pages = navigation_fixture::register();
    let mut model = tessera_ui::PreferencesModel::new(&tessera_i18n::Localizer::with_locale("en"));
    navigation_fixture::update(&mut model, true);
    let activate = SectionId::from_id("pro").expect("registered Activate page");
    let agents = SectionId::from_id("agents").expect("registered Agents page");
    let sink = Rc::default();
    let mut host = host_with_pages(model, Rc::clone(&sink), pages);
    host.set_dark(dark);
    host.open(agents);
    host.open(activate);
    host.resized(1120, 780);
    let items = sink.borrow();
    assert_only_selected(
        activate,
        items.iter().filter_map(|item| match &item.widget {
            Widget::Tab { open, .. } => Some((nav::section_of(&item.id)?, *open)),
            _ => None,
        }),
    );
    let (fill, ..) = DrawnValues::iced_navigation_paint(true).expect("selected navigation paint");
    let [r, g, b, _] = crate::surface_draw::role(fill, dark).into_rgba8();
    let wanted = [r, g, b];
    let mut painted = Vec::new();
    for mut tab in items
        .iter()
        .filter(|item| matches!(item.widget, Widget::Tab { .. }))
        .cloned()
    {
        let section = nav::section_of(&tab.id).expect("navigation section");
        tab.frame.0 = 0;
        tab.frame.1 = 0;
        let Widget::Tab { icon, row, .. } = &tab.widget else {
            unreachable!()
        };
        let pixels = render_scaled(
            std::slice::from_ref(&tab),
            (tab.frame.2, tab.frame.3),
            dark,
            None,
            scale,
        );
        let width = tab.frame.2 * scale;
        let x = row.padding.inline / 2 * scale;
        let y = tab.frame.3 / 2 * scale;
        let at = (y * width + x) as usize * 4;
        if pixels[at..at + 3]
            .iter()
            .zip(wanted)
            .all(|(found, wanted)| found.abs_diff(wanted) <= 3)
        {
            painted.push(section);
        }
        if section == activate {
            let Some(crate::surface_draw::TabIcon::Svg(svg)) = icon else {
                panic!("Activate has no declared SVG");
            };
            assert_eq!(*svg, FAKE_ICONS.icons[0].svg);
            check_icon(&pixels, width, row.padding.inline * scale, scale, false);
        }
    }
    assert_eq!(
        painted,
        [activate],
        "painted selected rows, dark={dark}, scale={scale}"
    );
}
