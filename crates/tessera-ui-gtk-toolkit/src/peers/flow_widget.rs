// SPDX-License-Identifier: GPL-3.0-or-later
//! `FlowWidget`: the GTK container that lays a flow of children out along one axis, giving each
//! the size rule the core declared and sharing the extra room among the expanders.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use tessera_ui::toolkit::layout::SizeRule;

struct FlowState {
    orientation: Cell<gtk4::Orientation>,
    rules: RefCell<Vec<(gtk4::Widget, SizeRule)>>,
}

impl Default for FlowState {
    fn default() -> Self {
        Self {
            orientation: Cell::new(gtk4::Orientation::Vertical),
            rules: RefCell::new(Vec::new()),
        }
    }
}

impl FlowState {
    fn rule_for(&self, widget: &gtk4::Widget) -> SizeRule {
        self.rules
            .borrow()
            .iter()
            .find(|(w, _)| w == widget)
            .map_or(SizeRule::Intrinsic, |(_, rule)| *rule)
    }
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct FlowWidget {
        pub(super) state: Rc<FlowState>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for FlowWidget {
        const NAME: &'static str = "TesseraFlowWidget";
        type Type = super::FlowWidget;
        type ParentType = gtk4::Widget;
    }

    impl ObjectImpl for FlowWidget {
        fn dispose(&self) {
            let obj = self.obj();
            while let Some(child) = obj.first_child() {
                child.unparent();
            }
        }
    }

    impl WidgetImpl for FlowWidget {
        fn compute_expand(&self, hexpand: &mut bool, vexpand: &mut bool) {
            let mut child = self.obj().first_child();
            while let Some(c) = child {
                if c.should_layout() {
                    *hexpand |= c.compute_expand(gtk4::Orientation::Horizontal);
                    *vexpand |= c.compute_expand(gtk4::Orientation::Vertical);
                }
                child = c.next_sibling();
            }
        }
    }
}
mod layout_imp {
    use super::*;

    #[derive(Default)]
    pub struct FlowLayout {
        pub(super) state: Rc<FlowState>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for FlowLayout {
        const NAME: &'static str = "TesseraFlowLayout";
        type Type = super::FlowLayout;
        type ParentType = gtk4::LayoutManager;
    }

    impl ObjectImpl for FlowLayout {}

    impl LayoutManagerImpl for FlowLayout {
        fn request_mode(&self, _widget: &gtk4::Widget) -> gtk4::SizeRequestMode {
            match self.state.orientation.get() {
                gtk4::Orientation::Horizontal | gtk4::Orientation::Vertical => {
                    gtk4::SizeRequestMode::HeightForWidth
                }
                _ => gtk4::SizeRequestMode::ConstantSize,
            }
        }

        fn measure(
            &self,
            widget: &gtk4::Widget,
            orientation: gtk4::Orientation,
            for_size: i32,
        ) -> (i32, i32, i32, i32) {
            measure_flow(widget, &self.state, orientation, for_size)
        }

        fn allocate(&self, widget: &gtk4::Widget, width: i32, height: i32, baseline: i32) {
            allocate_flow(widget, &self.state, width, height, baseline);
        }
    }
}

glib::wrapper! {
    pub struct FlowLayout(ObjectSubclass<layout_imp::FlowLayout>)
        @extends gtk4::LayoutManager;
}

glib::wrapper! {
    pub struct FlowWidget(ObjectSubclass<imp::FlowWidget>)
        @extends gtk4::Widget,
        @implements gtk4::Accessible, gtk4::Buildable, gtk4::ConstraintTarget;
}

impl FlowWidget {
    pub(super) fn new(orientation: gtk4::Orientation) -> Self {
        let obj: Self = glib::Object::new();
        obj.imp().state.orientation.set(orientation);
        let layout: FlowLayout = glib::Object::new();
        layout.imp().state.orientation.set(orientation);
        obj.set_layout_manager(Some(layout));
        obj
    }

    fn state(&self) -> Rc<FlowState> {
        self.layout_manager()
            .and_downcast::<FlowLayout>()
            .map_or_else(
                || Rc::clone(&self.imp().state),
                |layout| Rc::clone(&layout.imp().state),
            )
    }

    pub(super) fn set_orientation(&self, orientation: gtk4::Orientation) {
        let state = self.state();
        if state.orientation.get() != orientation {
            state.orientation.set(orientation);
            self.queue_resize();
        }
    }

    pub(super) fn set_rule(&self, child: &gtk4::Widget, rule: SizeRule) {
        let state = self.state();
        let mut rules = state.rules.borrow_mut();
        if let Some((_, existing)) = rules.iter_mut().find(|(w, _)| w == child) {
            if *existing != rule {
                *existing = rule;
                drop(rules);
                self.queue_resize();
            }
        } else {
            rules.push((child.clone(), rule));
            drop(rules);
            self.queue_resize();
        }
    }

    pub(super) fn append(&self, child: &gtk4::Widget) {
        child.set_parent(self);
    }

    pub(super) fn insert_child_after(&self, child: &gtk4::Widget, after: Option<&gtk4::Widget>) {
        child.insert_after(self, after);
    }

    pub(super) fn remove(&self, child: &gtk4::Widget) {
        self.state().rules.borrow_mut().retain(|(w, _)| w != child);
        child.unparent();
    }
}

fn visible_children(widget: &gtk4::Widget, state: &FlowState) -> Vec<(gtk4::Widget, SizeRule)> {
    let mut children = Vec::new();
    let mut next = widget.first_child();
    while let Some(child) = next {
        next = child.next_sibling();
        if child.should_layout() {
            let rule = state.rule_for(&child);
            children.push((child, rule));
        }
    }
    children
}

fn horizontal_widths(children: &[(gtk4::Widget, SizeRule)], available: i32) -> Vec<i32> {
    let mut mins = Vec::with_capacity(children.len());
    let mut nats = Vec::with_capacity(children.len());
    for (child, _) in children {
        let (min_w, nat_w, _, _) = child.measure(gtk4::Orientation::Horizontal, -1);
        mins.push(min_w);
        nats.push(nat_w.max(min_w));
    }
    let total_min: i32 = mins.iter().sum();
    let has_fraction = children
        .iter()
        .any(|(_, rule)| matches!(rule, SizeRule::Fraction(..)));

    if has_fraction {
        let mut widths = mins;
        let mut remaining = (available - total_min).max(0);
        for (i, (_, rule)) in children.iter().enumerate() {
            if let SizeRule::Fraction(num, den) = rule {
                let target = i32::try_from(
                    (i64::from(available.max(0)) * i64::from(*num)) / i64::from(den.get()),
                )
                .unwrap_or(i32::MAX);
                let extra = (target - widths[i]).max(0).min(remaining);
                widths[i] += extra;
                remaining -= extra;
            }
        }
        for (i, (_, rule)) in children.iter().enumerate() {
            if !matches!(rule, SizeRule::Fraction(..) | SizeRule::Fill) {
                let extra = (nats[i] - widths[i]).max(0).min(remaining);
                widths[i] += extra;
                remaining -= extra;
            }
        }
        let mut expanders: Vec<usize> = children
            .iter()
            .enumerate()
            .filter_map(|(i, (_, rule))| matches!(rule, SizeRule::Fill).then_some(i))
            .collect();
        if expanders.is_empty() {
            expanders = children
                .iter()
                .enumerate()
                .filter_map(|(i, (child, _))| {
                    child
                        .compute_expand(gtk4::Orientation::Horizontal)
                        .then_some(i)
                })
                .collect();
        }
        distribute_extra(&mut widths, &expanders, remaining);
        return widths;
    }

    // Two or more `Fill` columns share the width the others leave equally (`1fr 1fr`), not
    // by the natural width of their content.
    let fills: Vec<usize> = children
        .iter()
        .enumerate()
        .filter_map(|(i, (_, rule))| matches!(rule, SizeRule::Fill).then_some(i))
        .collect();
    if fills.len() > 1 && available > total_min {
        let mut widths = nats.clone();
        let mut free = fills.clone();
        let mut room = available
            - (0..children.len())
                .filter(|i| !fills.contains(i))
                .map(|i| nats[i])
                .sum::<i32>();
        // The gap between columns is the margin of a column, which is part of its allocation:
        // the share is of what the column draws, so the columns draw equal widths.
        let margin = |i: usize| {
            let widget = &children[i].0;
            widget.margin_start() + widget.margin_end()
        };
        // A column whose minimum is over its share keeps the minimum; the rest share what is left.
        loop {
            let margins: i32 = free.iter().map(|&i| margin(i)).sum();
            let share = (room - margins) / i32::try_from(free.len()).unwrap_or(1).max(1);
            let Some(pos) = free.iter().position(|&i| mins[i] > share + margin(i)) else {
                free.iter().for_each(|&i| widths[i] = share + margin(i));
                break;
            };
            let i = free.remove(pos);
            widths[i] = mins[i];
            room -= mins[i];
            if free.is_empty() {
                break;
            }
        }
        return widths;
    }

    let total_nat: i32 = nats.iter().sum();
    if available <= total_min {
        return mins;
    }
    if available < total_nat {
        let mut widths = mins.clone();
        let mut remaining = available - total_min;
        let total_flex = total_nat - total_min;
        if total_flex > 0 {
            for (i, (&min_w, &nat_w)) in mins.iter().zip(&nats).enumerate() {
                let flex = nat_w - min_w;
                let share =
                    i32::try_from((i64::from(remaining) * i64::from(flex)) / i64::from(total_flex))
                        .unwrap_or(0);
                widths[i] += share;
            }
            remaining = available - widths.iter().sum::<i32>();
            for (i, (&min_w, &nat_w)) in mins.iter().zip(&nats).enumerate() {
                if remaining <= 0 {
                    break;
                }
                let room = (nat_w - min_w) - (widths[i] - min_w);
                if room > 0 {
                    let add = room.min(remaining);
                    widths[i] += add;
                    remaining -= add;
                }
            }
        }
        return widths;
    }

    let mut widths = nats;
    let remaining = available - total_nat;
    let expanders: Vec<usize> = children
        .iter()
        .enumerate()
        .filter_map(|(i, (child, _))| {
            child
                .compute_expand(gtk4::Orientation::Horizontal)
                .then_some(i)
        })
        .collect();
    distribute_extra(&mut widths, &expanders, remaining);
    widths
}

fn distribute_extra(sizes: &mut [i32], expanders: &[usize], extra: i32) {
    if extra <= 0 || expanders.is_empty() {
        return;
    }
    let count = i32::try_from(expanders.len()).unwrap_or(i32::MAX);
    let each = extra / count;
    let rem = usize::try_from(extra % count).unwrap_or(0);
    for (idx, &child_i) in expanders.iter().enumerate() {
        sizes[child_i] += each + i32::from(idx < rem);
    }
}

fn measure_flow(
    widget: &gtk4::Widget,
    state: &FlowState,
    orientation: gtk4::Orientation,
    for_size: i32,
) -> (i32, i32, i32, i32) {
    let children = visible_children(widget, state);
    if children.is_empty() {
        return (0, 0, -1, -1);
    }
    let mut min_total = 0;
    let mut nat_total = 0;
    match (state.orientation.get(), orientation) {
        (gtk4::Orientation::Horizontal, gtk4::Orientation::Horizontal) => {
            for (child, _) in &children {
                let (c_min, c_nat, _, _) = child.measure(gtk4::Orientation::Horizontal, -1);
                min_total += c_min;
                nat_total += c_nat.max(c_min);
            }
        }
        (gtk4::Orientation::Horizontal, gtk4::Orientation::Vertical) => {
            if for_size >= 0 {
                let widths = horizontal_widths(&children, for_size);
                for ((child, _), width) in children.iter().zip(widths) {
                    let (c_min, c_nat, _, _) = child.measure(gtk4::Orientation::Vertical, width);
                    min_total = min_total.max(c_min);
                    nat_total = nat_total.max(c_nat.max(c_min));
                }
            } else {
                for (child, _) in &children {
                    let (c_min, c_nat, _, _) = child.measure(gtk4::Orientation::Vertical, -1);
                    min_total = min_total.max(c_min);
                    nat_total = nat_total.max(c_nat.max(c_min));
                }
            }
        }
        (gtk4::Orientation::Vertical, gtk4::Orientation::Horizontal) => {
            for (child, _) in &children {
                let (c_min, c_nat, _, _) = child.measure(gtk4::Orientation::Horizontal, -1);
                min_total = min_total.max(c_min);
                nat_total = nat_total.max(c_nat.max(c_min));
            }
        }
        (gtk4::Orientation::Vertical, gtk4::Orientation::Vertical) => {
            for (child, _) in &children {
                let (c_min, c_nat, _, _) = child.measure(gtk4::Orientation::Vertical, for_size);
                min_total += c_min;
                nat_total += c_nat.max(c_min);
            }
        }
        _ => {}
    }
    (min_total, nat_total.max(min_total), -1, -1)
}

fn allocate_flow(widget: &gtk4::Widget, state: &FlowState, width: i32, height: i32, baseline: i32) {
    let children = visible_children(widget, state);
    if children.is_empty() {
        return;
    }
    match state.orientation.get() {
        gtk4::Orientation::Horizontal => {
            let widths = horizontal_widths(&children, width);
            let mut x = 0;
            for ((child, _), child_w) in children.into_iter().zip(widths) {
                child.size_allocate(&gtk4::Allocation::new(x, 0, child_w, height), baseline);
                x += child_w;
            }
        }
        gtk4::Orientation::Vertical => {
            let mut mins = Vec::with_capacity(children.len());
            let mut nats = Vec::with_capacity(children.len());
            for (child, _) in &children {
                let (min_h, nat_h, _, _) = child.measure(gtk4::Orientation::Vertical, width);
                mins.push(min_h);
                nats.push(nat_h.max(min_h));
            }
            let total_min: i32 = mins.iter().sum();
            let mut heights = mins;
            let mut remaining = (height - total_min).max(0);
            for (i, &nat_h) in nats.iter().enumerate() {
                let extra = (nat_h - heights[i]).max(0).min(remaining);
                heights[i] += extra;
                remaining -= extra;
            }
            let expanders: Vec<usize> = children
                .iter()
                .enumerate()
                .filter_map(|(i, (child, _))| {
                    child
                        .compute_expand(gtk4::Orientation::Vertical)
                        .then_some(i)
                })
                .collect();
            distribute_extra(&mut heights, &expanders, remaining);
            let mut y = 0;
            for ((child, _), child_h) in children.into_iter().zip(heights) {
                child.size_allocate(&gtk4::Allocation::new(0, y, width, child_h), baseline);
                y += child_h;
            }
        }
        _ => {}
    }
}
