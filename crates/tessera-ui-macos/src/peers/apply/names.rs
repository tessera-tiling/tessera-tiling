// SPDX-License-Identifier: GPL-3.0-or-later
//! Applying what a screen reader is told of a node: its name, selection and help.

use super::*;

impl AppKitPeer {
    /// What a screen reader is told of the node: its name, its selection and its help.
    pub(in crate::peers) fn apply_names(&self, node: &ResolvedNode) {
        // The name a screen reader gives the node: the one it declares, else what it says
        // (the core's rule, `names_itself`). The text stays what shows.
        if let Some(name) = node
            .accessible_name
            .as_ref()
            .or(node.text.as_ref().filter(|_| names_itself(node.kind)))
        {
            if let Native::Titled {
                outer,
                label,
                text: false,
                ..
            } = &self.native
                && node.kind == NodeKind::Group
                && node.text.as_ref() == Some(name)
            {
                // A titled group shows that name in its heading, the element the system reads:
                // the stack is labelled by the heading. It also carries the name as its label,
                // which only a stack the system reads (a radio group) gives.
                // SAFETY: the heading is a view of the stack, set on the main thread.
                unsafe { outer.setAccessibilityTitleUIElement(Some(label.as_ref())) };
                outer.setAccessibilityLabel(Some(&NSString::from_str(name)));
            } else if let Native::Number { .. } = &self.native {
                let name = NSString::from_str(name);
                for control in self.native.number_controls() {
                    control.setAccessibilityLabel(Some(&name));
                }
                // A button of a stepper is named by its sign; its help says which number.
                if let Native::Number {
                    stepper: Some(stepper),
                    ..
                } = &self.native
                {
                    for button in [&stepper.less, &stepper.more] {
                        button.setAccessibilityHelp(Some(&name));
                    }
                }
            } else {
                self.native.name(name);
            }
        }
        // A view that the core marks as chosen says so to the system.
        if node.kind != NodeKind::Fold
            && let Some(view) = self.native.outer()
            && let NodeState::Checked(on) = node.state
        {
            view.setAccessibilitySelected(on);
        }
        // The row of the page the core shows is the selected one of the sidebar.
        if let Native::Row {
            cell,
            source,
            table,
        } = &self.native
        {
            // SAFETY: the cell is alive on the main thread and answers an optional image view.
            if let Some(icon) = unsafe { cell.imageView() }
                && let Some(image) = super::super::symbol::image(node, &icon)
            {
                icon.setImage(Some(&image));
            }
            if let NodeState::Checked(on) = node.state {
                source.show(cell, on, table);
            }
        }
        // NSAccessibility has no description relation: the description the core resolved (a
        // box's unit, then the text of the notes that explain the control) is its accessibility
        // help, which a screen reader reads after the name. Nothing is read back from the notes'
        // views. Once the node has none, the help this peer gave goes.
        let described = self.described.replace(node.description.is_some());
        if described || node.description.is_some() {
            let help = node.description.as_deref().map(NSString::from_str);
            let help = help.as_deref();
            match &self.native {
                Native::View(view) => view.setAccessibilityHelp(help),
                Native::Captioned { switch, .. } => switch.setAccessibilityHelp(help),
                Native::Number { .. } => {
                    for control in self.native.number_controls() {
                        control.setAccessibilityHelp(help);
                    }
                }
                _ => {}
            }
        }
    }
}
