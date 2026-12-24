// SPDX-License-Identifier: GPL-3.0-or-later
//! The Layouts page AppKit realizes is placed where the core's `solve` places it, wide and
//! compact, with the roles and accessible names the core declares: the cycle beside the card
//! of the layout shown (stacked when narrow), the rows of the cycle, the add row, the card.
//! Narrow, the cycle grows to the core's cap and scrolls inside its frame, and the add row
//! keeps to the foot of the list while the rows scroll.
//!
//! `harness = false`: the views only exist on the process main thread. Needs a macOS session
//! with a window server; the windows are transparent and click-through.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use std::collections::HashMap;
    use std::rc::Rc;
    use std::sync::Arc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, MainThreadOnly, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSBackingStoreType,
        NSButton, NSControl, NSPopUpButton, NSScrollView, NSTextField, NSView, NSWindow,
        NSWindowStyleMask,
    };
    use objc2_foundation::{NSPoint, NSRect, NSSize};
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::UnsupportedOpener;
    use tessera_ui::preferences::pages::layouts_state::LayoutsPageState;
    use tessera_ui::toolkit::component::{NodeKind, NodeState, Tree, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Direction, Rect, Size, SizeRule, Viewport, solve};
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui_macos::peers::AppKitFactory;
    use tessera_ui_macos::profile::AppKitProfile;
    use tessera_ui_tables::macos::AppKitTable;
    use tessera_ui_test_support::conformance::{PeerFacts, PeerInventory, peer_violations};

    use crate::common::{finish, run_case, settle};

    /// The width of the page column in a window wider than the compact breakpoint, and in one
    /// at or under it.
    const WIDE: f64 = 720.0;
    const NARROW: f64 = 420.0;

    /// The page and the views AppKit made for it, in a window of `width` points.
    struct Shown {
        tree: Tree,
        realizer: Realizer<AppKitFactory>,
        window: Retained<NSWindow>,
        root: Retained<NSView>,
        drawn: DrawnValues,
    }

    impl Shown {
        fn new(mtm: MainThreadMarker, width: f64, compact: bool) -> Self {
            Self::in_language(mtm, width, compact, "en")
        }

        fn in_language(
            mtm: MainThreadMarker,
            width: f64,
            compact: bool,
            language: &'static str,
        ) -> Self {
            let localizer = Rc::new(Localizer::with_locale(language));
            let mut model = crate::common::mac_model(&localizer);
            // Every layout is in the cycle: the list is taller than its compact cap.
            model.layouts.active_cycle = LayoutId::ALL.to_vec();
            let drawn = model.drawn;
            let content = NodeId::root(Surface::Preferences)
                .child("window")
                .child("content");
            let state = LayoutsPageState::<AppKitProfile>::new(
                content.clone(),
                Rc::clone(&localizer),
                Box::new(move || {
                    let mut ui = UiModel::for_locale(language);
                    ui.preferences = model.clone();
                    PreferencesDraft::from_model(ui)
                }),
            )
            .expect("the Layouts section has no control without a title");
            let mut wrapper = TreeNode::new(content, NodeKind::Group);
            wrapper.children.push(state.tree().root().clone());
            let tree = Tree::new(wrapper).expect("the page nests under its content");
            let mut realizer = Realizer::new(AppKitFactory::new(
                mtm,
                Arc::new(UnsupportedOpener),
                Rc::new(|_| {}),
            ));
            realizer.set_compact(compact);
            realizer
                .realize(&tree, &drawn, &localizer, Placement::Containers)
                .expect("the containers of AppKit need no frame");
            let root = realizer
                .factory()
                .view_of(&tree.root().id)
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
            Shown {
                tree,
                realizer,
                window,
                root,
                drawn,
            }
        }

        fn view(&self, id: &NodeId) -> Option<Retained<NSView>> {
            self.realizer.factory().view_of(id)
        }

        /// Where `view` sits in the page, top-left origin.
        fn rect(&self, view: &NSView) -> Rect {
            let bounds = if view.downcast_ref::<NSTextField>().is_some()
                || view
                    .downcast_ref::<objc2_app_kit::NSPopUpButton>()
                    .is_some()
            {
                view.alignmentRectForFrame(view.bounds())
            } else {
                view.bounds()
            };
            let frame = self.root.convertRect_fromView(bounds, Some(view));
            let height = self.root.bounds().size.height;
            let y = if self.root.isFlipped() {
                frame.origin.y
            } else {
                height - frame.origin.y - frame.size.height
            };
            let to = |v: f64| v.round().max(0.0) as u32;
            Rect {
                x: to(frame.origin.x),
                y: to(y),
                width: to(frame.size.width),
                height: to(frame.size.height),
            }
        }

        fn inventory(&self, compact: bool) -> crate::common::Inventory {
            let size = self.root.bounds().size;
            let mut inventory = crate::common::Inventory {
                peers: HashMap::new(),
                measures: HashMap::new(),
                titles: HashMap::new(),
                viewport: Viewport {
                    size: Size {
                        width: size.width.round() as u32,
                        height: size.height.round() as u32,
                    },
                    compact,
                },
                drawn: self.drawn,
            };
            for record in self.realizer.factory().peers() {
                let Some(node) = self.tree.get(&record.id) else {
                    continue;
                };
                let Some(view) = self.view(&record.id) else {
                    continue;
                };
                let rect = self.rect(&view);
                if node.kind == NodeKind::ListRow && node.text.is_some() {
                    let label = crate::common::first_of::<NSTextField>(&view);
                    inventory
                        .titles
                        .extend(label.map(|label| (record.id.clone(), label)));
                }
                // The core adds a knob line's title and gap to what it measures, so the knob
                // line answers with its knob alone.
                let measured = match crate::common::first_of::<objc2_app_kit::NSSlider>(&view) {
                    Some(knob) if node.look == tessera_ui::toolkit::component::Look::KnobLine => {
                        self.rect(&knob)
                    }
                    // A label that takes a part of the room is wider than its text: the core
                    // asks for the width of the text, and the shares it rounds do not add up.
                    _ if node.layout.size == SizeRule::Fill
                        && view.downcast_ref::<NSTextField>().is_some() =>
                    {
                        Rect {
                            width: rect
                                .width
                                .min(view.intrinsicContentSize().width.ceil() as u32),
                            ..rect
                        }
                    }
                    _ => rect,
                };
                inventory.measures.insert(
                    record.id.clone(),
                    Size {
                        width: measured.width,
                        height: measured.height,
                    },
                );
                let control = record
                    .object
                    .as_ref()
                    .and_then(|object| object.downcast_ref::<NSView>())
                    .map_or(view.clone(), |own| own.retain());
                let name = NSAccessibility::accessibilityLabel(&*control)
                    .map(|label| label.to_string())
                    .filter(|label| !label.is_empty())
                    // A stack labelled by its heading is named by what the heading says.
                    .or_else(|| {
                        control
                            .accessibilityTitleUIElement()
                            .and_then(|title| title.downcast::<NSTextField>().ok())
                            .map(|heading| heading.stringValue().to_string())
                    })
                    .or_else(|| {
                        control
                            .downcast_ref::<NSButton>()
                            .map(|button| button.title().to_string())
                    })
                    .or_else(|| {
                        control
                            .downcast_ref::<NSTextField>()
                            .map(|field| field.stringValue().to_string())
                    })
                    .unwrap_or_default();
                // A box-only number shows no step, as the library reports it.
                let state = match &node.state {
                    NodeState::Number(number) if node.box_only => {
                        NodeState::Number(tessera_ui::toolkit::component::NumberState {
                            step: 0,
                            ..number.clone()
                        })
                    }
                    NodeState::Checked(_) | NodeState::Number(_) => node.state.clone(),
                    NodeState::Text(_) => control
                        .downcast_ref::<NSTextField>()
                        .map_or(NodeState::None, |field| {
                            NodeState::Text(field.stringValue().to_string())
                        }),
                    _ => NodeState::None,
                };
                inventory.peers.insert(
                    record.id.clone(),
                    PeerFacts {
                        role: record.role,
                        accessible_name: name,
                        rect,
                        state,
                        selected: control
                            .downcast_ref::<NSPopUpButton>()
                            // Item 0 of a pull-down is its title; the options follow it.
                            .and_then(|popup| {
                                let index = usize::try_from(popup.indexOfSelectedItem()).ok()?;
                                if popup.pullsDown() {
                                    index.checked_sub(1)
                                } else {
                                    Some(index)
                                }
                            })
                            .or(node
                                .selected
                                .filter(|_| control.downcast_ref::<NSPopUpButton>().is_none())),
                        enabled: control
                            .downcast_ref::<NSControl>()
                            .is_none_or(|control| control.isEnabled()),
                    },
                );
            }
            inventory
        }

        /// The list of the cycle and its sticky add row.
        fn gallery(&self) -> (&TreeNode, &TreeNode) {
            let gallery = self
                .tree
                .nodes()
                .find(|node| node.anchor.as_deref() == Some("layouts.gallery"))
                .expect("the page declares the cycle");
            let add = gallery
                .children
                .iter()
                .find(|child| child.layout.sticky)
                .expect("the cycle ends with its add row");
            (gallery, add)
        }
    }

    fn conforms(mtm: MainThreadMarker, width: f64, compact: bool) {
        let shown = Shown::new(mtm, width, compact);
        let inventory = shown.inventory(compact);
        let violations = peer_violations::<AppKitProfile>(&shown.tree, &AppKitTable, &inventory);
        shown.window.close();
        assert!(
            violations.is_empty(),
            "the Layouts page at {width} pt (compact {compact}) does not conform:\n{}",
            violations.join("\n")
        );
    }

    /// Narrow, the list is as tall as the core's cap, its rows scroll inside it and the add row
    /// stays at its foot, wherever the rows are scrolled to.
    fn the_narrow_cycle_scrolls_under_its_cap(mtm: MainThreadMarker) {
        let shown = Shown::new(mtm, NARROW, true);
        let (gallery, add) = shown.gallery();
        let cap = gallery
            .layout
            .compact_max_height
            .expect("the cycle declares its compact cap");
        let list = shown.view(&gallery.id).expect("the list has its view");
        let row = shown.view(&add.id).expect("the add row has its view");
        let frames = solve(
            &shown.tree,
            &AppKitTable,
            shown.inventory(true).viewport,
            Direction::Ltr,
            &shown.drawn,
            |node, width| shown.inventory(true).measure(node, width),
        );
        let solved = frames
            .iter()
            .find(|frame| frame.id == gallery.id)
            .expect("the list has a frame")
            .rect;
        let placed = shown.rect(&list);
        assert_eq!(solved.height, cap, "the solver caps the narrow list");
        assert!(
            placed.height.abs_diff(cap) <= 1,
            "the list is {} pt tall, the cap is {cap}",
            placed.height
        );
        // The list is drawn inside its card: the scroll view is under it, not its child.
        fn scroll_under(view: &NSView) -> Option<Retained<NSScrollView>> {
            view.subviews().iter().find_map(|child| {
                child
                    .downcast_ref::<NSScrollView>()
                    .map(|scroll| scroll.retain())
                    .or_else(|| scroll_under(&child))
            })
        }
        let scroll = scroll_under(&list).expect("the rows scroll in a scroll view inside the list");
        let document = scroll.documentView().expect("the rows are the document");
        assert!(
            document.frame().size.height > scroll.contentSize().height,
            "the rows are taller than the room the list gives them"
        );
        assert!(
            shown.rect(&row).height > 0,
            "the add row keeps its height under the cap"
        );
        let foot = |shown: &Shown| {
            let at = shown.rect(&row);
            let list = shown.rect(&list);
            (list.y + list.height).abs_diff(at.y + at.height)
        };
        assert!(
            foot(&shown) <= 1,
            "the add row ends the list before a scroll"
        );
        let clip = scroll.contentView();
        clip.scrollToPoint(NSPoint::new(0.0, document.frame().size.height));
        scroll.reflectScrolledClipView(&clip);
        settle(&shown.window);
        assert!(
            clip.bounds().origin.y > 0.0,
            "the rows scrolled inside the list"
        );
        assert!(
            foot(&shown) <= 1,
            "the add row ends the list after a scroll"
        );
        shown.window.close();
    }

    /// In German the hint over the card takes more lines than the heading over the list.
    fn the_wide_cycle_and_detail_share_their_edges(mtm: MainThreadMarker) {
        for language in ["en", "de"] {
            let shown = Shown::in_language(mtm, WIDE, false, language);
            let part = |suffix: &str| {
                let node = shown
                    .tree
                    .nodes()
                    .find(|node| node.id.to_string().ends_with(suffix))
                    .expect("the split declares its part");
                shown.rect(&shown.view(&node.id).expect("the part has its view"))
            };
            // The list of the cycle stands beside the card; the heading and the hint stand over
            // them.
            let (cycle, detail) = (part("/split/cycle/gallery"), part("/split/shown/detail"));
            assert!(
                cycle.y.abs_diff(detail.y) <= 1,
                "{language} top edges: {cycle:?}, {detail:?}"
            );
            assert!(
                cycle.height.abs_diff(detail.height) <= 1,
                "{language} heights: {cycle:?}, {detail:?}"
            );
            shown.window.close();
        }
    }

    /// The sample windows are a stepper: the box with an `NSStepper` beside it, no slider; and
    /// the picture of the layout takes the width of its card, as the box of the stepper does.
    fn the_sample_windows_are_a_stepper_and_the_picture_fills_its_card(mtm: MainThreadMarker) {
        fn find<T: objc2::DowncastTarget>(view: &NSView) -> bool {
            view.downcast_ref::<T>().is_some()
                || view.subviews().iter().any(|child| find::<T>(&child))
        }
        let shown = Shown::new(mtm, WIDE, false);
        let count = shown
            .tree
            .nodes()
            .find(|node| node.stepper)
            .expect("the page declares a stepper");
        let outer = shown.view(&count.id).expect("the stepper has its view");
        assert!(find::<objc2_app_kit::NSStepper>(&outer), "an NSStepper");
        assert!(!find::<objc2_app_kit::NSSlider>(&outer), "no slider");
        let picture = shown
            .tree
            .nodes()
            .find(|node| {
                node.preview
                    .is_some_and(|frame| frame.layout.is_some() && frame.cap_width.is_none())
            })
            .expect("the card shows the picture of a layout");
        let picture = shown.view(&picture.id).expect("the picture has its view");
        let (picture, number) = (shown.rect(&picture), shown.rect(&outer));
        assert!(
            picture.width + 2 >= number.width,
            "the picture is {} pt wide, the number {}",
            picture.width,
            number.width
        );
        shown.window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        let results = [
            run_case(mtm, "the_wide_page_is_placed_as_solve_says", || {
                conforms(mtm, WIDE, false);
            }),
            run_case(mtm, "the_narrow_page_is_placed_as_solve_says", || {
                conforms(mtm, NARROW, true);
            }),
            run_case(mtm, "the_narrow_cycle_scrolls_under_its_cap", || {
                the_narrow_cycle_scrolls_under_its_cap(mtm);
            }),
            run_case(mtm, "the_wide_cycle_and_detail_share_their_edges", || {
                the_wide_cycle_and_detail_share_their_edges(mtm);
            }),
            run_case(
                mtm,
                "the_sample_windows_are_a_stepper_and_the_picture_fills_its_card",
                || the_sample_windows_are_a_stepper_and_the_picture_fills_its_card(mtm),
            ),
        ];
        finish(&results);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
