// SPDX-License-Identifier: GPL-3.0-or-later
//! The header of the window: the title of the page on screen. The page heads itself with its
//! supporting phrase, as the core declares it.

use std::rc::Rc;

use gtk4::prelude::*;
use tessera_ui::preferences::navigation::SectionId;
use tessera_ui::preferences::sections;
use tessera_ui::toolkit::layout::{TranslationTable, WindowSpec};
use tessera_ui::toolkit::names::Spacing;
use tessera_ui_tables::gtk::GnomeHig;

use super::super::widgets::common::repaint_whole_line;
use crate::peers::px;

/// The content header per section: the big title.
pub(super) struct PageHeader {
    /// The box the chrome puts above the sections.
    pub(super) container: gtk4::Box,
    /// The title of the section on screen; a look whose header names the section hides it.
    pub(super) title: gtk4::Label,
    localizer: Rc<tessera_i18n::Localizer>,
}

impl PageHeader {
    /// Builds the header for the section the window opens on.
    pub(super) fn build(initial: SectionId, localizer: &Rc<tessera_i18n::Localizer>) -> Self {
        let container = gtk4::Box::new(
            gtk4::Orientation::Horizontal,
            px(GnomeHig.spacing(Spacing::Related)),
        );
        let text = gtk4::Box::new(
            gtk4::Orientation::Vertical,
            px(GnomeHig.spacing(Spacing::Tight)),
        );
        text.set_hexpand(true);
        container.append(&text);
        let title = title_label(initial, localizer);
        text.append(&title);
        Self {
            container,
            title,
            localizer: Rc::clone(localizer),
        }
    }

    /// Shows `section` in the header.
    pub(super) fn show(&self, section: SectionId) {
        self.title
            .set_text(&sections::section_header_title(section, &self.localizer));
    }

    /// What the window reports its width to: `report` hears it (the controller derives the form
    /// from it), and the form comes back as whether the window is narrow. The sections that hold
    /// two columns stack in that form, so no control is ever cut off. The padding around the
    /// header is the content band's, from the shell tree.
    pub(super) fn report_width(&self, report: Rc<dyn Fn(u32)>) -> Rc<dyn Fn(u32) -> bool> {
        let container = self.container.clone();
        Rc::new(move |width| {
            report(width);
            let narrow = WindowSpec::PREFERENCES.is_compact(width);
            container.set_orientation(if narrow {
                gtk4::Orientation::Vertical
            } else {
                gtk4::Orientation::Horizontal
            });
            narrow
        })
    }
}

/// big title page `initial`.
fn title_label(initial: SectionId, localizer: &tessera_i18n::Localizer) -> gtk4::Label {
    let title = gtk4::Label::builder()
        .label(sections::section_header_title(initial, localizer).as_str())
        .xalign(0.0)
        .wrap(true)
        .wrap_mode(gtk4::pango::WrapMode::WordChar)
        .accessible_role(gtk4::AccessibleRole::Heading)
        .build();
    title.add_css_class("title-1");
    repaint_whole_line(&title);
    title.update_property(&[gtk4::accessible::Property::Level(1)]);
    // The window titlebar already displays the active section; keep the heading for
    // assistive tech and titlebar sync without drawing a duplicate visible h1.
    title.set_visible(false);
    title
}
