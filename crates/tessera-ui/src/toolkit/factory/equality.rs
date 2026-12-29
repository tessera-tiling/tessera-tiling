// SPDX-License-Identifier: GPL-3.0-or-later
//! When two resolved nodes are the same for a peer.

use super::*;

/// Equality is "the peer has nothing to update". The index is left out: it shifts when a
/// sibling is added or removed, and a change of order is a move.
impl PartialEq for ResolvedNode {
    fn eq(&self, other: &Self) -> bool {
        let Self {
            id,
            parent,
            index: _,
            kind,
            text,
            accessible_name,
            role,
            accelerator,
            level,
            live,
            layout,
            position,
            options,
            selected,
            enabled,
            disabled_reason,
            state,
            attention,
            opens,
            preview,
            monitor_topology,
            diagram,
            miniature,
            symbol,
            symbol_ink,
            heading,
            summary,
            selectable,
            action,
            choices,
            described_by,
            description,
            own_description,
            drawn_text,
            control_size,
            decorative,
            look,
            frame,
            dialog,
            default_button,
            destructive_button,
            prominent,
            dimmed,
            margin,
            drawn,
            compact,
            automation_id,
            value_automation_id,
            section,
            shown_text,
            radio_group,
            page_title,
            recording,
            shortcut_action,
            box_only,
            code,
            stepper,
            unit,
            value_text,
            keycaps,
            off_text,
            shortcut_prompt,
            spoken_label,
            spoken_combination,
            row_captions,
            ground,
            surface_color,
            surface_tints,
        } = self;
        *id == other.id
            && *parent == other.parent
            && *kind == other.kind
            && *text == other.text
            && *accessible_name == other.accessible_name
            && *role == other.role
            && *accelerator == other.accelerator
            && *level == other.level
            && *live == other.live
            && *layout == other.layout
            && *position == other.position
            && *options == other.options
            && *selected == other.selected
            && *enabled == other.enabled
            && *disabled_reason == other.disabled_reason
            && *state == other.state
            && *attention == other.attention
            && *opens == other.opens
            && *preview == other.preview
            && *monitor_topology == other.monitor_topology
            && *diagram == other.diagram
            && *miniature == other.miniature
            && *symbol == other.symbol
            && *symbol_ink == other.symbol_ink
            && *heading == other.heading
            && *summary == other.summary
            && *selectable == other.selectable
            && *action == other.action
            && *choices == other.choices
            && *described_by == other.described_by
            && *description == other.description
            && *own_description == other.own_description
            && *drawn_text == other.drawn_text
            && *control_size == other.control_size
            && *decorative == other.decorative
            && *look == other.look
            && *frame == other.frame
            && *dialog == other.dialog
            && *default_button == other.default_button
            && *destructive_button == other.destructive_button
            && *prominent == other.prominent
            && *dimmed == other.dimmed
            && *margin == other.margin
            && *drawn == other.drawn
            && *compact == other.compact
            && *automation_id == other.automation_id
            && *value_automation_id == other.value_automation_id
            && *section == other.section
            && *shown_text == other.shown_text
            && *radio_group == other.radio_group
            && *page_title == other.page_title
            && *recording == other.recording
            && *shortcut_action == other.shortcut_action
            && *box_only == other.box_only
            && *code == other.code
            && *stepper == other.stepper
            && *unit == other.unit
            && *value_text == other.value_text
            && *keycaps == other.keycaps
            && *off_text == other.off_text
            && *shortcut_prompt == other.shortcut_prompt
            && *spoken_label == other.spoken_label
            && *spoken_combination == other.spoken_combination
            && *row_captions == other.row_captions
            && *ground == other.ground
            && *surface_color == other.surface_color
            && *surface_tints == other.surface_tints
    }
}
