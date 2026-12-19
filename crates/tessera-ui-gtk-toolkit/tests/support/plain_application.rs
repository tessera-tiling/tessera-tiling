// SPDX-License-Identifier: GPL-3.0-or-later
//! The application handle the plain GTK provider (`tessera-ui-gtk`) opens, built from the
//! toolkit directly: these binaries exercise the toolkit's runtime, not the provider.

use std::rc::Rc;

use tessera_ui::ApplicationHandle;
use tessera_ui_gtk_toolkit::GtkRuntimeAdapter;
use tessera_ui_gtk_toolkit::preferences::PlainLook;

/// A GTK application over the plain look; no display is needed to build it.
pub fn plain_application() -> ApplicationHandle {
    ApplicationHandle::from_runtime_with_clipboard(GtkRuntimeAdapter::new(Rc::new(
        PlainLook::xfce(),
    )))
}
