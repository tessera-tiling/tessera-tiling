// SPDX-License-Identifier: GPL-3.0-or-later
use super::{ResolvedNode, Semantics};

fn with_help(node: &ResolvedNode, keys: &str, line: &str) -> String {
    match node.description.as_deref() {
        Some(help) if help != keys => {
            let notes = help
                .strip_prefix(keys)
                .and_then(|rest| rest.strip_prefix(' '))
                .unwrap_or(help);
            format!("{notes} {line}")
        }
        _ => line.to_owned(),
    }
}

impl Semantics {
    /// The semantics the core resolved for `node`.
    pub(crate) fn of(node: &ResolvedNode) -> Self {
        use tessera_ui::toolkit::component::{NodeKind, NodeState};
        let checked = match &node.state {
            NodeState::Checked(value) => Some(*value),
            _ => None,
        };
        let name = node.accessible_name.as_ref().or(node.text.as_ref());
        let mut semantics = Self {
            order: None,
            expanded: checked.filter(|_| node.kind == NodeKind::Fold),
            selected: checked.filter(|_| node.kind == NodeKind::Chip),
            // A separator is decorative: no assistive technology lists it.
            role: (node.kind != NodeKind::Separator).then_some(node.role),
            name: name.cloned().unwrap_or_default(),
            value: (!node.recording && !node.keycaps.is_empty()).then(|| node.keycaps.join("+")),
            description: node.description.clone(),
            live: node.live,
        };
        if let Some(keys) = semantics.value.as_deref() {
            // The session action has a short caption. Ordinary recorders use their
            // text for the recording prompt, so keep their accessible name.
            let action = node.shortcut_action || node.text == node.accessible_name;
            if action && let Some(spoken) = &node.spoken_label {
                if let Some(caption) = &node.text {
                    semantics.name.clone_from(caption);
                }
                let compact = node.keycaps.concat();
                let line = spoken
                    .strip_suffix(compact.as_str())
                    .map_or_else(|| spoken.clone(), |prefix| format!("{prefix}{keys}"));
                semantics.description = Some(with_help(node, keys, &line));
                semantics.value = None;
            } else if cfg!(target_os = "linux") {
                // AT-SPI only forwards numeric values, never a button's text value.
                semantics.description = Some(with_help(node, keys, keys));
                semantics.value = None;
            }
        }
        semantics
    }
}
