// SPDX-License-Identifier: GPL-3.0-or-later
//! The preview dump reports what AppKit draws without a view of its own. The control is dumped on
//! its own: this case opens no window.

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::{MainThreadMarker, MainThreadOnly};
    use objc2_app_kit::{NSButton, NSPopUpButton, NSTextField, NSView};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::toolkit::component::{Look, NodeKind, NodeState, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_macos::peers::AppKitFactory;

    use crate::dump;

    /// The columns of the rows of `view`, dumped inside a root view.
    fn rows(mtm: MainThreadMarker, view: &NSView) -> Vec<Vec<String>> {
        let root = NSView::initWithFrame(NSView::alloc(mtm), frame());
        root.setWantsLayer(true);
        root.addSubview(view);
        root.layoutSubtreeIfNeeded();
        let mut out = String::new();
        dump::walk(&root, &root, 0, &mut out);
        out.lines()
            .map(|line| line.split('\t').map(str::to_owned).collect())
            .collect()
    }

    fn frame() -> NSRect {
        NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(200.0, 40.0))
    }

    /// AppKit gives a segment no view of its own, so the dump adds a row for each.
    fn a_segmented_control_reports_its_segments(mtm: MainThreadMarker) {
        let id = NodeId::root(Surface::Preferences).child("filters");
        let chip = |name: &'static str, on| {
            TreeNode::new(id.child(name), NodeKind::Chip)
                .with_text(TextRef::verbatim(name))
                .with_state(NodeState::Checked(on))
        };
        let tree = Tree::new(
            TreeNode::new(id.clone(), NodeKind::Group)
                .with_look(Look::Segmented)
                .with_child(chip("Main", true))
                .with_child(chip("All", false)),
        )
        .expect("a valid tree");
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("containers need no frame");
        let control = realizer.factory().view_of(&id).expect("the control");
        control.setTranslatesAutoresizingMaskIntoConstraints(true);
        control.setFrame(frame());
        let segments: Vec<_> = rows(mtm, &control)
            .into_iter()
            .filter(|row| row[1] == "SegmentButton")
            .collect();
        let labels: Vec<_> = segments.iter().map(|row| row[9].as_str()).collect();
        assert_eq!(labels, ["Main", "All"]);
        let enabled: Vec<_> = segments.iter().map(|row| row[14].as_str()).collect();
        assert_eq!(enabled, ["1", "1"]);
        let number = |row: usize, column: usize| segments[row][column].parse::<f64>().unwrap();
        assert!(
            (number(0, 2) + number(0, 4) - number(1, 2)).abs() <= 0.1,
            "the second segment starts where the first ends: {segments:?}"
        );
    }

    /// The text columns of the first row that shows `text`: where AppKit draws it, how wide, and the
    /// width that the whole text needs.
    fn extent(mtm: MainThreadMarker, view: &NSView, text: &str) -> [f64; 3] {
        let rows = rows(mtm, view);
        let row = rows
            .iter()
            .find(|row| row[9] == text)
            .expect("a row with the text");
        [15, 16, 17].map(|column| row[column].parse().expect("a measured text"))
    }

    /// A choice and a push button draw their text inside a wider frame, and cut it when they are too narrow.
    fn a_control_reports_the_extent_of_its_text(mtm: MainThreadMarker) {
        const TITLE: &str = "Automatic (follow the system)";
        let title = NSString::from_str(TITLE);
        let choice =
            NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), frame(), false);
        choice.addItemWithTitle(&title);
        let button = NSButton::initWithFrame(NSButton::alloc(mtm), frame());
        button.setTitle(&title);
        let label = NSTextField::labelWithString(&title, mtm);
        let controls: [&NSView; 3] = [&choice, &button, &label];
        for view in controls {
            let class = view.class().name().to_string_lossy().into_owned();
            let natural = view.intrinsicContentSize();
            // As a layout sets it: the frame of a label is wider than the size that it asks for.
            let set = |width: f64| {
                let size = NSSize::new(width, natural.height);
                let frame = view.frameForAlignmentRect(NSRect::new(NSPoint::new(0.0, 0.0), size));
                view.setFrame(NSRect::new(NSPoint::new(0.0, 0.0), frame.size));
                frame.size.width
            };
            let width = set(natural.width);
            let [x, drawn, need] = extent(mtm, view, TITLE);
            assert!(
                x > 0.0 && x + drawn < width,
                "{class}: the text stands inside, {x} {drawn} of {width}"
            );
            assert!(
                (need - drawn).abs() <= 1.0,
                "{class}: the natural width shows the whole text, {drawn} of {need}"
            );
            set(natural.width / 2.0);
            let [_, cut, same] = extent(mtm, view, TITLE);
            assert!(
                (same - need).abs() <= 0.1,
                "{class}: the need does not follow the frame"
            );
            assert!(
                same - cut > 1.0,
                "{class}: half the width cuts the text, {cut} of {same}"
            );
        }
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        a_segmented_control_reports_its_segments(mtm);
        a_control_reports_the_extent_of_its_text(mtm);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
