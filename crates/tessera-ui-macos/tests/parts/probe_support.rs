// SPDX-License-Identifier: GPL-3.0-or-later
use crate::common::StatusProbe;
use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSBox, NSButton, NSColor, NSImageView, NSMenu,
    NSScreen, NSStackView, NSTextField, NSView, NSVisualEffectView, NSWindow,
};
use objc2_core_foundation::CGSize;
use objc2_foundation::NSString;
use objc2_quartz_core::CAMediaTiming;
use tessera_core::layout::LayoutId;
use tessera_i18n::Localizer;
use tessera_ui::HudSurface;
use tessera_ui::NativeTrayBackend;
use tessera_ui::UnsupportedOpener;
use tessera_ui::hud::{Hud, HudNotice};
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::EventSink;
use tessera_ui::toolkit::id::{NodeId, Surface};
use tessera_ui::toolkit::layout::Rect;
use tessera_ui::toolkit::native_exceptions::{EXCEPTIONS, ExceptionClass};
use tessera_ui::toolkit::realize::{Placement, Realizer};
use tessera_ui::toolkit::reference::reference_trees;
use tessera_ui::toolkit::tray::tray_menu;
use tessera_ui::tray::{TrayIcon, TrayMenuModel};
use tessera_ui_macos::peers::AppKitFactory;
use tessera_ui_macos::{AppKitHudSurface, set_reduce_motion_for_test};
use tessera_ui_platform_macos::tray::NativeStatusBarBackend;
use tessera_ui_test_support::conformance::{
    Realized, assert_probe_follows, node_draws_drawn_values, unchanged_by_probe,
};
use tessera_ui_test_support::test_support::restructured;

use crate::common::{run_case, settle, spin};

/// What a peer draws, read from its native view in thousandths of a point: the radius,
/// border and inset of an `NSBox`, the size of a picture.
type Drawn = Vec<i64>;

fn milli(value: f64) -> i64 {
    (value * 1000.0).round() as i64
}

fn deaf() -> EventSink {
    Rc::new(|_| {})
}

/// Realizes `tree` with `values` through a new factory, and reads every peer back.
fn realized(mtm: MainThreadMarker, tree: &Tree, values: &DrawnValues) -> Vec<Realized<Drawn>> {
    let mut realizer = Realizer::new(AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), deaf()));
    realizer
        .realize(
            tree,
            values,
            &Localizer::with_locale("en"),
            Placement::Containers,
        )
        .expect("containers need no frame");
    let peers = realizer.factory().peers();
    let window_id = NodeId::root(Surface::Preferences).child("window");
    let window = peers
        .iter()
        .find(|record| record.id == window_id)
        .and_then(|record| record.object.as_ref())
        .and_then(|object| object.downcast_ref::<NSWindow>())
        .map(Retained::from)
        .expect("the preferences tree has a window");
    settle(&window);
    let content = window.contentView().expect("the window has a content view");
    let height = content.bounds().size.height;

    let out = peers
        .iter()
        .filter_map(|record| {
            let object = record.object.as_ref()?;
            let view = object.downcast_ref::<NSView>()?;
            if view.window().as_deref() != Some(&*window) {
                return None;
            }
            let frame = content.convertRect_fromView(view.bounds(), Some(view));
            let y = if content.isFlipped() {
                frame.origin.y
            } else {
                height - frame.origin.y - frame.size.height
            };
            let to_u32 = |v: f64| v.round().max(0.0) as u32;
            let rect = Rect {
                x: to_u32(frame.origin.x),
                y: to_u32(y),
                width: to_u32(frame.size.width),
                height: to_u32(frame.size.height),
            };
            Some(Realized {
                id: record.id.clone(),
                rect,
                drawn: drawn(view),
                draws: node_draws_drawn_values(tree.get(&record.id)?),
            })
        })
        .collect();
    window.close();
    out
}

/// The size of the picture of `view`: of its image, or, before a frame is prepared (this window
/// is never shown), the size the view asks for, which is the size it prepares.
fn picture_size(view: &NSImageView) -> Option<Drawn> {
    let size = view
        .image()
        .map_or_else(|| view.intrinsicContentSize(), |image| image.size());
    (size.width > 0.0).then(|| vec![milli(size.width), milli(size.height)])
}

fn drawn(view: &NSView) -> Drawn {
    if let Some(card) = view.downcast_ref::<NSBox>() {
        let inset = card.contentView().map_or((0.0, 0.0), |inner| {
            let frame = inner.frame();
            (frame.origin.x, frame.origin.y)
        });
        // The padding of the card is where its content stack stands inside it: the stack is
        // pinned to the card by constraints, so no property of the box carries the padding.
        let mut parts: Vec<Retained<NSView>> = card.subviews().iter().collect();
        if let Some(inner) = card.contentView() {
            parts.extend(inner.subviews().iter());
        }
        let stack = parts
            .into_iter()
            .find(|part| part.downcast_ref::<NSStackView>().is_some());
        let padding = stack.map_or((0.0, 0.0), |stack| {
            let at = stack.convertRect_toView(stack.bounds(), Some(view));
            (at.origin.x, at.origin.y)
        });
        return vec![
            milli(card.cornerRadius()),
            milli(card.borderWidth()),
            milli(inset.0),
            milli(inset.1),
            milli(padding.0),
            milli(padding.1),
        ];
    }
    // The board's card frames expose its flow, including the gap and wrapping.
    if view.class().name().to_str() == Ok("TesseraWrapBoard") {
        return view
            .subviews()
            .iter()
            .flat_map(|card| {
                let frame = card.frame();
                [
                    milli(frame.origin.x),
                    milli(frame.origin.y),
                    milli(frame.size.width),
                    milli(frame.size.height),
                ]
            })
            .collect();
    }
    if let Some(size) = view.downcast_ref::<NSImageView>().and_then(picture_size) {
        return size;
    }
    // The thumbnail of a layout card: a holder whose picture is the drawing.
    if let Some(size) = view.downcast_ref::<NSStackView>().and_then(|holder| {
        holder
            .arrangedSubviews()
            .iter()
            .find_map(|inner| inner.downcast::<NSImageView>().ok())
            .and_then(|picture| picture_size(&picture))
    }) {
        return size;
    }
    // The pill of a toast: the radius of its layer, its padding and the gap of its parts.
    if let Some(pill) = view.downcast_ref::<NSStackView>()
        && let Some(layer) = pill.layer()
        && layer.cornerRadius() > 0.0
    {
        let padding = pill.edgeInsets();
        return vec![
            milli(layer.cornerRadius()),
            milli(padding.left),
            milli(padding.right),
            milli(padding.top),
            milli(pill.spacing()),
        ];
    }
    // A tag pill answers its text field: the radius and outline of the surface under it and
    // the padding of the stack that holds it.
    // SAFETY: the view is alive and read on the main thread, as every view of the probe.
    let holder = unsafe { view.superview() };
    if view.downcast_ref::<NSTextField>().is_some()
        && let Some(pill) = holder.and_then(|holder| holder.downcast::<NSStackView>().ok())
        && let Some(surface) = pill
            .subviews()
            .iter()
            .next()
            .and_then(|first| first.downcast::<NSBox>().ok())
    {
        let padding = pill.edgeInsets();
        return vec![
            milli(surface.cornerRadius()),
            milli(surface.borderWidth()),
            milli(padding.left),
            milli(padding.top),
        ];
    }
    // A chip: the radius and the outline of its layer, and what it adds around its title.
    if let Some(chip) = view.downcast_ref::<NSButton>()
        && let Some(layer) = chip.layer()
        && layer.cornerRadius() > 0.0
    {
        let title = chip.cell().map_or(CGSize::ZERO, |cell| cell.cellSize());
        let size = chip.intrinsicContentSize();
        return vec![
            milli(layer.cornerRadius()),
            milli(layer.borderWidth()),
            milli(size.width - title.width),
            milli(size.height - title.height),
        ];
    }
    Vec::new()
}

/// The entries of the tray menu, published to a status item with `values` and read back
/// from the native `NSMenu`: an entry sits where its index in its menu and its depth say,
/// and draws the size of the picture it carries (the thumbnail of a layout).
fn tray_realized(tree: &Tree, values: &DrawnValues) -> Vec<Realized<Drawn>> {
    fn read(node: &TreeNode, menu: &NSMenu, depth: u32, out: &mut Vec<Realized<Drawn>>) {
        assert_eq!(
            menu.numberOfItems() as usize,
            node.children.len(),
            "{}: the menu has an entry for each child",
            node.id
        );
        for (index, child) in node.children.iter().enumerate() {
            let item = menu
                .itemAtIndex(index as isize)
                .expect("an entry for each child");
            out.push(Realized {
                id: child.id.clone(),
                rect: Rect {
                    x: depth,
                    y: index as u32,
                    width: 0,
                    height: 0,
                },
                drawn: item.image().map_or_else(Vec::new, |image| {
                    let size = image.size();
                    vec![milli(size.width), milli(size.height)]
                }),
                draws: false,
            });
            if let Some(submenu) = item.submenu() {
                read(child, &submenu, depth + 1, out);
            }
        }
    }
    let backend = NativeStatusBarBackend::new(*values);
    backend
        .publish(TrayIcon::Enabled, tree, &Localizer::with_locale("en"))
        .expect("the status item takes the menu");
    let menu = backend.attached_menu().expect("the status item has a menu");
    let mut out = Vec::new();
    read(tree.root(), &menu, 0, &mut out);
    backend.remove().expect("the status item goes");
    out
}

/// The visible `T`s anywhere under `view`: the factory nests the parts of the card in stacks.
fn visible<T: objc2::DowncastTarget>(view: &NSView) -> Vec<Retained<T>> {
    let mut found = Vec::new();
    for inner in view.subviews() {
        if inner.isHidden() {
            continue;
        }
        found.extend(visible::<T>(&inner));
        if let Ok(inner) = inner.downcast::<T>() {
            found.push(inner);
        }
    }
    found
}

/// A probe value is read back from the native card, and differs from the default `other`
/// (a probe equal to the default would prove nothing).
fn is_probe(read: f64, value: f64, other: f64, what: &str) {
    assert!(
        (value - other).abs() > f64::EPSILON,
        "{what}: the probe {value} equals the default"
    );
    assert!(
        (read - value).abs() < 0.51,
        "{what}: the card reads {read}, the probe says {value} (the default says {other})"
    );
}

/// The probe over a surface the system draws: its realizer exists and builds the node, and
/// nothing is read back from it. Every node is named as the closed exception `symbol` in
/// `file`, so the exception is exercised here and listed in the core.
fn the_system_drawn_surface_is_a_named_exception(
    mtm: MainThreadMarker,
    tree: &Tree,
    kind: NodeKind,
    has_object: bool,
    file: &str,
    symbol: &str,
) {
    assert!(
        EXCEPTIONS.iter().any(|e| e.class == ExceptionClass::E4
            && e.provider == "tessera-ui-macos"
            && e.file == file
            && e.symbol == symbol),
        "{file}: {symbol} is not a listed exception"
    );
    let exempt: Vec<_> = tree
        .nodes()
        .map(|node| (node.id.clone(), ExceptionClass::E4))
        .collect();
    let published = |values: &DrawnValues| -> Vec<Realized<Drawn>> {
        let mut realizer =
            Realizer::new(AppKitFactory::new(mtm, Arc::new(UnsupportedOpener), deaf()));
        realizer
            .realize(
                tree,
                values,
                &Localizer::with_locale("en"),
                Placement::Containers,
            )
            .expect("the system-drawn surface is published");
        let peers = realizer.factory().peers();
        let record = peers
            .iter()
            .find(|record| record.id == tree.root().id)
            .expect("the realizer made the node");
        assert_eq!(record.kind, kind);
        assert_eq!(record.object.is_some(), has_object, "{:?}", record.id);
        if let Some(window) = record
            .object
            .as_ref()
            .and_then(|o| o.downcast_ref::<NSWindow>())
        {
            window.close();
        }
        tree.nodes()
            .map(|node| Realized {
                id: node.id.clone(),
                rect: Rect {
                    x: 0,
                    y: 0,
                    width: 0,
                    height: 0,
                },
                drawn: Drawn::new(),
                draws: false,
            })
            .collect()
    };
    let before = published(&DrawnValues::DEFAULT);
    let after = published(&tessera_ui_test_support::test_support::DRAWN_PROBE);
    assert_probe_follows(&before, &after, &exempt);
}
