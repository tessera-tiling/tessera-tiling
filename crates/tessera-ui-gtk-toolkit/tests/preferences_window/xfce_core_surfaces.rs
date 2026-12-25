// SPDX-License-Identifier: GPL-3.0-or-later
//! On Xfce the health-strip grid, an opened fold and the tester's success verdict follow the
//! core's values at the compact and the wide width, in the light and the dark scheme.

use crate::dialog_fit_430::{SchemeRestore, owner_at, set_scheme};
use crate::support;

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_i18n::Localizer;
use tessera_ui::SectionId;
use tessera_ui::preferences::{OpenWindowRow, OpenWindows};
use tessera_ui::toolkit::component::Level;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::layout::{TranslationTable, grid_columns};
use tessera_ui::toolkit::names::Measure;
use tessera_ui_gtk_toolkit::preferences::PlainLook;
use tessera_ui_tables::gtk::XfceGreybird;

/// The most cards the core lets the health strip put on a line.
const STRIP_MAX: u32 = 4;

fn schemes() -> [(i32, bool); 4] {
    [(430, false), (430, true), (1120, false), (1120, true)]
}

fn children(parent: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut found = Vec::new();
    let mut child = parent.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        found.push(widget);
    }
    found
}

fn first_line(strip: &gtk4::Widget, cards: &[gtk4::Widget]) -> usize {
    let top = |card: &gtk4::Widget| card.compute_bounds(strip).expect("bounds").y();
    let first = top(&cards[0]);
    cards
        .iter()
        .take_while(|c| (top(c) - first).abs() < 1.0)
        .count()
}

fn core_track(open: &support::OpenPreferences, cards: &[gtk4::Widget]) -> u32 {
    use tessera_ui::preferences::{AboutState, pages::about};
    use tessera_ui::toolkit::component::Tree;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Size, grid_track};

    let localizer = Rc::new(Localizer::with_locale("en"));
    let state = AboutState::new(open.model.clone(), Rc::clone(&localizer));
    let page = about::page(
        &NodeId::root(Surface::Preferences).child("content"),
        &state,
        &open.model,
    );
    let health = page
        .children
        .into_iter()
        .find(|node| node.id.name() == Some("health"))
        .expect("core health strip");
    let tree = Tree::new(health).expect("valid health tree");
    let health = tree.root();
    grid_track(
        &tree,
        health,
        &XfceGreybird,
        false,
        &open.model.drawn,
        |node, width| {
            let index = health
                .children
                .iter()
                .position(|card| node.id.is_child_of(&card.id))
                .expect("health text belongs to a card");
            let text = node.text.as_ref().expect("health text").resolve(&localizer);
            let label = support::widgets_under(&cards[index])
                .into_iter()
                .filter_map(|widget| widget.downcast::<gtk4::Label>().ok())
                .find(|label| label.text() == text)
                .expect("health text widget");
            let across = label.margin_start() + label.margin_end();
            let available = i32::try_from(width).unwrap_or(i32::MAX);
            let wide = (label.measure(gtk4::Orientation::Horizontal, -1).1.max(0) - across)
                .clamp(0, available);
            let high = label
                .measure(gtk4::Orientation::Vertical, wide + across)
                .1
                .max(0);
            Size {
                width: wide as u32,
                height: high as u32,
            }
        },
        u32::MAX,
    )
    .expect("health grid track")
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_health_strip_wraps_during_allocation_before_the_next_frame() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let open = owner_at(SectionId::About.id(), "xfceStripAllocation", 1120);
        let strip = support::widgets_under(&open.page(SectionId::About))
            .into_iter()
            .find(|w| w.is::<gtk4::FlowBox>() && w.has_css_class("tessera-board"))
            .expect("the health strip");
        let flow = strip.downcast_ref::<gtk4::FlowBox>().expect("a flow");
        let cards = children(&strip);
        assert_eq!(cards.len(), STRIP_MAX as usize);

        // Reproduce a late natural width without relying on a particular font or theme.
        // Keep the real flow items and the four-column cap present before the first layout.
        let label = gtk4::Label::new(Some(&"wide ".repeat(20)));
        label.set_wrap(true);
        cards[0]
            .downcast_ref::<gtk4::FlowBoxChild>()
            .expect("flow item")
            .set_child(Some(&label));
        flow.set_max_children_per_line(STRIP_MAX);
        let (minimum, track, ..) = label.measure(gtk4::Orientation::Horizontal, -1);
        assert!(
            track > minimum && track > XfceGreybird.metric(Measure::GalleryCardMinWidth) as i32
        );
        let gap = flow.column_spacing();
        let boundary = STRIP_MAX * (track as u32 + gap) - gap;
        // No main-loop iteration between allocations. The second is one pixel too narrow.
        for (width, columns) in [(boundary, 4), (boundary - 1, 3)] {
            let height = strip.measure(gtk4::Orientation::Vertical, width as i32).1;
            strip.allocate(
                width as i32 + strip.margin_start() + strip.margin_end(),
                height,
                -1,
                None,
            );
            let want = grid_columns(
                strip.width() as u32,
                gap,
                track as u32,
                STRIP_MAX,
                cards.len(),
            );
            assert_eq!(want, columns, "the allocation must cross the boundary");
            assert_eq!(
                first_line(&strip, &cards),
                want as usize,
                "width={width} track={track} gap={gap}"
            );
        }
        open.window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn a_grid_measures_its_track_once_mounted_in_its_window() {
    use tessera_ui::toolkit::component::{Look, NodeKind, TextRef, Tree, TreeNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::{Align, Axis, LayoutSpec, Size, SizeRule, grid_track};
    use tessera_ui::toolkit::names::Spacing;
    use tessera_ui::toolkit::realize::{Placement, Realizer};
    use tessera_ui_gtk_toolkit::peers::GtkFactory;
    use tessera_ui_gtk_toolkit::preferences::LookFactory;

    struct RemoveCss(gtk4::gdk::Display, gtk4::CssProvider);
    impl Drop for RemoveCss {
        fn drop(&mut self) {
            gtk4::style_context_remove_provider_for_display(&self.0, &self.1);
        }
    }

    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let display = gtk4::gdk::Display::default().expect("display");
        let provider = gtk4::CssProvider::new();
        provider.load_from_string("window.tessera-grid-mount-test label { font-size: 6px; }");
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION + 1,
        );
        let _css = RemoveCss(display, provider);

        let app = support::application("app.tesseratiling.test.gridMountTrack");
        let localizer = Rc::new(Localizer::with_locale("en"));
        let grid_id = NodeId::root(Surface::Preferences).child("grid");
        let mut grid_node =
            TreeNode::new(grid_id.clone(), NodeKind::Group).with_layout(LayoutSpec {
                axis: Axis::Horizontal,
                align: Align::Stretch,
                gap: Some(Spacing::Related),
                wrap: true,
                grid: Some((Measure::GalleryCardMinWidth, STRIP_MAX)),
                ..LayoutSpec::of(NodeKind::Group)
            });
        for key in ["a", "b", "c", "d"] {
            let card_id = grid_id.keyed("card", key);
            grid_node = grid_node.with_child(
                TreeNode::new(card_id.clone(), NodeKind::Card)
                    .with_look(Look::StatusBanner)
                    .with_layout(LayoutSpec {
                        flush: true,
                        align: Align::Stretch,
                        gap: Some(Spacing::Tight),
                        pad: Some(Spacing::Related),
                        size: SizeRule::AtLeast(Measure::GalleryCardMinWidth),
                        ..LayoutSpec::of(NodeKind::Card)
                    })
                    .with_child(
                        TreeNode::new(card_id.child("title"), NodeKind::Info)
                            .with_text(TextRef::verbatim("Reconciliation and shortcuts status")),
                    ),
            );
        }
        let tree = Tree::new(grid_node).expect("valid grid tree");
        let drawn = DrawnValues::DEFAULT;
        let mut realizer = Realizer::new(
            GtkFactory::new(&app, Rc::clone(&localizer), Rc::new(|_| {})).with_table(XfceGreybird),
        );
        realizer
            .realize(&tree, &drawn, &localizer, Placement::Containers)
            .expect("the grid realizes");

        let measure_track = |realizer: &Realizer<GtkFactory>| {
            grid_track(
                &tree,
                tree.root(),
                &XfceGreybird,
                false,
                &drawn,
                |node, width| {
                    let Some(widget) = realizer.factory().native(&node.id) else {
                        return Size {
                            width: 0,
                            height: 0,
                        };
                    };
                    let across = widget.margin_start() + widget.margin_end();
                    let available = i32::try_from(width).unwrap_or(i32::MAX);
                    let wide = (widget.measure(gtk4::Orientation::Horizontal, -1).1.max(0)
                        - across)
                        .clamp(0, available);
                    let high = widget
                        .measure(gtk4::Orientation::Vertical, wide + across)
                        .1
                        .max(0);
                    Size {
                        width: wide as u32,
                        height: high as u32,
                    }
                },
                u32::MAX,
            )
            .expect("grid track")
        };

        let detached_track = measure_track(&realizer);
        let root = realizer.factory().native(&grid_id).expect("the grid root");
        let window = gtk4::Window::new();
        window.add_css_class("tessera-grid-mount-test");
        window.set_child(Some(&root));
        realizer.factory_mut().mounted();
        let mounted_track = measure_track(&realizer);
        assert!(
            detached_track > mounted_track,
            "window CSS must shrink the grid labels ({detached_track} vs {mounted_track})"
        );

        let strip = support::widgets_under(&root)
            .into_iter()
            .find(|w| w.is::<gtk4::FlowBox>() && w.has_css_class("tessera-board"))
            .expect("the grid flow");
        let flow = strip.downcast_ref::<gtk4::FlowBox>().expect("a flow");
        let gap = flow.column_spacing();
        let target_width = STRIP_MAX * (mounted_track + gap) - gap;
        window.set_default_size(target_width as i32, 300);
        window.present();
        support::settle_until("the grid to be allocated", || strip.width() > 0);
        support::settle();

        let width = u32::try_from(strip.width()).unwrap_or(0);
        assert_eq!(
            grid_columns(width, gap, mounted_track, STRIP_MAX, 4),
            STRIP_MAX,
            "width={width} mounted_track={mounted_track} gap={gap}"
        );
        assert!(
            grid_columns(width, gap, detached_track, STRIP_MAX, 4) < STRIP_MAX,
            "width={width} detached_track={detached_track} gap={gap}"
        );
        assert_eq!(
            flow.max_children_per_line(),
            STRIP_MAX,
            "width={width} mounted_track={mounted_track} detached_track={detached_track} gap={gap}"
        );
        window.destroy();
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_health_strip_wraps_into_the_columns_the_core_declares() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _restore = SchemeRestore::new(&settings);
        for (width, dark) in schemes() {
            set_scheme(&settings, dark);
            let open = owner_at(
                SectionId::About.id(),
                &format!("xfceStrip{width}{dark}"),
                width,
            );
            support::settle();
            let page = open.page(SectionId::About);
            support::settle_until("the page to be allocated", || page.width() > 0);
            support::settle();
            let strip = support::widgets_under(&page)
                .into_iter()
                .find(|w| w.is::<gtk4::FlowBox>() && w.has_css_class("tessera-board"))
                .expect("the health strip");
            let flow = strip.downcast_ref::<gtk4::FlowBox>().expect("a flow");
            let cards = children(&strip);
            let least = cards
                .iter()
                // The core's track: the widest card with its texts on one line, its natural width.
                // Measure the card independently of the width its flow item reports.
                .filter_map(gtk4::Widget::first_child)
                .map(|card| card.measure(gtk4::Orientation::Horizontal, -1).1)
                .max()
                .unwrap_or(0)
                .max(XfceGreybird.metric(Measure::GalleryCardMinWidth) as i32);
            let want = grid_columns(
                u32::try_from(strip.width()).unwrap_or(0),
                flow.column_spacing(),
                u32::try_from(least).unwrap_or(0),
                STRIP_MAX,
                cards.len(),
            ) as usize;
            let line = first_line(&strip, &cards);
            assert_eq!(
                line,
                want,
                "{width}px dark={dark}: the first line holds the core's columns; strip={} natural_track={least} core_track_now={} spacing={} max_columns={}",
                strip.width(),
                core_track(&open, &cards),
                flow.column_spacing(),
                flow.max_children_per_line(),
            );
            for card in &cards {
                let right = card.compute_bounds(&strip).expect("bounds").x() + card.width() as f32;
                assert!(
                    right <= strip.width() as f32 + 1.0,
                    "{width}px dark={dark}: a card overflows"
                );
            }
            // A sibling can take space without changing the viewport. Move
            // the grid across a column boundary without resizing the window.
            if want > 1 {
                let old = strip.width();
                let margin = strip.margin_end();
                strip.set_margin_end(margin + least + flow.column_spacing() as i32);
                support::settle_until("the strip to receive less room", || strip.width() < old);
                support::settle();
                let narrow = grid_columns(
                    strip.width() as u32,
                    flow.column_spacing(),
                    least as u32,
                    STRIP_MAX,
                    cards.len(),
                );
                assert_eq!(flow.max_children_per_line(), narrow);
                strip.set_margin_end(margin);
                support::settle_until("the original strip allocation", || strip.width() == old);
                support::settle();
                assert_eq!(flow.max_children_per_line() as usize, want);
            }
            open.window.destroy();
            support::settle();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn an_opened_fold_has_the_core_header_height_and_its_body_right_below() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _restore = SchemeRestore::new(&settings);
        let title = Localizer::with_locale("en").text("ui-section-debug-details");
        for (width, dark) in schemes() {
            set_scheme(&settings, dark);
            let open = owner_at(
                SectionId::About.id(),
                &format!("xfceFold{width}{dark}"),
                width,
            );
            support::settle();
            let page = open.page(SectionId::About);
            support::settle_until("the page to be allocated", || page.width() > 0);
            support::settle();
            let toggle = support::widgets_under(&page)
                .into_iter()
                .filter(|w| w.has_css_class("tessera-fold"))
                .find_map(|w| {
                    let mut texts = Vec::new();
                    support::texts_under(&w, &mut texts);
                    texts.first().is_some_and(|t| *t == title).then_some(w)
                })
                .and_downcast::<gtk4::ToggleButton>()
                .expect("the report fold");
            let card = toggle.parent().expect("the fold card");
            let body = toggle.next_sibling().expect("the fold body");
            let before = toggle.compute_bounds(&card).expect("bounds");
            toggle.emit_clicked();
            support::settle_until("the body to open", || {
                body.is_visible() && body.height() > 0
            });
            support::settle();
            let header = toggle.compute_bounds(&card).expect("bounds");
            let below = body.compute_bounds(&card).expect("bounds");
            let label = format!("{width}px dark={dark}");
            assert_eq!(
                (header.x(), header.y(), header.width()),
                (before.x(), before.y(), before.width()),
                "{label}: the header keeps its place when the fold opens"
            );
            assert_eq!(
                header.height().round() as u32,
                XfceGreybird.metric(Measure::MinRowHeight),
                "{label}: the header is as tall as the core's minimum row"
            );
            assert!(
                (below.y() - (header.y() + header.height())).abs() < 1.0,
                "{label}: the body starts under the header"
            );
            open.window.destroy();
            support::settle();
        }
    });
}

#[test]
#[ignore = "live session: run with --ignored under the live-session harness"]
fn the_success_verdict_carries_the_core_role_in_both_schemes() {
    gtk4::test_synced(|| {
        gtk4::init().expect("GTK display is available");
        let _exclusive = support::exclusive();
        let settings = gtk4::Settings::default().expect("settings");
        let _restore = SchemeRestore::new(&settings);
        for (width, dark) in schemes() {
            set_scheme(&settings, dark);
            let open = support::new_pages(Rc::new(PlainLook::xfce()))
                .id(&format!("xfceVerdict{width}{dark}"))
                .locale("en")
                .size(width, 780)
                .open_windows(OpenWindows::Listed(vec![OpenWindowRow {
                    identity: Default::default(),
                    app_name: None,
                    size: None,
                    app: "firefox".to_owned(),
                    instance: "firefox".to_owned(),
                    title: None,
                    placement: None,
                    workspace: None,
                }]))
                .open();
            open.window.present();
            support::section_stack(open.window.upcast_ref())
                .set_visible_child_name(SectionId::Rules.id());
            support::settle();
            let page = open.page(SectionId::Rules);
            support::settle_until("the page to be allocated", || page.width() > 0);
            support::settle();
            let verdict = support::widgets_under(&page)
                .into_iter()
                .find(|w| w.has_css_class("tessera-verdict"))
                .expect("the verdict");
            let scheme = if dark {
                DrawnValues::DEFAULT.dark
            } else {
                DrawnValues::DEFAULT.light
            };
            assert_eq!(
                verdict.has_css_class("tessera-verdict-success"),
                scheme.verdict_fill(Level::Success) == scheme.accent_soft,
                "{width}px dark={dark}: the verdict carries the role the core resolves"
            );
            open.window.destroy();
            support::settle();
        }
    });
}
