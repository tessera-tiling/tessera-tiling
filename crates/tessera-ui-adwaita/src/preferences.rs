// SPDX-License-Identifier: GPL-3.0-or-later
//! The libadwaita preferences window: its frame and its rows.
//!
//! This module gives the GTK window what it asks of its look: the frame of a page, the frame of a
//! titled group of rows and the modal dialogs. The rows themselves are the peers of
//! [`AdwFactory`](crate::peers::AdwFactory); the node tree names them.

pub mod chrome;
pub mod style;
pub mod widgets;

use std::rc::Rc;

use tessera_ui::toolkit::component::{HeadingLevel, TreeNode};
use tessera_ui_gtk_toolkit::peers::GroupFrame;
use tessera_ui_gtk_toolkit::preferences::{DialogHost, NativeDialog, PageFrame, UnsupportedDialog};

use crate::platform::loader::{AddFunction, Adw};
use widgets::dialogs::AdwDialogHandle;
use widgets::{is_adw, new_widget, preferences_group, preferences_page};

/// The libadwaita page frame: the scrolling column of groups libadwaita draws.
pub(crate) fn page(adw: &Adw) -> Box<dyn PageFrame> {
    Box::new(AdwPage {
        page: preferences_page(),
        adw: adw.clone(),
    })
}

/// A titled group of rows: the libadwaita preferences group with its core-declared
/// heading of its title and whose list holds the rows.
pub(crate) fn group_frame(heading_level: Option<HeadingLevel>) -> GroupFrame {
    let (root, heading, rows) = preferences_group(heading_level);
    GroupFrame {
        root,
        heading,
        rows,
    }
}

/// The modal dialogs of the libadwaita look: an `AdwDialog` for a sheet and an
/// `AdwAlertDialog` for a question, shown over the Preferences window. A declaration an
/// `AdwDialog` cannot honour is answered, not realized another way.
pub(crate) struct AdwDialogs {
    pub(crate) adw: Adw,
}

impl DialogHost for AdwDialogs {
    fn dialog(
        &self,
        node: &TreeNode,
        title: &str,
        name: &str,
        body: &gtk4::Widget,
    ) -> Rc<dyn NativeDialog<gtk4::Widget>> {
        match AdwDialogHandle::new(&self.adw, node, title, name, body) {
            Ok(dialog) => dialog,
            Err(_) => Rc::new(UnsupportedDialog),
        }
    }
}

/// A preferences page: the scrolling column of groups libadwaita draws.
struct AdwPage {
    page: gtk4::Widget,
    adw: Adw,
}

impl PageFrame for AdwPage {
    /// A page holds only groups, so other content goes into a group of its
    /// own, below the groups already there.
    fn append(&self, child: &gtk4::Widget) {
        if is_adw(child, "AdwPreferencesGroup") {
            self.adw
                .add(AddFunction::PreferencesPageAdd, &self.page, child);
        } else {
            let group = new_widget("AdwPreferencesGroup");
            self.adw
                .add(AddFunction::PreferencesGroupAdd, &group, child);
            self.adw
                .add(AddFunction::PreferencesPageAdd, &self.page, &group);
        }
    }

    fn widget(&self) -> gtk4::Widget {
        self.page.clone()
    }
}
