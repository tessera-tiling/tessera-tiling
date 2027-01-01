// SPDX-License-Identifier: GPL-3.0-or-later
//! Allocate measured native children without a toolkit choosing their shares.

use super::*;

#[derive(Clone, Copy)]
pub struct FlowMeasure {
    pub minimum: i32,
    pub natural: i32,
    pub rule: SizeRule,
}

/// Allocate an axis from native minima and natural sizes. Native expansion is read only when
/// the declared widths leave room for it.
pub fn allocate_measured_flow(
    axis: Axis,
    children: &[FlowMeasure],
    available: i32,
    expands: impl Fn(usize) -> bool,
    margin: impl Fn(usize) -> i32,
) -> Vec<i32> {
    let minima = || {
        children
            .iter()
            .map(|child| child.minimum)
            .collect::<Vec<_>>()
    };
    let total_min = children.iter().map(|child| child.minimum).sum::<i32>();
    if available <= total_min {
        return minima();
    }
    let mut remaining = available - total_min;
    if axis == Axis::Vertical {
        let mut heights = minima();
        grow_in_order(children, &mut heights, &mut remaining, |_| true);
        divide_extra(&mut heights, remaining, expands);
        return heights;
    }
    let is_fill = |at: usize| matches!(children[at].rule, SizeRule::Fill);
    if children
        .iter()
        .any(|child| matches!(child.rule, SizeRule::Fraction(..)))
    {
        let mut widths = minima();
        for (i, child) in children.iter().enumerate() {
            if let SizeRule::Fraction(num, den) = child.rule {
                let target =
                    i32::try_from((i64::from(available) * i64::from(num)) / i64::from(den.get()))
                        .unwrap_or(i32::MAX);
                give(&mut widths[i], target, &mut remaining);
            }
        }
        grow_in_order(children, &mut widths, &mut remaining, |rule| {
            !matches!(rule, SizeRule::Fraction(..) | SizeRule::Fill)
        });
        if (0..children.len()).any(is_fill) {
            divide_extra(&mut widths, remaining, is_fill);
        } else {
            divide_extra(&mut widths, remaining, expands);
        }
        return widths;
    }
    let natural = |child: &FlowMeasure| child.natural.max(child.minimum);
    if (0..children.len())
        .filter(|&at| is_fill(at))
        .take(2)
        .count()
        == 2
    {
        let mut widths: Vec<i32> = children.iter().map(natural).collect();
        let mut free: Vec<usize> = (0..children.len()).filter(|&at| is_fill(at)).collect();
        let mut room = available
            - (0..children.len())
                .filter(|&at| !is_fill(at))
                .map(|at| widths[at])
                .sum::<i32>();
        while !free.is_empty() {
            let margins: i32 = free.iter().map(|&at| margin(at)).sum();
            let share = (room - margins) / i32::try_from(free.len()).unwrap_or(1).max(1);
            let Some(pos) = free
                .iter()
                .position(|&at| children[at].minimum > share + margin(at))
            else {
                for at in free {
                    widths[at] = share + margin(at);
                }
                break;
            };
            let at = free.remove(pos);
            widths[at] = children[at].minimum;
            room -= widths[at];
        }
        return widths;
    }
    let total_nat = children.iter().map(natural).sum::<i32>();
    if available < total_nat {
        let mut widths = minima();
        let total_flex = total_nat - total_min;
        for (width, child) in widths.iter_mut().zip(children) {
            let flex = natural(child) - child.minimum;
            *width += i32::try_from(i64::from(remaining) * i64::from(flex) / i64::from(total_flex))
                .unwrap_or(0);
        }
        remaining = available - widths.iter().sum::<i32>();
        grow_in_order(children, &mut widths, &mut remaining, |_| true);
        return widths;
    }
    let mut widths: Vec<i32> = children.iter().map(natural).collect();
    divide_extra(&mut widths, available - total_nat, expands);
    widths
}

/// The widths of the segments that share a line of `room`, `gap` apart, from the width each needs
/// by itself: equal parts, except that a segment never gets less than it needs. The last one takes
/// the spare pixels, so the line is full.
pub fn segment_widths(own: &[i32], room: i32, gap: i32) -> Vec<i32> {
    let room = room - gap * i32::try_from(own.len().saturating_sub(1)).unwrap_or(0);
    let parts: Vec<FlowMeasure> = own
        .iter()
        .map(|&width| FlowMeasure {
            minimum: width,
            natural: width,
            rule: SizeRule::Fill,
        })
        .collect();
    let mut widths = allocate_measured_flow(Axis::Horizontal, &parts, room, |_| true, |_| 0);
    let spare = room - widths.iter().sum::<i32>();
    if let Some(last) = widths.last_mut() {
        *last += spare.max(0);
    }
    widths
}

fn give(size: &mut i32, target: i32, remaining: &mut i32) {
    let share = (target - *size).max(0).min(*remaining);
    *size += share;
    *remaining -= share;
}

fn grow_in_order(
    children: &[FlowMeasure],
    widths: &mut [i32],
    remaining: &mut i32,
    accepts: impl Fn(SizeRule) -> bool,
) {
    for (child, width) in children.iter().zip(widths) {
        if *remaining == 0 {
            break;
        }
        if accepts(child.rule) {
            give(width, child.natural, remaining);
        }
    }
}

fn divide_extra(sizes: &mut [i32], extra: i32, expands: impl Fn(usize) -> bool) {
    if extra <= 0 {
        return;
    }
    let mut expanded = (0..sizes.len()).filter(|&at| expands(at)).peekable();
    let Some(first) = expanded.next() else {
        return;
    };
    if expanded.peek().is_none() {
        sizes[first] += extra;
        return;
    }
    let rest: Vec<_> = expanded.collect();
    let count = i32::try_from(rest.len() + 1).unwrap_or(i32::MAX);
    let each = extra / count;
    let mut remainder = extra % count;
    for at in std::iter::once(first).chain(rest) {
        sizes[at] += each + i32::from(remainder > 0);
        remainder = (remainder - 1).max(0);
    }
}

#[derive(Clone, Copy)]
pub struct InlineMeasure {
    pub minimum: i32,
    pub natural: i32,
    pub grows: bool,
    pub full_line: bool,
    pub accepts_full_line: bool,
    pub give_way: GiveWay,
}

pub fn allocate_inline_line(
    parts: impl ExactSizeIterator<Item = InlineMeasure> + Clone,
    width: i32,
    gap: i32,
    row: bool,
    wrapping: bool,
) -> Vec<i32> {
    let gaps = gap * i32::try_from(parts.len().saturating_sub(1)).unwrap_or(0);
    let mut widths: Vec<i32> = parts
        .clone()
        .map(|part| {
            if row && wrapping && part.full_line && part.accepts_full_line {
                width
            } else if part.grows
                && (row && !wrapping || wrapping && part.give_way != GiveWay::Never)
                || wrapping && give_way_priority(part.give_way) > give_way_priority(GiveWay::Late)
            {
                part.minimum
            } else {
                part.natural.min(width.max(part.minimum))
            }
        })
        .collect();
    let mut left = (width - widths.iter().sum::<i32>() - gaps).max(0);
    if wrapping {
        let mut order = [GiveWay::Late, GiveWay::Early];
        order.sort_by_key(|give_way| give_way_priority(*give_way));
        for give_way in order {
            for (part, wide) in parts.clone().zip(&mut widths) {
                if part.give_way == give_way {
                    give(wide, part.natural, &mut left);
                }
            }
        }
    }
    if left > 0 {
        let grows =
            |part: &InlineMeasure| part.grows && (!wrapping || part.give_way != GiveWay::Never);
        if let Ok(count) = i32::try_from(parts.clone().filter(grows).count())
            && count > 0
        {
            for (part, wide) in parts.clone().zip(&mut widths) {
                if grows(&part) {
                    *wide += left / count;
                }
            }
        }
    }
    if row {
        let mut over = widths.iter().sum::<i32>() + gaps - width;
        for (part, wide) in parts.zip(&mut widths) {
            if over <= 0 {
                break;
            }
            let give = (*wide - part.minimum).min(over).max(0);
            *wide -= give;
            over -= give;
        }
    }
    widths
}
