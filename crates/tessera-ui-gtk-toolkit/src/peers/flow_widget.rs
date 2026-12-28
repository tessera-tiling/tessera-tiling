// SPDX-License-Identifier: GPL-3.0-or-later
//! `FlowWidget`: the GTK container that lays a flow of children out along one axis, giving each
//! the size rule the core declared and sharing the extra room among the expanders.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gtk4::glib;
use gtk4::prelude::*;
use gtk4::subclass::prelude::*;
use tessera_ui::toolkit::layout::{Axis, FlowMeasure, SizeRule, allocate_measured_flow};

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

fn measured_extents(
    children: &[(gtk4::Widget, SizeRule)],
    axis: Axis,
    for_size: i32,
    room: i32,
) -> Vec<i32> {
    let orientation = match axis {
        Axis::Horizontal => gtk4::Orientation::Horizontal,
        Axis::Vertical => gtk4::Orientation::Vertical,
    };
    let measures: Vec<_> = children
        .iter()
        .map(|(child, rule)| {
            let (minimum, natural, _, _) = child.measure(orientation, for_size);
            FlowMeasure {
                minimum,
                natural,
                rule: *rule,
            }
        })
        .collect();
    allocate_measured_flow(
        axis,
        &measures,
        room,
        |at| children[at].0.compute_expand(orientation),
        |at| {
            let child = &children[at].0;
            child.margin_start() + child.margin_end()
        },
    )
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
                let widths = measured_extents(&children, Axis::Horizontal, -1, for_size);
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
            let widths = measured_extents(&children, Axis::Horizontal, -1, width);
            let mut x = 0;
            for ((child, _), child_w) in children.into_iter().zip(widths) {
                child.size_allocate(&gtk4::Allocation::new(x, 0, child_w, height), baseline);
                x += child_w;
            }
        }
        gtk4::Orientation::Vertical => {
            let heights = measured_extents(&children, Axis::Vertical, width, height);
            let mut y = 0;
            for ((child, _), child_h) in children.into_iter().zip(heights) {
                child.size_allocate(&gtk4::Allocation::new(0, y, width, child_h), baseline);
                y += child_h;
            }
        }
        _ => {}
    }
}
