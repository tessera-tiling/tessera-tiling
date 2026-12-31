// SPDX-License-Identifier: GPL-3.0-or-later
//! The recorder draws what its node declares and nothing it works out itself: key caps, the off
//! text, the prompt while it records and the spoken label. The node here carries values the
//! page would never derive from its accelerator, so a recorder that splits or looks up text
//! of its own shows something else.
//!
//! Main thread only; no window, no accessibility tree.

use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2_app_kit::{NSAccessibility, NSStackView, NSTextField, NSView};
use objc2_foundation::NSString;
use tessera_i18n::Localizer;
use tessera_ui::UnsupportedOpener;
use tessera_ui::toolkit::component::{NodeKind, NodeState, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode, ToolkitFactory};
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::{TranslationTable, container_hints};
use tessera_ui::toolkit::names::{Spacing, Text};
use tessera_ui::toolkit::peers::Peer;
use tessera_ui_macos::peers::AppKitFactory;
use tessera_ui_tables::macos::AppKitTable;

/// The recorder node of an off shortcut, as the realizer hands it over, with `edit` applied.
fn node(edit: impl FnOnce(&mut ResolvedNode)) -> ResolvedNode {
    let id = NodeId::root(Surface::Preferences).child("recorder");
    let mut tree_node = TreeNode::new(id, NodeKind::ShortcutRecorder)
        .with_text(TextRef::verbatim("prompt-sentinel"));
    tree_node.state = NodeState::Text(String::new());
    let mut node = ResolvedNode::of(
        &tree_node,
        None,
        0,
        Position::Container(container_hints(&tree_node, false, &DrawnValues::DEFAULT)),
        &Localizer::with_locale("en"),
        Rc::new(DrawnValues::DEFAULT),
    );
    edit(&mut node);
    node
}

/// The caps stack of the recorder of `node`, the text of every cap and the value VoiceOver reads.
fn drawn(
    mtm: MainThreadMarker,
    node: &ResolvedNode,
) -> (
    objc2::rc::Retained<NSStackView>,
    Vec<String>,
    Option<String>,
) {
    let mut factory = AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {}));
    let mut peer = factory.shortcut_recorder(node);
    peer.update(node);
    let view = factory.view_of(&node.id).expect("the recorder has a view");
    let caps = view
        .subviews()
        .iter()
        .find_map(|inner| inner.downcast::<NSStackView>().ok())
        .expect("the recorder holds its caps");
    fn texts(view: &NSView, out: &mut Vec<String>) {
        if let Some(field) = view.downcast_ref::<NSTextField>() {
            out.push(field.stringValue().to_string());
        }
        for inner in view.subviews() {
            texts(&inner, out);
        }
    }
    let mut out = Vec::new();
    for cap in caps.arrangedSubviews() {
        texts(&cap, &mut out);
    }
    let value = view
        .accessibilityValue()
        .and_then(|value| value.downcast::<NSString>().ok())
        .map(|value| value.to_string());
    (caps, out, value)
}

pub fn recorder_draws_what_the_node_declares(mtm: MainThreadMarker) {
    // Caps the accelerator ("") could never give, and a spoken label of the node's own.
    let (caps, _, _) = drawn(
        mtm,
        &node(|node| {
            node.keycaps = vec!["X".to_owned(), "Y".to_owned()];
            node.layout.gap = Some(Spacing::Tight);
            node.spoken_label = Some("spoken-sentinel".to_owned());
        }),
    );
    assert_eq!(
        caps.spacing(),
        f64::from(AppKitTable.spacing(Spacing::Tight)),
        "the declared keycap gap"
    );
    assert_eq!(
        caps.accessibilityLabel().map(|l| l.to_string()).as_deref(),
        Some("spoken-sentinel")
    );

    // The Mac draws a cap per key with a "+" between each two.
    let (_, shown, _) = drawn(
        mtm,
        &node(|node| node.state = NodeState::Text("<Alt><Shift>space".to_owned())),
    );
    assert_eq!(
        shown,
        ["\u{2325}", "+", "\u{21e7}", "+", "Space"],
        "a \"+\" between each two caps"
    );

    // No caps: the off text of the node, not a catalog text of the library.
    let (off_caps, shown, value) = drawn(
        mtm,
        &node(|node| {
            node.off_text = Some("none-sentinel".to_owned());
        }),
    );
    assert_eq!(shown, ["none-sentinel"], "the off text the node declares");
    assert_eq!(
        value.as_deref(),
        Some("none-sentinel"),
        "VoiceOver reads it"
    );
    assert!(
        off_caps
            .arrangedSubviews()
            .firstObject()
            .unwrap()
            .downcast::<NSStackView>()
            .is_ok(),
        "an unset shortcut is presented as a padded pill"
    );

    // A row with its keys beside the button: the button names its action, VoiceOver reads the keys.
    let (_, shown, value) = drawn(
        mtm,
        &node(|node| {
            node.shortcut_action = true;
            node.text = Some("action-sentinel".to_owned());
            node.state = NodeState::Text("<Alt><Shift>space".to_owned());
        }),
    );
    assert_eq!(shown, ["action-sentinel"], "the action of the button");
    assert_eq!(value.as_deref(), Some("\u{2325}\u{21e7}Space"));

    // That button has the face, the radius and the height of every other push button.
    let mut declared = node(|node| {
        node.shortcut_action = true;
        node.text = Some("action-sentinel".to_owned());
    });
    let mut factory = AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), Rc::new(|_| {}));
    let mut peer = factory.shortcut_recorder(&declared);
    peer.update(&declared);
    let button = factory
        .view_of(&declared.id)
        .expect("the recorder has a view");
    let values = DrawnValues::DEFAULT;
    let layer = button.layer().expect("the face is drawn on the layer");
    assert!(layer.backgroundColor().is_some(), "the fill of the face");
    assert_eq!(layer.borderWidth(), values.light.button_face.border_width);
    assert_eq!(layer.cornerRadius(), f64::from(values.control_radius));
    assert!(
        button.fittingSize().height >= f64::from(values.button_min_height),
        "the least height of a push button, got {:?}",
        button.fittingSize()
    );

    // It is no push button while the core records its command.
    declared.recording = true;
    peer.update(&declared);
    let layer = button.layer().expect("the layer stays");
    assert!(
        layer.backgroundColor().is_none(),
        "no face behind the prompt"
    );
    assert_eq!(layer.borderWidth(), 0.0, "no border around the prompt");

    // Recording: the prompt of the node, in the text role it declares.
    let (prompt_caps, shown, _) = drawn(
        mtm,
        &node(|node| {
            node.recording = true;
            node.keycaps = vec!["X".to_owned()];
            node.layout.text = Some(Text::Body);
        }),
    );
    assert_eq!(shown, ["prompt-sentinel"], "the prompt while it records");
    let prompt = prompt_caps
        .arrangedSubviews()
        .firstObject()
        .and_then(|view| view.downcast::<NSTextField>().ok())
        .expect("the prompt is a label");
    assert_eq!(
        prompt.font().map(|font| font.pointSize()),
        Some(tessera_ui_tables::macos::font_size(Text::Body)),
        "the prompt is body text"
    );
}
