// SPDX-License-Identifier: GPL-3.0-or-later
//! What the small controls draw in each appearance: a monitor of the map is a box and not a pill,
//! a muted tag has the ink of the prototype while a note follows the system with readable
//! contrast, a tag may ask for the text ink, and a key cap is a veil over its card.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::cell::Cell;
    use std::rc::Rc;
    use std::sync::Arc;

    use block2::StackBlock;
    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAccessibilityHighContrastAqua,
        NSAppearanceNameAccessibilityHighContrastDarkAqua, NSAppearanceNameAqua,
        NSAppearanceNameDarkAqua, NSBox, NSColor, NSColorSpace, NSTextField, NSView,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesModel};
    use tessera_ui::toolkit::component::{Level, Look, NodeKind, TagTone, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::LayoutSpec;
    use tessera_ui::toolkit::names::Color;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::{Design, PreferencesHost};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::peers::AppKitFactory;

    use crate::common::find_view;
    use crate::new_pages::find_all;

    /// The sRGB bytes and the opacity in percent of `color` in the light and the dark appearance.
    fn drawn(color: &NSColor) -> [[i32; 4]; 2] {
        // SAFETY: the appearance name statics are valid on macOS.
        unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] }.map(|name| {
            let got = Cell::new([0; 4]);
            NSAppearance::appearanceNamed(name)
                .expect("a system appearance")
                .performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                    let color = color
                        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                        .expect("an sRGB color");
                    #[allow(clippy::cast_possible_truncation)]
                    let byte = |value: f64| (value * 255.0).round() as i32;
                    #[allow(clippy::cast_possible_truncation)]
                    let percent = (color.alphaComponent() * 100.0).round() as i32;
                    got.set([
                        byte(color.redComponent()),
                        byte(color.greenComponent()),
                        byte(color.blueComponent()),
                        percent,
                    ]);
                }));
            got.get()
        })
    }

    /// The realized view of `nodes`, under one group.
    fn realize(nodes: Vec<TreeNode>) -> (Realizer<AppKitFactory>, Retained<NSView>) {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let root = NodeId::root(Surface::Preferences);
        let tree = Tree::new(TreeNode::new(root.clone(), NodeKind::Group).with_children(nodes))
            .expect("the parts under the root");
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::MacOs),
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("containers need no frame");
        let view = realizer
            .factory()
            .view_of(&root)
            .expect("the root has a peer");
        (realizer, view)
    }

    fn ink_of(view: &NSView, text: &str) -> Retained<NSColor> {
        find_view(view, &|view| {
            view.downcast_ref::<NSTextField>()
                .is_some_and(|field| field.stringValue().to_string() == text)
        })
        .and_then(|view| {
            view.downcast_ref::<NSTextField>()
                .and_then(NSTextField::textColor)
        })
        .unwrap_or_else(|| panic!("a coloured label shows {text}"))
    }

    fn part(name: &'static str, kind: NodeKind, look: Look) -> TreeNode {
        TreeNode::new(NodeId::root(Surface::Preferences).child(name), kind)
            .with_text(TextRef::verbatim(name))
            .with_look(look)
    }

    fn a_muted_tag_uses_prototype_ink_and_a_note_follows_the_system() {
        let (_realizer, view) = realize(vec![
            part("tag", NodeKind::Info, Look::Tag(TagTone::Muted)),
            part("status", NodeKind::Info, Look::Tag(TagTone::Muted)).with_layout(LayoutSpec {
                ink: Some(Color::Text),
                ..LayoutSpec::of(NodeKind::Info)
            }),
            part("note", NodeKind::Note, Look::Plain),
        ]);
        assert_eq!(
            drawn(&ink_of(&view, "tag")),
            [[0x5c, 0x5c, 0x61, 100], [0xa9, 0xa9, 0xae, 100]],
            "a muted tag"
        );
        assert_eq!(
            drawn(&ink_of(&view, "status")),
            drawn(&NSColor::labelColor()),
            "a tag that asks for the text ink"
        );
        crate::common::assert_drawn_secondary_ink(&ink_of(&view, "note"), "note");
    }

    fn failure_note_reads_on_the_window_in_each_appearance() {
        // SAFETY: the appearance names are immutable AppKit constants.
        for name in unsafe {
            [
                NSAppearanceNameAqua,
                NSAppearanceNameDarkAqua,
                NSAppearanceNameAccessibilityHighContrastAqua,
                NSAppearanceNameAccessibilityHighContrastDarkAqua,
            ]
        } {
            let appearance = NSAppearance::appearanceNamed(name).expect("native appearance");
            appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
                let (_realizer, view) = realize(vec![
                    part("Save failed", NodeKind::Note, Look::Plain).with_level(Level::Failure),
                ]);
                let rgb = |color: &NSColor| {
                    let color = color
                        .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                        .expect("resolved sRGB");
                    assert_eq!(color.alphaComponent(), 1.0);
                    [
                        color.redComponent(),
                        color.greenComponent(),
                        color.blueComponent(),
                    ]
                    .map(|channel| channel * 255.0)
                };
                let ink = rgb(&ink_of(&view, "Save failed"));
                let ground = rgb(&NSColor::windowBackgroundColor());
                let ratio = tessera_ui::wcag::contrast_ratio(ink, ground);
                println!("{name}: failure note {ratio:.2}:1");
                assert!(
                    ratio >= 4.5,
                    "{name}: {ink:?} on {ground:?} is {ratio:.2}:1"
                );
            }));
        }
    }

    fn the_accent_tag_reads_on_a_native_card_in_both_appearances() {
        tessera_ui::plugin::notify_accent(Some([0x35, 0x84, 0xe4]));
        let (_realizer, view) = realize(vec![part(
            "accent tag",
            NodeKind::Info,
            Look::Tag(TagTone::Brand),
        )]);
        let ink = drawn(&ink_of(&view, "accent tag"));
        let card = drawn(&NSColor::controlBackgroundColor());
        tessera_ui::plugin::notify_accent(None);
        for ([r, g, b, opacity], [bg_r, bg_g, bg_b, _]) in ink.into_iter().zip(card) {
            let ink = [r, g, b].map(f64::from);
            let ground = [bg_r, bg_g, bg_b].map(f64::from);
            let contrast = tessera_ui::wcag::contrast_ratio(ink, ground);
            assert!(
                opacity == 100 && contrast >= 4.5,
                "accent tag {ink:?} on {ground:?}: {contrast:.2}:1 at {opacity}% opacity"
            );
        }
    }

    fn failure_tag_reads_on_its_danger_tint_in_both_appearances() {
        let (_realizer, view) = realize(vec![part(
            "Failed",
            NodeKind::Info,
            Look::Tag(TagTone::Failure),
        )]);
        let pill = find_view(&view, &|view| view.downcast_ref::<NSBox>().is_some())
            .expect("the failure tag has its pill box");
        let fill = drawn(&pill.downcast_ref::<NSBox>().expect("a box").fillColor());
        let ink = drawn(&ink_of(&view, "Failed"));
        for ground in [
            NSColor::controlBackgroundColor(),
            NSColor::windowBackgroundColor(),
        ] {
            for (
                ([r, g, b, ink_alpha], [red, green, blue, fill_alpha]),
                [under_r, under_g, under_b, _],
            ) in ink.into_iter().zip(fill).zip(drawn(&ground))
            {
                assert_eq!(fill_alpha, 16, "the fill is a tint");
                assert_eq!(ink_alpha, 100, "the ink is opaque");
                let under = tessera_ui::wcag::composite(
                    [red, green, blue].map(|v| v as u8),
                    [under_r, under_g, under_b].map(|v| v as u8),
                    0.16,
                );
                let contrast = tessera_ui::wcag::contrast_ratio(
                    [r, g, b].map(f64::from),
                    under.map(f64::from),
                );
                assert!(
                    contrast >= 4.5,
                    "failure tag [{r},{g},{b}] on {under:?}: {contrast:.2}:1"
                );
            }
        }
    }

    fn a_key_cap_is_a_veil_over_a_dark_card() {
        let (_realizer, view) = realize(vec![part("Alt", NodeKind::Info, Look::Keycap)]);
        let cap = find_view(&view, &|view| view.downcast_ref::<NSBox>().is_some())
            .expect("the key has its cap");
        let fill = cap.downcast_ref::<NSBox>().expect("a box").fillColor();
        assert_eq!(drawn(&fill), [[255, 255, 255, 100], [255, 255, 255, 7]]);
    }

    fn a_monitor_of_the_map_rounds_as_a_control() {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let mut model = PreferencesModel::new(&Localizer::with_locale("en"));
        model.monitors = vec![(1, "Left".to_owned()), (2, "Right".to_owned())];
        model.monitor_move_targets = model.monitors.clone();
        model.monitor_sizes = [(1, (2560, 1440)), (2, (1080, 1920))].into();
        model.focused_output = Some(1);
        model.drawn = DrawnValues::for_design(Design::MacOs);
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let snapshot = Rc::new(move || model.clone());
        adapter.configure_preferences(
            snapshot(),
            snapshot,
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Session);
        crate::common::settle(&window);
        let content = window.contentView().expect("the window has content");
        let mut chips = Vec::new();
        find_all(
            &content,
            &|view: &NSView| view.class().name().to_bytes() == b"TesseraChipButton",
            &mut chips,
        );
        let radii: Vec<f64> = chips
            .iter()
            .filter_map(|chip| chip.layer().map(|layer| layer.cornerRadius()))
            .collect();
        window.close();
        let control = f64::from(DrawnValues::for_design(Design::MacOs).control_radius);
        assert_eq!(radii, [control, control], "the two monitors");
    }

    pub fn monitor() {
        a_monitor_of_the_map_rounds_as_a_control();
        println!("test a_monitor_of_the_map_rounds_as_a_control ... ok");
    }

    /// The sub-cases that only realize views and read their colours.
    pub fn windowless() {
        let cases: [(&str, fn()); 5] = [
            (
                "a_muted_tag_uses_prototype_ink_and_a_note_follows_the_system",
                a_muted_tag_uses_prototype_ink_and_a_note_follows_the_system,
            ),
            (
                "the_accent_tag_reads_on_a_native_card_in_both_appearances",
                the_accent_tag_reads_on_a_native_card_in_both_appearances,
            ),
            (
                "failure_note_reads_on_the_window_in_each_appearance",
                failure_note_reads_on_the_window_in_each_appearance,
            ),
            (
                "failure_tag_reads_on_its_danger_tint_in_both_appearances",
                failure_tag_reads_on_its_danger_tint_in_both_appearances,
            ),
            (
                "a_key_cap_is_a_veil_over_a_dark_card",
                a_key_cap_is_a_veil_over_a_dark_card,
            ),
        ];
        for (name, case) in cases {
            case();
            println!("test {name} ... ok");
        }
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::monitor();
}

#[cfg(target_os = "macos")]
pub fn run_windowless() {
    native::windowless();
}
