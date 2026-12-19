// SPDX-License-Identifier: GPL-3.0-or-later
//! The columns a row of a table declares (`Columns`, `.matrix .mrow`): every row of the table
//! puts its title in a column of the same width, empty in a row with no title (the head), and
//! each part in an equal share of the rest, so the head names stand over their cells.
//!
//! Native-Check: GtkBox / GtkGrid - docs.gtk.org/gtk4/class.Box.html, class.Grid.html - ABSENT:
//! each row is its own box, sized from its own title, and a grid spans one widget only; GTK has
//! no column width shared by sibling rows. Only the layout manager of the row's line and of its
//! parts changes: the widths come from the core's `Columns::title_width`; the widgets stay native.
//! Repo-Check: rg 'RowColumns' crates/tessera-ui-gtk-toolkit/src -> this file and host/layout.rs

use std::cell::{Cell, RefCell};

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use tessera_ui::toolkit::layout::Columns;

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct RowColumns {
        /// The columns of the row, and the gap between two of them, in points.
        pub(super) columns: Cell<Option<(Columns, u32)>>,
        /// Whether the widget is the row's line (the title column, then the parts) rather than
        /// the box of its parts.
        pub(super) line: Cell<bool>,
        /// The layout the widget had before, put back when the row leaves its columns.
        pub(super) before: RefCell<Option<gtk4::LayoutManager>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for RowColumns {
        const NAME: &'static str = "TesseraRowColumns";
        type Type = super::RowColumns;
        type ParentType = gtk4::LayoutManager;
    }

    impl ObjectImpl for RowColumns {}

    impl LayoutManagerImpl for RowColumns {
        fn request_mode(&self, _widget: &gtk4::Widget) -> gtk4::SizeRequestMode {
            gtk4::SizeRequestMode::ConstantSize
        }

        fn measure(
            &self,
            widget: &gtk4::Widget,
            orientation: gtk4::Orientation,
            _for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let children = super::shown(widget);
            let sizes: Vec<(i32, i32)> = children
                .iter()
                .map(|child| {
                    let (least, natural, _, _) = child.measure(orientation, -1);
                    (least, natural)
                })
                .collect();
            if orientation == gtk4::Orientation::Vertical {
                let least = sizes.iter().map(|size| size.0).max().unwrap_or(0);
                let natural = sizes.iter().map(|size| size.1).max().unwrap_or(0);
                return (least, natural, -1, -1);
            }
            let (columns, gap) = self.columns.get().unwrap_or((
                Columns {
                    least: 0,
                    title: 0,
                    part: 1,
                },
                0,
            ));
            let gap = super::px(gap);
            if self.line.get() {
                // The title column (never under its least width), the gap, then the parts.
                let (title, parts) = sizes.split_at(sizes.len().saturating_sub(1));
                let least = super::px(columns.least);
                let title_least = title.iter().map(|size| size.0).sum::<i32>().max(least);
                let title_natural = title.iter().map(|size| size.1).sum::<i32>().max(least);
                let parts = parts.first().copied().unwrap_or_default();
                return (
                    title_least + gap + parts.0,
                    title_natural + gap + parts.1,
                    -1,
                    -1,
                );
            }
            // Equal shares: each as wide as the widest part asks.
            let count = i32::try_from(sizes.len()).unwrap_or(i32::MAX);
            let gaps = gap * (count - 1).max(0);
            let least = sizes.iter().map(|size| size.0).max().unwrap_or(0);
            let natural = sizes.iter().map(|size| size.1).max().unwrap_or(0);
            (least * count + gaps, natural * count + gaps, -1, -1)
        }

        fn allocate(&self, widget: &gtk4::Widget, width: i32, height: i32, baseline: i32) {
            let Some((columns, gap)) = self.columns.get() else {
                return;
            };
            let children = super::shown(widget);
            if self.line.get() {
                let Some((parts, title)) = children.split_last() else {
                    return;
                };
                let count = parts_of(parts);
                let room = u32::try_from(width.max(0)).unwrap_or(0);
                let title_width = super::px(columns.title_width(room, count, gap));
                let mut x = 0;
                for (at, child) in title.iter().enumerate() {
                    // The last widget before the parts fills the title column.
                    let own = if at + 1 == title.len() {
                        (title_width - x).max(0)
                    } else {
                        child.measure(gtk4::Orientation::Horizontal, -1).1
                    };
                    place(child, x, own, height, baseline);
                    x += own;
                }
                let start = title_width + super::px(gap);
                place(parts, start, (width - start).max(0), height, baseline);
                return;
            }
            // Each part in an equal share; a part's own start margin is the gap before it.
            let count = i32::try_from(children.len()).unwrap_or(i32::MAX).max(1);
            let gap = super::px(gap);
            let share = ((width - gap * (count - 1)) / count).max(0);
            for (at, child) in children.iter().enumerate() {
                let x = i32::try_from(at).unwrap_or(0) * (share + gap);
                let margin = child.margin_start();
                place(child, x - margin, share + margin, height, baseline);
            }
        }
    }

    /// The parts of a row: the children of the box of its parts that show.
    fn parts_of(parts: &gtk4::Widget) -> u32 {
        u32::try_from(super::shown(parts).len()).unwrap_or(u32::MAX)
    }

    fn place(child: &gtk4::Widget, x: i32, width: i32, height: i32, baseline: i32) {
        let at = gtk4::gsk::Transform::new().translate(&gtk4::graphene::Point::new(x as f32, 0.0));
        child.allocate(width, height, baseline, Some(at));
    }
}

glib::wrapper! {
    pub struct RowColumns(ObjectSubclass<imp::RowColumns>) @extends gtk4::LayoutManager;
}

impl RowColumns {
    /// Lays the row's `line` and its box of `parts` out in `columns` with `gap` between two of
    /// them; with `None`, gives both their own layout back.
    pub fn apply(line: &gtk4::Widget, parts: &gtk4::Widget, columns: Option<(Columns, u32)>) {
        Self::set(line, true, columns);
        Self::set(parts, false, columns);
    }

    fn set(widget: &gtk4::Widget, line: bool, columns: Option<(Columns, u32)>) {
        let current = widget.layout_manager().and_downcast::<Self>();
        match (current, columns) {
            (Some(manager), Some(columns)) => {
                manager.imp().columns.set(Some(columns));
                widget.queue_resize();
            }
            (Some(manager), None) => {
                let before = manager.imp().before.take();
                widget.set_layout_manager(before);
            }
            (None, Some(columns)) => {
                let manager = glib::Object::new::<Self>();
                manager.imp().columns.set(Some(columns));
                manager.imp().line.set(line);
                manager.imp().before.replace(widget.layout_manager());
                widget.set_layout_manager(Some(manager));
            }
            (None, None) => {}
        }
    }
}

/// The children of `widget` that show.
fn shown(widget: &gtk4::Widget) -> Vec<gtk4::Widget> {
    let mut children = Vec::new();
    let mut child = widget.first_child();
    while let Some(widget) = child {
        if widget.should_layout() {
            children.push(widget.clone());
        }
        child = widget.next_sibling();
    }
    children
}

fn px(points: u32) -> i32 {
    i32::try_from(points).unwrap_or(i32::MAX)
}
