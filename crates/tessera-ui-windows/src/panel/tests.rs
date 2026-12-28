// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn a_contrast_theme_gives_the_panel_its_colours() {
    let night = ContrastTheme {
        window: 0x0000_0000,
        window_text: 0x00ff_ffff,
        highlight: 0x00fd_b4d6,
        highlight_text: 0x0052_1f2b,
        gray_text: 0x00b3_a6a6,
    };
    assert_eq!(
        contrast(night),
        Contrast {
            ground: [0; 3],
            text: [255; 3],
            soft: [255; 3],
            line: 1,
            accent: Some(([0xd6, 0xb4, 0xfd], [0x2b, 0x1f, 0x52])),
        }
    );
}

#[test]
fn panel_centers_caps_and_stretches_the_edit_button() {
    use windows_reactor::{
        component,
        test::{
            ComponentHost, ObjectType, PropertyId, PropertyValue, RecordingAdapter, RelationId,
        },
    };
    let panel = tessera_ui_test_support::conformance::guide::fixture("dark");
    let scene = panel.scene(&[]);
    let names = panel.bands.iter().map(|b| b.cards.len()).sum::<usize>();
    let caps = scene
        .cells
        .iter()
        .filter(|c| c.fill.is_some() && !c.text.is_empty() && !c.edit)
        .count();
    assert!(caps > 0);
    let badged = |c: &&tessera_ui::panel::Cell| c.plan().is_some_and(|plan| plan.badge.is_some());
    let badges = scene.cells.iter().filter(badged).count();
    let input = Input {
        scene,
        card_names: card_names(&panel),
        title: panel.title,
        result: Arc::default(),
        area: None,
        before: 0,
    };
    let host = ComponentHost::mount(
        RecordingAdapter::new(),
        [component::<Window>("panel", input)],
    );
    let graph = host.runtime().graph();
    let aligned = |id, property, value: &str| {
        graph.properties(id).unwrap_or_default().iter().any(|p| {
            p.id == property
                && matches!(&p.value, PropertyValue::Enum {variant,..} if *variant == value)
        })
    };
    // The badge has a window of its own.
    let badge = ComponentHost::mount(
        RecordingAdapter::new(),
        [component::<PanelBadge>(
            "badge",
            PanelBadgeInput {
                bounds: (0, 0, 50, 50),
                ended: Arc::default(),
            },
        )],
    );
    let marks = [&host, &badge].map(|host| {
        let graph = host.runtime().graph();
        let known = |id| graph.properties(id).unwrap_or_default();
        graph
            .objects()
            .filter(|&id| {
                let mut known = known(id).iter();
                known.any(|p| format!("{:?}", p.value).contains("BrandMark"))
            })
            .count()
    });
    assert_eq!(marks, [0, 1], "one badge, in its own window");
    let button = graph
        .objects()
        .find(|&id| graph.kind(id) == Some(ObjectType::Button))
        .unwrap();
    assert!(aligned(button, PropertyId::HorizontalAlignment, "Stretch"));
    assert!(aligned(button, PropertyId::VerticalAlignment, "Stretch"));
    assert!(aligned(
        button,
        PropertyId::VerticalContentAlignment,
        "Center"
    ));
    let semibold = graph.objects().filter(|&id| {
        graph.kind(id) == Some(ObjectType::TextBlock)
            && graph.properties(id).unwrap_or_default().iter().any(|p| {
                p.id == PropertyId::FontWeight && matches!(&p.value,
                    PropertyValue::FontWeight(weight) if *weight == windows_reactor::FontWeight::SEMI_BOLD)
            })
    }).count();
    assert_eq!(semibold, caps + names + 1);
    let label = graph.child(button, RelationId::Content).unwrap();
    assert!(aligned(label, PropertyId::TextAlignment, "Center"));
    let centered = graph
        .objects()
        .filter(|&id| {
            graph.kind(id) == Some(ObjectType::TextBlock)
                && aligned(id, PropertyId::TextAlignment, "Center")
        })
        .count();
    assert_eq!(centered, caps + badges + 1);
}
