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
use tessera_ui::toolkit::layout::{GiveWay, give_way_priority};

/// Set on a row that wraps now (the compact form of a `Compact::Wrap` row).
pub const FLOWING: &str = "tessera-flowing";
/// Set on a child that takes a line of its own while its row wraps (`flex: 1 0 100%`).
pub const FULL: &str = "tessera-flow-full";
/// Set on a child the core declares an inline run of the text before it
/// (`LayoutSpec::inline_run`): only such a child runs on in the last line of that text.
pub const INLINE_RUN: &str = "tessera-inline-run";
pub const KEEP_WITH_PREVIOUS: &str = "tessera-keep-with-previous";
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
                // An oversized chord starts on its own line; each join stays with its preceding key.
                let chord = chord_width(&children[at..], column);
                let run = match lines.last() {
                    Some(line)
                        if !row
                            && child.inline
                            && chord.is_none()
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
                                && (child.keep
                                    || used + column + chord.unwrap_or(wide) <= width) =>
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

fn chord_width(children: &[Child], column: i32) -> Option<i32> {
    let first = children.first()?;
    let mut width = first.natural;
    let mut count = 0;
    for child in children.iter().skip(1).take_while(|child| child.keep) {
        width += column + child.natural;
        count += 1;
    }
    (count > 0).then_some(width)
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
            children.push(Child {
                grow,
                give_way,
                full: widget.has_css_class(FULL),
                inline,
                keep,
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
mod tests {
    use tessera_ui_test_support::assert_eq;

    use super::*;
    use crate::preferences::display_available;

    const FIRST_LINE: &str = "Reorder the layouts with";

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn non_expanding_early_child_yields_before_wrapping() {
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let early = gtk4::Label::new(Some("a long early child with several words"));
            early.set_wrap(true);
            early.set_size_request(20, -1);
            mark_give_way(early.upcast_ref(), GiveWay::Early);
            let late = gtk4::Label::new(Some("a late child with several words"));
            late.set_wrap(true);
            late.set_size_request(20, -1);
            let width = early.measure(gtk4::Orientation::Horizontal, -1).0
                + late.measure(gtk4::Orientation::Horizontal, -1).1
                + 12;
            flow.append(&early);
            flow.append(&late);
            let height = flow.measure(gtk4::Orientation::Vertical, width).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
            let early = early.compute_bounds(&flow).expect("early bounds");
            let late = late.compute_bounds(&flow).expect("late bounds");
            assert!(
                (early.y() - late.y()).abs() <= 1.0,
                "early {early:?}, late {late:?}"
            );
        });
    }

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn non_expanding_early_child_keeps_its_natural_width_with_spare_room() {
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let child = gtk4::Label::new(Some("a child with natural width"));
            child.set_wrap(true);
            child.set_size_request(20, -1);
            mark_give_way(child.upcast_ref(), GiveWay::Early);
            let natural = child.measure(gtk4::Orientation::Horizontal, -1).1;
            flow.append(&child);
            let height = flow.measure(gtk4::Orientation::Vertical, 300).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, 300, height), -1);
            let bounds = child.compute_bounds(&flow).expect("child bounds");
            assert!(
                (bounds.width() - natural as f32).abs() <= 1.0,
                "early child width {} differs from natural width {natural}",
                bounds.width()
            );
        });
    }

    /// The frames of a wrapping sentence and the short phrase after it in a wrapping group as
    /// wide as the first line of the sentence, with the phrase declared an inline run or not and
    /// at least `tall` high.
    fn frames(inline: bool, tall: i32) -> (gtk4::graphene::Rect, gtk4::graphene::Rect) {
        gtk4::init().expect("GTK display required");
        let width = gtk4::Label::new(Some(FIRST_LINE))
            .measure(gtk4::Orientation::Horizontal, -1)
            .1
            + 4;
        let flow = gtk4::FlowBox::new();
        InlineFlow::apply(&flow);
        let sentence = gtk4::Label::new(Some(&format!("{FIRST_LINE} the keys")));
        sentence.set_wrap(true);
        let phrase = gtk4::Label::new(Some("Alt"));
        phrase.set_size_request(-1, tall);
        if inline {
            phrase.add_css_class(INLINE_RUN);
        }
        flow.append(&sentence);
        flow.append(&phrase);
        let height = flow.measure(gtk4::Orientation::Vertical, width).1;
        flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
        let bounds = |widget: &gtk4::Label| widget.compute_bounds(&flow).expect("allocated");
        (bounds(&sentence), bounds(&phrase))
    }

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn early_give_way_keeps_width_for_a_late_expanding_peer() {
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let early = gtk4::Label::new(Some("early child has several words"));
            early.set_wrap(true);
            early.set_size_request(20, -1);
            early.set_hexpand(true);
            mark_give_way(early.upcast_ref(), GiveWay::Early);
            flow.append(&early);
            let late = gtk4::Label::new(Some("late child has several words"));
            late.set_wrap(true);
            late.set_size_request(20, -1);
            late.set_hexpand(true);
            flow.append(&late);
            let height = flow.measure(gtk4::Orientation::Vertical, 120).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, 120, height), -1);
            let early = early.compute_bounds(&flow).expect("early child bounds");
            let late = late.compute_bounds(&flow).expect("late child bounds");
            assert!(
                late.width() > early.width(),
                "early {early:?}, late {late:?}"
            );
        });
    }
    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn early_give_way_keeps_natural_width_before_the_copy_button() {
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let command = gtk4::Label::new(Some(
                "tessera layout reorder --target custom-layout --window 1 --monitor 2 --workspace 3",
            ));
            command.set_size_request(160, -1);
            command.set_wrap(true);
            command.set_hexpand(true);
            mark_give_way(command.upcast_ref(), GiveWay::Early);
            flow.append(&command);
            let button = gtk4::Button::with_label("Copy command");
            flow.append(&button);
            let height = flow.measure(gtk4::Orientation::Vertical, 398).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, 398, height), -1);
            let command = command.compute_bounds(&flow).expect("command bounds");
            let button = button.compute_bounds(&flow).expect("copy bounds");
            assert!(
                (button.y() - command.y()).abs() <= 1.0 && button.x() > command.x(),
                "command and copy must share a line: command {command:?}, copy {button:?}"
            );
        });
    }
    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn a_non_wrapping_row_keeps_the_label_before_its_expanding_peer() {
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            InlineFlow::apply_row(&row);
            let label = gtk4::Label::new(Some("first label with several words"));
            label.set_wrap(true);
            label.set_size_request(20, -1);
            let expanding = gtk4::Label::new(Some("second label with several words"));
            expanding.set_wrap(true);
            expanding.set_size_request(20, -1);
            expanding.set_hexpand(true);
            let width = label.measure(gtk4::Orientation::Horizontal, -1).1
                + expanding.measure(gtk4::Orientation::Horizontal, -1).0;
            row.append(&label);
            row.append(&expanding);
            let height = row.measure(gtk4::Orientation::Vertical, width).1;
            row.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
            let label = label.compute_bounds(&row).expect("label bounds");
            let expanding = expanding.compute_bounds(&row).expect("peer bounds");
            assert!(
                label.width() > expanding.width(),
                "label {label:?}, peer {expanding:?}"
            );
        });
    }

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn never_yielding_child_expands_in_a_non_wrapping_row() {
        gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            InlineFlow::apply_row(&row);
            let child = gtk4::Label::new(Some("expanding"));
            child.set_hexpand(true);
            mark_give_way(child.upcast_ref(), GiveWay::Never);
            row.append(&child);
            let height = row.measure(gtk4::Orientation::Vertical, 300).1;
            row.size_allocate(&gtk4::Allocation::new(0, 0, 300, height), -1);
            let bounds = child.compute_bounds(&row).expect("child bounds");
            assert_eq!(bounds.width(), 300.0);
        });
    }
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_declared_inline_run_stands_in_the_last_line_of_the_sentence() {
        if !display_available("a_declared_inline_run_stands_in_the_last_line_of_the_sentence") {
            return;
        }
        let (sentence, phrase) = gtk4::test_synced(|| frames(true, -1));
        assert_eq!(
            (
                phrase.y() < sentence.y() + sentence.height(),
                phrase.y() + phrase.height() <= sentence.y() + sentence.height(),
            ),
            (true, true),
            "the phrase {phrase:?} is not in the last line of {sentence:?}"
        );
    }

    /// GTK centres the text of a label in its box: a box as tall as the key cap would move the
    /// words away from the cap that stands in them.
    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn a_tall_inline_run_leaves_the_sentence_its_own_height() {
        if !display_available("a_tall_inline_run_leaves_the_sentence_its_own_height") {
            return;
        }
        let (plain, tall) = gtk4::test_synced(|| (frames(true, -1).0, frames(true, 40).0));
        assert_eq!(tall.height(), plain.height());
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn the_lines_of_a_wrapped_row_stand_the_declared_gap_apart() {
        if !display_available("the_lines_of_a_wrapped_row_stand_the_declared_gap_apart") {
            return;
        }
        let (one, two) = gtk4::test_synced(|| {
            gtk4::init().expect("GTK display required");
            let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
            InlineFlow::ensure_row(&row, 10);
            row.add_css_class(FLOWING);
            for _ in 0..2 {
                let part = gtk4::Box::new(gtk4::Orientation::Horizontal, 0);
                part.set_size_request(40, 20);
                row.append(&part);
            }
            let height = |width| row.measure(gtk4::Orientation::Vertical, width).1;
            (height(80), height(60))
        });
        assert_eq!((one, two), (20, 50));
    }

    #[test]
    #[ignore = "live session: run with --ignored under the live-session harness"]
    fn an_undeclared_phrase_takes_a_line_below_the_sentence() {
        if !display_available("an_undeclared_phrase_takes_a_line_below_the_sentence") {
            return;
        }
        let (sentence, phrase) = gtk4::test_synced(|| frames(false, -1));
        assert!(
            phrase.y() >= sentence.y() + sentence.height(),
            "the phrase {phrase:?} overlaps {sentence:?}"
        );
    }
}

#[cfg(test)]
mod compact_keys {
    use super::*;

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn a_long_declared_chord_stays_together_when_it_fits() {
        gtk4::test_synced(|| {
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let prefix = gtk4::Label::new(Some("prefix"));
            prefix.set_size_request(80, 20);
            flow.append(&prefix);
            let parts = ["Ctrl", "+", "Alt", "+", "Shift"].map(|text| gtk4::Label::new(Some(text)));
            for (index, part) in parts.iter().enumerate() {
                part.set_size_request(40, 20);
                if index > 0 {
                    part.add_css_class("tessera-keep-with-previous");
                }
                flow.append(part);
            }
            let width = parts
                .iter()
                .map(|part| {
                    part.parent()
                        .expect("slot")
                        .measure(gtk4::Orientation::Horizontal, -1)
                        .1
                })
                .sum::<i32>()
                + i32::try_from(flow.column_spacing()).unwrap() * 4;
            let height = flow.measure(gtk4::Orientation::Vertical, width).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
            let y = |part: &gtk4::Label| {
                part.parent()
                    .expect("slot")
                    .compute_bounds(&flow)
                    .expect("bounds")
                    .y()
            };
            assert!(parts.iter().all(|part| y(part) == y(&parts[0])));
            assert!(y(&parts[0]) > y(&prefix));
        });
    }

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn compact_chord_moves_as_one_after_wrapped_text() {
        gtk4::test_synced(|| {
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let text =
                gtk4::Label::new(Some("A long instruction about moving a row with the keys"));
            text.set_wrap(true);
            flow.append(&text);
            let keys = ["Alt", " + ", "↑"].map(|s| gtk4::Label::new(Some(s)));
            keys[0].add_css_class(INLINE_RUN);
            keys[0].add_css_class("keycap");
            keys[2].add_css_class("keycap");
            keys[1].add_css_class(KEEP_WITH_PREVIOUS);
            keys[2].add_css_class(KEEP_WITH_PREVIOUS);
            for key in &keys {
                key.set_size_request(-1, 40);
                flow.append(key);
            }
            for width in [150, 180, 210, 240, 270] {
                let height = flow.measure(gtk4::Orientation::Vertical, width).1;
                flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
                // The layout places the slot around a label; the theme may give the label itself
                // a margin inside its slot.
                let slot = |label: &gtk4::Label| {
                    let slot = label.parent().expect("a slot");
                    slot.compute_bounds(&flow).expect("allocated")
                };
                let first = slot(&keys[0]);
                assert!(first.y() >= slot(&text).y() + slot(&text).height());
                assert!(keys.iter().all(|key| slot(key).y() == first.y()));
            }
        });
    }

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn an_oversized_chord_starts_on_its_own_line_without_a_leading_sign() {
        gtk4::test_synced(|| {
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let prefix = gtk4::Label::new(Some("prefix"));
            prefix.set_size_request(20, 20);
            flow.append(&prefix);
            let parts = ["Alt", "+", "Shift"].map(|text| gtk4::Label::new(Some(text)));
            for (index, part) in parts.iter().enumerate() {
                part.set_size_request(32, 20);
                if index % 2 == 1 {
                    part.add_css_class(KEEP_WITH_PREVIOUS);
                }
                flow.append(part);
            }

            let width = 55;
            let height = flow.measure(gtk4::Orientation::Vertical, width).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
            let y = |part: &gtk4::Label| part.compute_bounds(&flow).expect("allocated").y();
            assert!(
                y(&parts[0]) > y(&prefix),
                "the chord did not start on its own line"
            );
            assert_eq!(
                y(&parts[1]),
                y(&parts[0]),
                "the join starts a line by itself"
            );
            assert!(
                y(&parts[2]) > y(&parts[1]),
                "the next key did not start a new line"
            );
        });
    }

    #[test]
    #[ignore = "live session: requires a GTK display"]
    fn four_key_chord_breaks_only_between_keys() {
        gtk4::test_synced(|| {
            let flow = gtk4::FlowBox::new();
            InlineFlow::apply(&flow);
            let parts = ["Ctrl", "+", "Alt", "+", "Shift", "+", "Super"]
                .map(|text| gtk4::Label::new(Some(text)));
            for (index, part) in parts.iter().enumerate() {
                part.set_size_request(30, 20);
                if index % 2 == 1 {
                    part.add_css_class(KEEP_WITH_PREVIOUS);
                }
                flow.append(part);
            }

            let width = 65;
            let height = flow.measure(gtk4::Orientation::Vertical, width).1;
            flow.size_allocate(&gtk4::Allocation::new(0, 0, width, height), -1);
            let y = |part: &gtk4::Label| part.compute_bounds(&flow).expect("allocated").y();
            for key in [0, 2, 4, 6] {
                if key > 0 {
                    assert!(
                        y(&parts[key]) > y(&parts[key - 1]),
                        "key {key} did not wrap"
                    );
                }
                if key < 6 {
                    assert_eq!(
                        y(&parts[key]),
                        y(&parts[key + 1]),
                        "join after key {key} wrapped alone"
                    );
                }
            }
        });
    }
}
