// SPDX-License-Identifier: GPL-3.0-or-later
//! The layout of a wrapping group of the core: children keep their own width and run along a
//! line, the next one starts a new line when the width is out (CSS `flex-wrap: wrap`).
//! A child the core declares an inline run ([`INLINE_RUN`]) after a wrapping sentence that fills
//! its line runs on in the last line of the sentence when it has room there, as an inline phrase
//! of the text does.
//!
//! Native-Check: GtkFlowBox - docs.gtk.org/gtk4/class.FlowBox.html - ABSENT: it sizes every
//! child to the widest one of its column, so the tags of the About card stack one per line
//! (libadwaita `AdwWrapBox` is ABSENT too: the XFCE profile has no libadwaita). The box stays
//! the native widget (focus, accessibility); only this layout manager sets it on a line.
//! Repo-Check: rg 'WrapBox|flex-wrap' crates/tessera-ui-gtk-toolkit/src -> no match

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use tessera_ui::toolkit::layout::{GiveWay, flow_break_points, give_way_priority};

/// Set on a row that wraps now (the compact form of a `Compact::Wrap` row).
pub const FLOWING: &str = "tessera-flowing";
/// Set on a child that takes a line of its own while its row wraps (`flex: 1 0 100%`).
pub const FULL: &str = "tessera-flow-full";
/// Set on a child the core declares an inline run of the text before it
/// (`LayoutSpec::inline_run`): only such a child runs on in the last line of that text.
pub const INLINE_RUN: &str = "tessera-inline-run";
pub const KEEP_WITH_PREVIOUS: &str = "tessera-keep-with-previous";
pub const CAN_BREAK_BEFORE: &str = "tessera-can-break-before";
/// Set on a child that yields room before its expanding peers.
pub const GIVE_WAY_EARLY: &str = "tessera-give-way-early";
/// Set on a child that keeps its measured width.
pub const GIVE_WAY_NEVER: &str = "tessera-give-way-never";
pub(super) fn mark_give_way(widget: &gtk4::Widget, give_way: GiveWay) {
    if give_way == GiveWay::Early {
        widget.add_css_class(GIVE_WAY_EARLY);
    } else {
        widget.remove_css_class(GIVE_WAY_EARLY);
    }
    if give_way == GiveWay::Never {
        widget.add_css_class(GIVE_WAY_NEVER);
    } else {
        widget.remove_css_class(GIVE_WAY_NEVER);
    }
}
pub(super) fn mark_can_break_before(widget: &gtk4::Widget, can_break_before: bool) {
    if can_break_before {
        widget.add_css_class(CAN_BREAK_BEFORE);
    } else {
        widget.remove_css_class(CAN_BREAK_BEFORE);
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct InlineFlow {
        /// The layout of a row of the core, not of a wrapping group: one line unless the box
        /// wears [`FLOWING`]; a child that expands takes what its line leaves (`flex: 1`) and
        /// gives way to the others down to its least width.
        pub row: std::cell::Cell<bool>,
        /// A box with this layout has no native spacing between columns or lines.
        pub column_gap: std::cell::Cell<i32>,
        pub line_gap: std::cell::Cell<i32>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for InlineFlow {
        const NAME: &'static str = "TesseraInlineFlow";
        type Type = super::InlineFlow;
        type ParentType = gtk4::LayoutManager;
    }

    impl ObjectImpl for InlineFlow {}

    impl LayoutManagerImpl for InlineFlow {
        fn request_mode(&self, _widget: &gtk4::Widget) -> gtk4::SizeRequestMode {
            gtk4::SizeRequestMode::HeightForWidth
        }

        fn measure(
            &self,
            widget: &gtk4::Widget,
            orientation: gtk4::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            let (children, column, row) = read(widget);
            let column = column + self.column_spacing(widget);
            let row = row + self.line_gap.get();
            if orientation == gtk4::Orientation::Horizontal {
                let gaps = column * i32::try_from(children.len().saturating_sub(1)).unwrap_or(0);
                let natural = children.iter().map(|child| child.natural).sum::<i32>() + gaps;
                // A row that does not wrap keeps every child on one line: its least width is
                // the sum of theirs, else the parent hands it less than the line needs.
                let least = if self.row.get() && !widget.has_css_class(FLOWING) {
                    children.iter().map(|child| child.min).sum::<i32>() + gaps
                } else {
                    children.iter().map(|child| child.min).max().unwrap_or(0)
                };
                return (least, natural.max(least), -1, -1);
            }
            let width = if for_size < 0 { i32::MAX } else { for_size };
            let lines = self.arrange(widget, &children, width, column);
            let height = lines.iter().map(|line| line.height).sum::<i32>()
                + row * i32::try_from(lines.len().saturating_sub(1)).unwrap_or(0);
            (height, height, -1, -1)
        }

        fn allocate(&self, widget: &gtk4::Widget, width: i32, _height: i32, _baseline: i32) {
            let (children, column, row) = read(widget);
            let column = column + self.column_spacing(widget);
            let row = row + self.line_gap.get();
            let mut top = 0;
            for line in self.arrange(widget, &children, width, column) {
                let mut start = 0;
                for (at, (child, wide)) in children[line.from..line.to]
                    .iter()
                    .zip(&line.widths)
                    .enumerate()
                {
                    let place = match line.run_on {
                        Some(run) if line.from + at + 1 == line.to => {
                            gtk4::Allocation::new(run.x, top + run.y, *wide, run.height)
                        }
                        // A label centres its text in its box, so the sentence keeps its own
                        // height: a taller phrase would move the words away from it.
                        Some(_) => {
                            let own = child.widget.measure(gtk4::Orientation::Vertical, *wide).1;
                            gtk4::Allocation::new(start, top, *wide, own)
                        }
                        None => gtk4::Allocation::new(start, top, *wide, line.height),
                    };
                    child.widget.size_allocate(&place, -1);
                    start += wide + column;
                }
                top += line.height + row;
            }
        }
    }

    impl InlineFlow {
        fn column_spacing(&self, widget: &gtk4::Widget) -> i32 {
            if widget.has_css_class(FLOWING) {
                self.column_gap.get()
            } else {
                0
            }
        }

        /// The lines of `children` in `width`, each child with its width and each line with
        /// the height of its tallest child at that width.
        fn arrange(
            &self,
            widget: &gtk4::Widget,
            children: &[Child],
            width: i32,
            column: i32,
        ) -> Vec<Line> {
            let row = self.row.get();
            let wrapping = !row || widget.has_css_class(FLOWING);
            let widths: Vec<u32> = children
                .iter()
                .map(|child| u32::try_from(child.natural).unwrap_or(0))
                .collect();
            let break_points = flow_break_points(
                &widths,
                u32::try_from(width.max(0)).unwrap_or(0),
                |_| u32::try_from(column.max(0)).unwrap_or(0),
                |at| children[at].keep,
                |at| children[at].break_before,
            );
            let mut lines: Vec<Line> = Vec::new();
            let mut used = 0;
            for (at, child) in children.iter().enumerate() {
                let wide = if wrapping
                    && (child.grow && child.give_way != GiveWay::Never
                        || give_way_priority(child.give_way) > give_way_priority(GiveWay::Late))
                {
                    child.min
                } else {
                    child.natural.min(width.max(child.min))
                };
                let apart = row && (child.full || at > 0 && children[at - 1].full);
                let break_before = break_points.binary_search(&at).is_ok();
                let keep_width =
                    keep_group_width(children, at, column, break_before, &break_points);
                let kept_width = keep_width.unwrap_or(wide);
                let run = match lines.last() {
                    Some(line)
                        if !row
                            && child.inline
                            && keep_width.is_none()
                            && line.from + 1 == at
                            && used + column + wide > width =>
                    {
                        run_on(&children[at - 1], width, column, child, wide)
                    }
                    _ => None,
                };
                match lines.last_mut() {
                    Some(line)
                        if !wrapping
                            || !apart
                                && ((!break_before && child.keep)
                                    || used + column + kept_width <= width) =>
                    {
                        line.to = at + 1;
                        used += column + wide;
                    }
                    // A declared inline run after a wrapping sentence that fills its line runs on
                    // in the last line of the sentence when it fits there.
                    Some(line) if run.is_some() => {
                        line.to = at + 1;
                        line.run_on = run;
                        // Whatever comes next starts a line of its own.
                        used = width;
                    }
                    _ => {
                        lines.push(Line {
                            from: at,
                            to: at + 1,
                            height: 0,
                            widths: Vec::new(),
                            run_on: None,
                        });
                        used = wide;
                    }
                }
            }
            for line in &mut lines {
                let part = &children[line.from..line.to];
                let gaps = column * i32::try_from(part.len().saturating_sub(1)).unwrap_or(0);
                let mut widths: Vec<i32> = part
                    .iter()
                    .map(|child| {
                        if row && wrapping && child.full && !child.widget.is::<gtk4::MenuButton>() {
                            width
                        } else if child.grow
                            && (row && !wrapping || wrapping && child.give_way != GiveWay::Never)
                            || wrapping
                                && give_way_priority(child.give_way)
                                    > give_way_priority(GiveWay::Late)
                        {
                            child.min
                        } else {
                            child.natural.min(width.max(child.min))
                        }
                    })
                    .collect();
                let mut left = (width - widths.iter().sum::<i32>() - gaps).max(0);
                let growing: Vec<usize> = (0..part.len())
                    .filter(|at| {
                        part[*at].grow && (!wrapping || part[*at].give_way != GiveWay::Never)
                    })
                    .collect();
                if wrapping {
                    let mut order = [GiveWay::Late, GiveWay::Early];
                    order.sort_by_key(|give_way| give_way_priority(*give_way));
                    for give_way in order {
                        for (at, child) in part
                            .iter()
                            .enumerate()
                            .filter(|(_, child)| child.give_way == give_way)
                        {
                            let give = (child.natural - widths[at]).max(0).min(left);
                            widths[at] += give;
                            left -= give;
                        }
                    }
                }
                if (!wrapping || left > 0)
                    && let Some(count) =
                        i32::try_from(growing.len()).ok().filter(|count| *count > 0)
                {
                    for at in &growing {
                        widths[*at] += (left / count).max(0);
                    }
                }
                if row {
                    // A line over its width gives back what the non-growing children could
                    // not keep, from the children that can wrap.
                    let over = widths.iter().sum::<i32>() + gaps - width;
                    if over > 0 {
                        let mut over = over;
                        for (at, child) in part.iter().enumerate() {
                            let give = (widths[at] - child.min).min(over).max(0);
                            widths[at] -= give;
                            over -= give;
                        }
                    }
                }
                line.height = part
                    .iter()
                    .zip(&widths)
                    .map(|(child, wide)| child.widget.measure(gtk4::Orientation::Vertical, *wide).1)
                    .max()
                    .unwrap_or(0);
                if let Some(run) = line.run_on {
                    let sentence = part[0]
                        .widget
                        .measure(gtk4::Orientation::Vertical, widths[0])
                        .1;
                    line.height = sentence.max(run.y + run.height);
                }
                line.widths = widths;
            }
            lines
        }
    }
}

glib::wrapper! {
    pub struct InlineFlow(ObjectSubclass<imp::InlineFlow>) @extends gtk4::LayoutManager;
}

impl InlineFlow {
    /// Lays the children of `flow` out on lines of their own widths.
    pub fn apply(flow: &gtk4::FlowBox) {
        flow.set_layout_manager(Some(glib::Object::new::<Self>()));
    }

    /// [`Self::apply_row`] unless `line` already has this layout, with `gap` between its lines.
    pub fn ensure_row(line: &gtk4::Box, gap: i32) {
        if !line
            .layout_manager()
            .is_some_and(|manager| manager.is::<Self>())
        {
            Self::apply_row(line);
        }
        if let Some(manager) = line.layout_manager().and_downcast::<Self>() {
            manager.imp().line_gap.set(gap);
        }
    }

    /// Gives `line` its box layout back, running along `orientation`, where this layout has it.
    pub fn release(line: &gtk4::Box, orientation: gtk4::Orientation) {
        if line
            .layout_manager()
            .is_some_and(|manager| manager.is::<Self>())
        {
            line.set_layout_manager(Some(gtk4::BoxLayout::new(orientation)));
        }
    }

    pub fn set_column_gap(line: &gtk4::Box, gap: i32) {
        if let Some(manager) = line.layout_manager().and_downcast::<Self>() {
            manager.imp().column_gap.set(gap);
        }
    }

    /// Lays out the children of a row `line` on one line, or on lines while it wears
    /// [`FLOWING`] (the compact form of a `Compact::Wrap` row).
    pub fn apply_row(line: &gtk4::Box) {
        let manager = glib::Object::new::<Self>();
        manager.imp().row.set(true);
        line.set_layout_manager(Some(manager));
    }
}

struct Child {
    widget: gtk4::Widget,
    min: i32,
    natural: i32,
    grow: bool,
    full: bool,
    /// The priority declared by the core for giving width to siblings.
    give_way: GiveWay,
    /// The core declares the child an inline run of the text before it ([`INLINE_RUN`]).
    inline: bool,
    /// The child may start a line when its kept group is wider than the line.
    break_before: bool,
    keep: bool,
}

struct Line {
    from: usize,
    to: usize,
    height: i32,
    widths: Vec<i32>,
    /// The last child of the line runs on in the last line of the sentence before it.
    run_on: Option<RunOn>,
}

/// Where a child that runs on in the last line of a sentence stands, from the line's start.
#[derive(Clone, Copy)]
struct RunOn {
    x: i32,
    y: i32,
    height: i32,
}

/// Where `child`, `wide` across, stands when it runs on in the last line of `sentence`, a
/// wrapping label alone at the start of its line in `width`: none when it does not fit there.
// shortcut: left-to-right text only; a right-to-left sentence keeps the child on a line of its
// own, upgrade by mirroring `x` when the layout's base direction is right to left.
fn run_on(sentence: &Child, width: i32, column: i32, child: &Child, wide: i32) -> Option<RunOn> {
    let label = sentence
        .widget
        .downcast_ref::<gtk4::FlowBoxChild>()
        .and_then(gtk4::FlowBoxChild::child)
        .unwrap_or_else(|| sentence.widget.clone())
        .downcast::<gtk4::Label>()
        .ok()
        .filter(gtk4::Label::wraps)?;
    let room = sentence.natural.min(width.max(sentence.min));
    if room < width || label.direction() == gtk4::TextDirection::Rtl {
        return None;
    }
    let layout = label.layout().copy();
    layout.set_width(room * gtk4::pango::SCALE);
    let last = layout.line_readonly(layout.line_count() - 1)?;
    let (_, line) = last.pixel_extents();
    let x = line.width() + column;
    if x + wide > room {
        return None;
    }
    let height = child.widget.measure(gtk4::Orientation::Vertical, wide).1;
    // Allow the same wrapper padding around both labels. A taller run must
    // start below the sentence instead of reaching into the preceding line.
    let sentence_height = sentence.widget.measure(gtk4::Orientation::Vertical, room).1;
    let top = layout.pixel_size().1 - line.height();
    if height > sentence_height - top {
        return None;
    }
    Some(RunOn {
        x,
        y: top + (sentence_height - top - height) / 2,
        height,
    })
}

fn keep_group_width(
    children: &[Child],
    at: usize,
    column: i32,
    break_before: bool,
    break_points: &[usize],
) -> Option<i32> {
    let group_end = at
        + 1
        + children[at + 1..]
            .iter()
            .take_while(|child| child.keep)
            .count();
    let end = if break_before {
        break_points
            .iter()
            .copied()
            .find(|point| *point > at && *point < group_end)
            .unwrap_or(group_end)
    } else {
        group_end
    };
    let following = end - at - 1;
    (children[at].keep || following > 0).then(|| {
        children[at..end]
            .iter()
            .map(|child| child.natural)
            .sum::<i32>()
            + column * i32::try_from(following).unwrap_or(0)
    })
}

/// The children that take part in the layout, with the column and row gaps of the box.
fn read(widget: &gtk4::Widget) -> (Vec<Child>, i32, i32) {
    let mut children = Vec::new();
    let mut next = widget.first_child();
    while let Some(widget) = next {
        next = widget.next_sibling();
        if widget.should_layout() {
            let (min, natural, _, _) = widget.measure(gtk4::Orientation::Horizontal, -1);
            // A wrapping group holds each child in a `FlowBoxChild`, which does not take the
            // expand of the child it holds.
            let held = widget
                .downcast_ref::<gtk4::FlowBoxChild>()
                .and_then(gtk4::FlowBoxChild::child);
            let grow = widget.hexpands() || held.as_ref().is_some_and(WidgetExt::hexpands);
            let give_way = if widget.has_css_class(GIVE_WAY_EARLY)
                || held
                    .as_ref()
                    .is_some_and(|child| child.has_css_class(GIVE_WAY_EARLY))
            {
                GiveWay::Early
            } else if widget.has_css_class(GIVE_WAY_NEVER)
                || held
                    .as_ref()
                    .is_some_and(|child| child.has_css_class(GIVE_WAY_NEVER))
            {
                GiveWay::Never
            } else {
                GiveWay::Late
            };
            let inline = widget.has_css_class(INLINE_RUN)
                || held
                    .as_ref()
                    .is_some_and(|child| child.has_css_class(INLINE_RUN));
            let keep = widget.has_css_class(KEEP_WITH_PREVIOUS)
                || held
                    .as_ref()
                    .is_some_and(|child| child.has_css_class(KEEP_WITH_PREVIOUS));
            let break_before = widget.has_css_class(CAN_BREAK_BEFORE)
                || held
                    .as_ref()
                    .is_some_and(|child| child.has_css_class(CAN_BREAK_BEFORE));
            children.push(Child {
                grow,
                give_way,
                full: widget.has_css_class(FULL),
                inline,
                keep,
                break_before,
                widget,
                min,
                natural: natural.max(min),
            });
        }
    }
    let spacing = |column: bool| {
        // A box wearing this layout has no box layout to hold a spacing: its gap is none.
        if widget.is::<gtk4::Box>() {
            return 0;
        }
        widget.downcast_ref::<gtk4::FlowBox>().map_or(0, |flow| {
            i32::try_from(if column {
                flow.column_spacing()
            } else {
                flow.row_spacing()
            })
            .unwrap_or(0)
        })
    };
    (children, spacing(true), spacing(false))
}

#[cfg(test)]
mod tests;
