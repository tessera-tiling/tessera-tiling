// SPDX-License-Identifier: GPL-3.0-or-later
//! What the small controls draw in each appearance: a monitor of the map is a box and not a pill,
//! a muted tag has the ink of the prototype while the other secondary text keeps the secondary
//! label of the system, a tag may ask for the text ink, and a key cap is a veil over its card.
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
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSBox, NSColor, NSColorSpace,
        NSTextField, NSView,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::{OpenWindows, PreferencesModel};
    use tessera_ui::toolkit::component::{Look, NodeKind, TagTone, TextRef, Tree, TreeNode};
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

    fn only_a_muted_tag_leaves_the_secondary_label() {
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
        assert_eq!(
            ink_of(&view, "note"),
            NSColor::secondaryLabelColor(),
            "a note follows the system"
        );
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

    pub fn main() {
        let cases: [(&str, fn()); 3] = [
            (
                "only_a_muted_tag_leaves_the_secondary_label",
                only_a_muted_tag_leaves_the_secondary_label,
            ),
            (
                "a_key_cap_is_a_veil_over_a_dark_card",
                a_key_cap_is_a_veil_over_a_dark_card,
            ),
            (
                "a_monitor_of_the_map_rounds_as_a_control",
                a_monitor_of_the_map_rounds_as_a_control,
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
    native::main();
}
