// SPDX-License-Identifier: GPL-3.0-or-later
//! Geometry and painted styles in the narrow preferences window.
use super::*;

#[test]
#[ignore = "live session: requires a GTK display"]
fn compact_code_stays_on_one_line() {
    gtk4::test_synced(|| {
        let code = "tessera --debug-info";
        let text = format!("See the report with {code}.");
        let label = gtk4::Label::new(Some(&text));
        label.set_wrap(true);
        peer_core::set_code_run(&label, &text, code);
        let layout = label.layout().copy();
        let width = layout.pixel_size().0;
        let start = text.find(code).unwrap() as i32;
        for w in width * 2 / 3..width {
            layout.set_width(w * gtk4::pango::SCALE);
            for line in layout.lines_readonly() {
                let at = line.start_index();
                assert!(
                    at <= start || at >= start + code.len() as i32,
                    "break at {at}"
                );
            }
        }
    });
}

#[test]
#[ignore = "live session: requires a GTK display"]
fn compact_controls_and_fold_keep_their_spacing() {
    gtk4::test_synced(|| {
        let app = gtk4::Application::builder()
            .application_id("app.tesseratiling.Tessera.CompactTest")
            .flags(gtk4::gio::ApplicationFlags::NON_UNIQUE)
            .build();
        let localizer = Rc::new(Localizer::with_locale("en"));
        let mut realizer = Realizer::new(GtkFactory::new(
            &app,
            Rc::clone(&localizer),
            Rc::new(|_| {}),
        ));
        let root = NodeId::root(TreeSurface::Preferences);
        let row = root.child("row");
        let fold = root.child("fold");
        let body = fold.child("body");
        let tree = Tree::new(
            TreeNode::new(root, NodeKind::Window)
                .with_child(
                    TreeNode::new(row.clone(), NodeKind::ListRow)
                        .with_layout(LayoutSpec {
                            axis: Axis::Horizontal,
                            compact: Compact::Wrap,
                            gap: Some(Spacing::Related),
                            ..LayoutSpec::of(NodeKind::ListRow)
                        })
                        .with_children(["first", "second"].map(|name| {
                            TreeNode::new(row.child(name), NodeKind::Button)
                                .with_text(TextRef::verbatim("Action"))
                        })),
                )
                .with_child(
                    TreeNode::new(fold, NodeKind::Fold)
                        .with_state(NodeState::Checked(true))
                        .with_child(
                            TreeNode::new(body.clone(), NodeKind::Group)
                                .with_layout(LayoutSpec {
                                    pad: Some(Spacing::ControlPadH),
                                    ..LayoutSpec::of(NodeKind::Group)
                                })
                                .with_child(
                                    TreeNode::new(body.child("note"), NodeKind::Note)
                                        .with_text(TextRef::verbatim("Report")),
                                ),
                        ),
                ),
        )
        .unwrap();
        realizer
            .realize(
                &tree,
                &DrawnValues::for_design(Design::Gnome),
                &localizer,
                Placement::Containers,
            )
            .unwrap();
        realizer.factory().set_compact(true);
        let native = |id: &NodeId| realizer.factory().native(id).unwrap();
        let a = native(&row.child("first"));
        let b = native(&row.child("second"));
        let flow = a.parent().unwrap();
        let w = a
            .measure(gtk4::Orientation::Horizontal, -1)
            .1
            .max(b.measure(gtk4::Orientation::Horizontal, -1).1);
        let h = flow.measure(gtk4::Orientation::Vertical, w).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, w, h), -1);
        let a = a.compute_bounds(&flow).unwrap();
        let b = b.compute_bounds(&flow).unwrap();
        assert!((a.x() - b.x()).abs() < 1.0 && b.y() > a.y() + a.height());
        let content = native(&body.child("note")).parent().unwrap();
        assert_eq!(
            content.margin_start(),
            px(GnomeHig.spacing(Spacing::ControlPadH))
        );
    });
}

#[allow(deprecated)]
fn pixel(widget: &impl IsA<gtk4::Widget>, x: usize, y: usize) -> [u8; 4] {
    use gtk4::cairo;
    let snapshot = gtk4::Snapshot::new();
    let style = widget.style_context();
    snapshot.render_background(&style, 0., 0., 40., 40.);
    snapshot.render_frame(&style, 0., 0., 40., 40.);
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 40, 40).unwrap();
    if let Some(node) = snapshot.to_node() {
        node.draw(&cairo::Context::new(&surface).unwrap());
    }
    let start = (40 * y + x) * 4;
    let data = surface.data().unwrap();
    data[start..start + 4].try_into().unwrap()
}

#[test]
#[ignore = "live session: requires a GTK display"]
#[allow(deprecated)]
fn compact_plain_chrome_uses_control_ink_and_card_edges() {
    use crate::preferences::style::{WINDOW_CLASS, XFCE_CLASS, stylesheet};
    use tessera_ui_tables::gtk::DARK_CLASS;
    gtk4::test_synced(|| {
        let window = gtk4::Window::new();
        window.add_css_class(WINDOW_CLASS);
        window.add_css_class(COMPACT_CLASS);
        let provider = gtk4::CssProvider::new();
        provider.load_from_string(&stylesheet(&DrawnValues::for_design(Design::Gnome)));
        let display = gtk4::prelude::WidgetExt::display(&window);
        gtk4::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
        let column = gtk4::Box::new(gtk4::Orientation::Vertical, 0);
        window.set_child(Some(&column));
        let bar = gtk4::HeaderBar::new();
        let title = gtk4::Label::new(Some("Areas and windows"));
        title.add_css_class(GnomeHig.text_size_class(Text::Title));
        title.add_css_class(GnomeHig.text_class(Text::Title));
        bar.set_title_widget(Some(&title));
        window.set_titlebar(Some(&bar));
        let body = gtk4::Label::new(Some("Areas and windows"));
        column.append(&body);
        assert!(title.layout().pixel_size().1 <= body.layout().pixel_size().1 + 1);
        let list = gtk4::ListBox::new();
        list.add_css_class("tessera-window-list");
        column.append(&list);
        let table = gtk4::ListBox::new();
        table.add_css_class("tessera-boxed");
        column.append(&table);
        for card in [&list, &table] {
            assert!(card.style_context().border().left() > 0);
            assert!(pixel(card, 0, 0)[3] < pixel(card, 0, 20)[3]);
        }
        let restore = gtk4::Button::with_label("Restore");
        restore.add_css_class("tessera-plain-button");
        column.append(&restore);
        let step = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
        step.add_css_class("tessera-stepper");
        let minus = gtk4::Button::with_label("−");
        minus.add_css_class("tessera-stepper-button");
        step.append(&minus);
        step.append(&gtk4::Label::new(Some("1")));
        column.append(&step);
        for button in [&restore, &minus] {
            button.set_sensitive(false);
            let alpha = button.child().unwrap().color().alpha();
            assert!((0.45..=0.75).contains(&alpha), "disabled alpha {alpha}");
        }
        assert!(minus.style_context().border().right() > 0);
        window.add_css_class(XFCE_CLASS);
        window.add_css_class(DARK_CLASS);
        let frame = gtk4::Frame::new(None);
        frame.add_css_class("tessera-group-frame");
        column.append(&frame);
        assert!(
            frame
                .style_context()
                .lookup_color("theme_base_color")
                .is_some()
        );
        assert_eq!(pixel(&frame, 20, 20), pixel(&list, 20, 20));
        assert!(minus.style_context().border().right() > 0);
        gtk4::style_context_remove_provider_for_display(&display, &provider);
        window.destroy();
    });
}
