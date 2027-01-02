// SPDX-License-Identifier: GPL-3.0-or-later
//! The title of a push button reads on its face in both schemes, whatever accent is in force. A
//! plain button that can be pressed has the ink of the text, and a main action the pair that the
//! core picks for the accent.
//!
//! The views only exist on the process main thread; no window is shown.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
        NSButton, NSColor, NSColorSpace,
    };
    use tessera_i18n::Localizer;
    use tessera_ui::Design;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::toolkit::component::{NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::wcag::contrast_ratio;
    use tessera_ui_macos::peers::AppKitFactory;

    /// The sRGB channels (0..=255) of `color` as `button` draws it.
    fn drawn_on(button: &NSButton, color: &NSColor) -> [f64; 3] {
        let found = std::cell::Cell::new([0.0; 3]);
        button
            .effectiveAppearance()
            .performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
                let color = color
                    .colorUsingColorSpace(&NSColorSpace::sRGBColorSpace())
                    .expect("an sRGB colour");
                found.set(
                    [
                        color.redComponent(),
                        color.greenComponent(),
                        color.blueComponent(),
                    ]
                    .map(|unit| unit * 255.0),
                );
            }));
        found.get()
    }

    fn the_title_reads_on_the_face() {
        let mtm = MainThreadMarker::new().expect("the test owns the main thread");
        let root = NodeId::root(Surface::Secondary);
        let (plain, main) = (root.child("plain"), root.child("main"));
        let button = |id: &NodeId, prominent| {
            let mut node = TreeNode::new(id.clone(), NodeKind::Button)
                .with_text(TextRef::verbatim("Give permission"));
            node.prominent = prominent;
            node
        };
        let tree = Tree::of(
            TreeNode::new(root, NodeKind::Group)
                .with_child(button(&plain, false))
                .with_child(button(&main, true)),
        );
        // The system's blue, a bright one that takes black text, and a dark one.
        for accent in [[0x00, 0x7a, 0xff], [0xff, 0xd6, 0x0a], [0x7d, 0x1f, 0x3c]] {
            tessera_ui::plugin::notify_accent(Some(accent));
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
                .expect("the buttons realize");
            for id in [&plain, &main] {
                let button: Retained<NSButton> = realizer
                    .factory()
                    .view_of(id)
                    .and_then(|view| view.downcast().ok())
                    .expect("a button");
                // A button that shows its bezel only under the pointer draws its title as if off.
                assert!(!button.isBordered(), "{id:?}");
                // SAFETY: the appearance name statics are valid on macOS.
                for name in unsafe { [NSAppearanceNameAqua, NSAppearanceNameDarkAqua] } {
                    button.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
                    let fill = button
                        .layer()
                        .and_then(|layer| layer.backgroundColor())
                        .and_then(|fill| NSColor::colorWithCGColor(&fill))
                        .expect("a face");
                    let ink = button.contentTintColor().expect("an ink");
                    let (fill, ink) = (drawn_on(&button, &fill), drawn_on(&button, &ink));
                    let ratio = contrast_ratio(ink, fill);
                    assert!(
                        ratio >= 4.5,
                        "{id:?} in {name}, accent {accent:?}: {ink:?} on {fill:?} is {ratio:.2}:1"
                    );
                }
            }
        }
        tessera_ui::plugin::notify_accent(None);
    }

    pub fn main() {
        the_title_reads_on_the_face();
        println!("test the_title_reads_on_the_face ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
