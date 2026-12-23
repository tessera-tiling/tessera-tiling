// SPDX-License-Identifier: GPL-3.0-or-later
//! In a row that is too short for its words the title takes more lines: the control beside it,
//! its stepper and its unit stay whole, and so do buttons on a line that wraps.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session
//! with a window server; the windows are transparent and click-through.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, Message};
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSBackingStoreType, NSButton, NSStepper,
        NSTextField, NSView, NSWindow, NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::pages::driver::PreferencesPage;
    use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
    use tessera_ui::preferences::pages::rows::{form_row, group_card, row_help};
    use tessera_ui::preferences::pages::rules::RulesPageState;
    use tessera_ui::preferences::{OpenWindows, RulesState};
    use tessera_ui::toolkit::component::{Level, NodeKind, NodeState, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Align, Axis, Compact, LayoutSpec, SizeRule};
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_macos::profile::AppKitProfile;

    use crate::common::{finish, run_case, settle};

    fn content() -> NodeId {
        NodeId::root(Surface::Preferences)
            .child("window")
            .child("content")
    }

    /// Every shown view under `view`.
    fn shown(view: &NSView, found: &mut Vec<Retained<NSView>>) {
        if !view.isHidden() {
            found.push(view.retain());
            for child in view.subviews() {
                shown(&child, found);
            }
        }
    }

    /// `page` realized `width` points wide in a window nobody sees, which the caller closes.
    fn laid_out(
        mtm: MainThreadMarker,
        page: TreeNode,
        width: f64,
        compact: bool,
        localizer: &Rc<Localizer>,
    ) -> (Retained<NSWindow>, Realizer<AppKitFactory>, Tree) {
        let mut wrapper = TreeNode::new(content(), NodeKind::Group);
        wrapper.children.push(page);
        let tree = Tree::new(wrapper).expect("the page nests under its content");
        let mut realizer = Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(UnsupportedOpener),
            Rc::new(|_| {}),
        ));
        realizer.set_compact(compact);
        realizer
            .realize(
                &tree,
                &DrawnValues::DEFAULT,
                localizer,
                Placement::Containers,
            )
            .expect("the containers of AppKit need no frame");
        let root = realizer
            .factory()
            .view_of(&content())
            .expect("the content has its view");
        // SAFETY: a plain titled window on the main thread, closed by the case.
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(
                    NSPoint::new(-10_000.0, -10_000.0),
                    NSSize::new(width, 3_000.0),
                ),
                NSWindowStyleMask::Titled,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        // SAFETY: the case keeps its own reference and closes the window.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setAlphaValue(0.0);
        window.setIgnoresMouseEvents(true);
        let holder = NSView::new(mtm);
        window.setContentView(Some(&holder));
        holder.addSubview(&root);
        root.setTranslatesAutoresizingMaskIntoConstraints(false);
        for pin in [
            root.topAnchor()
                .constraintEqualToAnchor(&holder.topAnchor()),
            root.leadingAnchor()
                .constraintEqualToAnchor(&holder.leadingAnchor()),
            root.widthAnchor().constraintEqualToConstant(width),
        ] {
            pin.setActive(true);
        }
        settle(&window);
        (window, realizer, tree)
    }

    /// The words and controls of the rows `row` picks that have less room than they draw in,
    /// `page` realized `width` points wide.
    fn cut(
        mtm: MainThreadMarker,
        page: TreeNode,
        width: f64,
        compact: bool,
        localizer: &Rc<Localizer>,
        row: &dyn Fn(&NodeId) -> bool,
    ) -> Vec<String> {
        let (window, realizer, tree) = laid_out(mtm, page, width, compact, localizer);
        let mut views = Vec::new();
        for node in tree.nodes().filter(|node| row(&node.id)) {
            let view = realizer
                .factory()
                .view_of(&node.id)
                .expect("the row has its view");
            shown(&view, &mut views);
        }
        assert!(!views.is_empty(), "the page declares the rows");
        let mut cut = Vec::new();
        for view in views {
            let (own, room) = (view.intrinsicContentSize(), view.bounds().size);
            let short = if let Some(text) = view.downcast_ref::<NSTextField>() {
                let one_line = text.maximumNumberOfLines() == 1 || text.isEditable();
                let needs = text.sizeThatFits(NSSize::new(room.width, f64::MAX));
                (one_line && own.width > room.width + 1.0) || needs.height > room.height + 1.0
            } else if view.downcast_ref::<NSButton>().is_some()
                || view.downcast_ref::<NSStepper>().is_some()
            {
                own.width > room.width + 1.0
            } else {
                false
            };
            if short {
                cut.push(format!(
                    "{} {:?} draws {own:?} in {room:?}",
                    view.class().name().to_string_lossy(),
                    view.downcast_ref::<NSTextField>()
                        .map(|text| text.stringValue().to_string()),
                ));
            }
        }
        window.close();
        cut
    }

    /// The numbers of the card of the layout shown, in German, as wide as the window at its
    /// normal size gives the page.
    fn a_number_keeps_its_stepper_and_its_unit(mtm: MainThreadMarker) {
        let localizer = Rc::new(Localizer::with_locale("de"));
        let state = LayoutsPageState::<AppKitProfile>::new(
            content(),
            Rc::clone(&localizer),
            Box::new(|| PreferencesDraft::from_model(UiModel::for_locale("de"))),
        )
        .expect("the Layouts page builds");
        let page = state.tree().root().clone();
        let cut = cut(mtm, page, 690.0, false, &localizer, &|id| {
            let id = id.to_string();
            id.contains("/main-area/")
                && (id.ends_with("row:session.main-pane-count")
                    || id.ends_with("row:layouts.resize-interval"))
        });
        assert!(cut.is_empty(), "{}", cut.join("\n"));
    }

    /// A row that keeps its line in a narrow window, its words in a column that fills.
    fn a_button_keeps_its_text(mtm: MainThreadMarker) {
        for (locale, title) in [
            ("de", "Letzte Agenten-Änderung zurücknehmen"),
            ("pt-BR", "Reverter última alteração do agente"),
        ] {
            let row = content().child("row");
            let copy = row.child("copy");
            let words = TreeNode::new(copy.clone(), NodeKind::Group)
                .with_layout(LayoutSpec {
                    gap: None,
                    size: SizeRule::Fill,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_child(
                    TreeNode::new(copy.child("title"), NodeKind::Info)
                        .with_text(TextRef::verbatim(title)),
                );
            let button = TreeNode::new(row.child("undo"), NodeKind::Button).with_text(
                TextRef::new(tessera_i18n::ids::UI_PREFERENCES_MCP_UNDO_LAST_ACTION),
            );
            let node = TreeNode::new(row.clone(), NodeKind::ListRow)
                .with_layout(LayoutSpec {
                    compact: Compact::Keep,
                    ..LayoutSpec::of(NodeKind::ListRow)
                })
                .with_child(words)
                .with_child(button);
            let localizer = Rc::new(Localizer::with_locale(locale));
            let cut = cut(mtm, node, 402.0, true, &localizer, &|id| *id == row);
            assert!(cut.is_empty(), "{locale}: {}", cut.join("\n"));
        }
    }

    /// A row of a card as the pages of window sessions and of sync build it: its words, then
    /// `buttons` on one line that wraps, which goes under the words in a narrow window.
    fn row_with_a_line(
        id: &NodeId,
        words: [&str; 2],
        buttons: &[&str],
        recorder: bool,
    ) -> TreeNode {
        let (copy, line) = (id.child("copy"), id.child("controls"));
        let mut controls: Vec<TreeNode> = buttons
            .iter()
            .enumerate()
            .map(|(index, text)| {
                TreeNode::new(line.keyed("button", index.to_string()), NodeKind::Button)
                    .with_text(TextRef::verbatim(*text))
            })
            .collect();
        if recorder {
            controls.push(
                TreeNode::new(line.child("keys"), NodeKind::ShortcutRecorder)
                    .with_text(TextRef::verbatim("Set shortcut"))
                    .with_state(NodeState::Text(String::new())),
            );
        }
        let mut row = form_row(
            id.clone(),
            [
                TreeNode::new(copy.child("name"), NodeKind::Info)
                    .with_text(TextRef::verbatim(words[0])),
                row_help(copy.child("details"), TextRef::verbatim(words[1])),
            ],
            [TreeNode::new(line, NodeKind::Group)
                .with_layout(LayoutSpec {
                    axis: Axis::Horizontal,
                    align: Align::Center,
                    gap: Some(Spacing::OptionColumn),
                    wrap: true,
                    ..LayoutSpec::of(NodeKind::Group)
                })
                .with_children(controls)],
        );
        row.layout.compact = Compact::Stack;
        row
    }

    /// The card with a row of the page of window sessions, which has `session` for its buttons,
    /// and a row of the page of sync, which has `conflict`.
    fn card_of_lines(session: &[&str], conflict: &[&str], recorder: bool) -> TreeNode {
        let long = "A value with more words than the row has room for beside its two buttons, \
                    so that the words take more lines and the buttons stay whole on theirs";
        let group = content().child("group");
        let card = group.child("card");
        let rows = vec![
            row_with_a_line(
                &card.child("session"),
                ["work", "5 windows"],
                session,
                recorder,
            ),
            row_with_a_line(
                &card.child("conflict"),
                ["Gap between windows", long],
                conflict,
                false,
            ),
        ];
        group_card(group, None, rows)
    }

    /// Where the controls and the names of `tree` stand in their card.
    fn places(realizer: &Realizer<AppKitFactory>, tree: &Tree) -> Vec<(NodeId, NSRect)> {
        let view_of = |id: &NodeId| realizer.factory().view_of(id).expect("a view");
        let card = view_of(&content().child("group").child("card"));
        tree.nodes()
            .filter(|node| {
                matches!(
                    node.kind,
                    NodeKind::Button | NodeKind::ShortcutRecorder | NodeKind::Info | NodeKind::Note
                )
            })
            .map(|node| {
                let view = view_of(&node.id);
                let at = view.convertRect_toView(view.bounds(), Some(&card));
                println!("{} {:?} {:?}", node.id, at.origin, at.size);
                (node.id.clone(), at)
            })
            .collect()
    }

    /// The parts that are smaller than they draw, leave the card or cover another part.
    fn misplaced(realizer: &Realizer<AppKitFactory>, tree: &Tree) -> Vec<String> {
        let view_of = |id: &NodeId| realizer.factory().view_of(id).expect("a view");
        let room = view_of(&content().child("group").child("card")).bounds();
        let parts = places(realizer, tree);
        let mut problems = Vec::new();
        for (index, (id, at)) in parts.iter().enumerate() {
            let own = view_of(id).intrinsicContentSize();
            // Words may take more lines, as many as they need at their width.
            let needs = match view_of(id).downcast_ref::<NSTextField>() {
                Some(text) => NSSize::new(0.0, text.sizeThatFits(at.size).height),
                None => NSSize::new(own.width, 0.0),
            };
            if at.size.width < 1.0
                || at.size.height < 1.0
                || at.size.width + 1.0 < needs.width
                || at.size.height + 1.0 < needs.height
            {
                problems.push(format!("{id} draws {own:?} in {:?}", at.size));
            }
            if at.origin.x < -1.0 || at.origin.x + at.size.width > room.size.width + 1.0 {
                problems.push(format!("{id} leaves the card: {at:?} in {:?}", room.size));
            }
            for (other, there) in &parts[index + 1..] {
                let apart = at.origin.x + at.size.width <= there.origin.x + 1.0
                    || there.origin.x + there.size.width <= at.origin.x + 1.0
                    || at.origin.y + at.size.height <= there.origin.y + 1.0
                    || there.origin.y + there.size.height <= at.origin.y + 1.0;
                if !apart {
                    problems.push(format!("{id} covers {other}: {at:?}, {there:?}"));
                }
            }
        }
        problems
    }

    const CONFLICT: [&str; 2] = ["Keep this one", "Use the one from laptop"];
    const SESSION: [&str; 3] = ["Open", "Rename", "Delete"];

    /// Buttons on a line that wraps keep their size beside the words of a wide row and under
    /// them in a narrow one: none is cut, covers another or leaves the card.
    fn the_buttons_of_a_line_that_wraps_keep_their_size(mtm: MainThreadMarker) {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let german_conflict = ["Diesen Wert behalten", "Wert von laptop verwenden"];
        let german_session = ["Öffnen", "Umbenennen", "Löschen"];
        let mut problems = Vec::new();
        for (width, compact) in [(704.0, false), (402.0, true)] {
            for (session, conflict) in [(SESSION, CONFLICT), (german_session, german_conflict)] {
                let page = card_of_lines(&session, &conflict, true);
                let (window, realizer, tree) = laid_out(mtm, page, width, compact, &localizer);
                problems.extend(
                    misplaced(&realizer, &tree)
                        .iter()
                        .map(|problem| format!("{width}: {problem}")),
                );
                let root = realizer.factory().view_of(&content()).expect("the root");
                assert_eq!(root.frame().size.width, width, "the line widens nothing");
                window.close();
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// A line that wraps takes the room of the buttons it has now: a new, a longer or a removed
    /// button leaves every part where a page built with those buttons puts it.
    fn a_line_that_wraps_follows_its_buttons(mtm: MainThreadMarker) {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let asks: &[&str] = &["Open", "Rename", "Delete", "Delete the session work"];
        let (window, mut realizer, _) = laid_out(
            mtm,
            card_of_lines(&SESSION, &CONFLICT, false),
            704.0,
            false,
            &localizer,
        );
        for (session, conflict, recorder) in [
            (asks, &CONFLICT, true),
            (&["Open", "Rename this session", "Delete"], &CONFLICT, true),
            (&["Open"], &["Keep", "Use"], false),
        ] {
            let page = card_of_lines(session, conflict, recorder);
            let (fresh_window, fresh, tree) = laid_out(mtm, page, 704.0, false, &localizer);
            let expected = places(&fresh, &tree);
            fresh_window.close();
            realizer
                .realize(
                    &tree,
                    &DrawnValues::DEFAULT,
                    &localizer,
                    Placement::Containers,
                )
                .expect("the containers of AppKit need no frame");
            settle(&window);
            assert_eq!(places(&realizer, &tree), expected, "{session:?}");
        }
        window.close();
    }

    /// The words of a refused shortcut stand on the line of its buttons: every part is whole, and
    /// a layout that runs again moves nothing.
    fn a_refusal_on_a_line_that_wraps_comes_to_rest(mtm: MainThreadMarker) {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let card = content().child("group").child("card");
        let mut problems = Vec::new();
        for (width, compact) in [(704.0, false), (402.0, true)] {
            for (session, refusal) in [
                (
                    ["Open", "Rename", "Delete", "Remove"],
                    "The system refused this shortcut.",
                ),
                (
                    ["Öffnen", "Umbenennen", "Löschen", "Entfernen"],
                    "Das System hat dieses Tastenkürzel abgelehnt.",
                ),
            ] {
                let mut page = card_of_lines(&session, &CONFLICT, true);
                let line = card.child("session").child("controls");
                page.children[0].children[0].children[1].children.push(
                    TreeNode::new(line.child("refused"), NodeKind::Note)
                        .with_text(TextRef::verbatim(refusal))
                        .with_level(Level::Failure),
                );
                let (window, realizer, tree) = laid_out(mtm, page, width, compact, &localizer);
                problems.extend(misplaced(&realizer, &tree));
                let rest = places(&realizer, &tree);
                for _ in 0..5 {
                    for node in tree.nodes() {
                        if let Some(view) = realizer.factory().view_of(&node.id) {
                            view.invalidateIntrinsicContentSize();
                            view.setNeedsLayout(true);
                        }
                    }
                    settle(&window);
                    assert_eq!(places(&realizer, &tree), rest, "{width}: {refusal}");
                }
                window.close();
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("\n"));
    }

    /// The words of a rule fill the line they wrap on: in a narrow window they stay inside the
    /// row, as far in as the controls under them.
    fn the_words_of_a_rule_stay_inside_the_row(mtm: MainThreadMarker) {
        let localizer = Rc::new(Localizer::with_locale("de"));
        let mut model = crate::common::mac_model(&localizer);
        tessera_ui::preferences::capture::reference(&mut model);
        let state = RulesState::new(
            model.clone(),
            Rc::clone(&localizer),
            Rc::new(|| OpenWindows::Unsupported),
            None,
        );
        let window = NodeId::root(Surface::Preferences).child("window");
        let page = RulesPageState::new(window, state, Box::new(move || model.clone()));
        let root = page.tree().root().clone();
        let (window, realizer, tree) = laid_out(mtm, root, 430.0, true, &localizer);
        let left = |id: &NodeId| {
            let view = realizer.factory().view_of(id).expect("a view");
            view.convertRect_toView(view.bounds(), None).origin.x
        };
        let mut rows = 0;
        for row in tree.nodes().filter(|node| node.id.key("row").is_some()) {
            let (copy, controls) = (row.id.child("copy"), row.id.child("controls"));
            if tree.get(&copy).is_some() && tree.get(&controls).is_some() {
                rows += 1;
                assert_eq!(left(&copy), left(&controls), "{}", row.id);
            }
        }
        assert!(rows > 1, "the page lists its rules");
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let results = [
            run_case(mtm, "a_number_keeps_its_stepper_and_its_unit", || {
                a_number_keeps_its_stepper_and_its_unit(mtm);
            }),
            run_case(mtm, "a_button_keeps_its_text", || {
                a_button_keeps_its_text(mtm);
            }),
            run_case(
                mtm,
                "the_buttons_of_a_line_that_wraps_keep_their_size",
                || the_buttons_of_a_line_that_wraps_keep_their_size(mtm),
            ),
            run_case(mtm, "a_refusal_on_a_line_that_wraps_comes_to_rest", || {
                a_refusal_on_a_line_that_wraps_comes_to_rest(mtm);
            }),
            run_case(mtm, "the_words_of_a_rule_stay_inside_the_row", || {
                the_words_of_a_rule_stay_inside_the_row(mtm);
            }),
            run_case(mtm, "a_line_that_wraps_follows_its_buttons", || {
                a_line_that_wraps_follows_its_buttons(mtm);
            }),
        ];
        finish(&results);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
