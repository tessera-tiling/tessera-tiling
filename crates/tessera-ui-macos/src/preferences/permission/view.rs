// SPDX-License-Identifier: GPL-3.0-or-later
#![cfg(target_os = "macos")]
//! The Accessibility permissions page, realized from the tree
//! [`PermissionPageState::tree`] declares: what the permission is for, what it never does, where the
//! grant stands and the two buttons that ask for it.
//!
//! The state logic stays in [`crate::preferences::permission`]; the tree decides what the page says for a
//! state and this module only brings the native controls to it and wires the closures it is
//! given to the two buttons. A control sends a neutral event, never a value.

use objc2::Message;
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSBitmapImageFileType, NSView, NSVisualEffectBlendingMode,
    NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView,
};
use objc2_foundation::NSDictionary;
use tessera_i18n::Localizer;
use tessera_ui::preferences::edit::Edit;
use tessera_ui::preferences::pages::permission::{
    PermissionPageState, page_id as permission_page_id, request_id, settings_id,
};
use tessera_ui::toolkit::component::{NodeKind, Tree, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::event::UiEvent;
use tessera_ui::toolkit::id::NodeId;
use tessera_ui::toolkit::layout::WindowSpec;
use tessera_ui::toolkit::realize::{Placement, Realizer};

use crate::error::NativeError;
use crate::peers::AppKitFactory;
use crate::preferences::permission::{content_id, window_id};
use crate::preferences::widgets::scroll::page_view;
use crate::preferences::widgets::{Window, activate, close_column, place_inset};

/// The tree of the page the core declares, under the window and its content.
fn tree_of(page: &PermissionPageState) -> Tree {
    let mut node = TreeNode::new(content_id(), NodeKind::Group);
    node.children.push(page.tree());
    let mut root = TreeNode::new(window_id(), NodeKind::Group);
    root.children.push(node);
    Tree::new(root).expect("the nodes of the page are unique and nested under it")
}

/// The permissions page and the peers [`PermissionPanel::render`] brings to a state.
pub struct PermissionPanel {
    body: RefCell<Realizer<AppKitFactory>>,
    localizer: RefCell<Localizer>,
    /// The drawn values the page is realized with.
    drawn: DrawnValues,
}

impl PermissionPanel {
    /// Shows `page`: the status line, the hint that access was withdrawn and the request
    /// button, which a granted permission has no use for. The realizer tells VoiceOver once
    /// about a changed status, because the core declares the status live.
    pub fn render(&self, page: &PermissionPageState) {
        self.body
            .borrow_mut()
            .realize(
                &tree_of(page),
                &self.drawn,
                &self.localizer.borrow(),
                Placement::Containers,
            )
            .expect("the containers of AppKit need no frame");
    }

    /// The window speaks the language of `localizer` from now on; the next [`render`] words
    /// the page in it.
    ///
    /// [`render`]: PermissionPanel::render
    pub fn speak(&self, localizer: &Localizer) {
        *self.localizer.borrow_mut() = Localizer::with_locale(localizer.locale());
    }

    /// The native view of the node `id`, once it has a peer.
    fn view(&self, id: &NodeId) -> Option<Retained<NSView>> {
        self.body
            .borrow()
            .factory()
            .peers()
            .iter()
            .rev()
            .find(|record| record.id == *id)
            .and_then(|record| record.object.as_ref())
            .and_then(|object| object.downcast_ref::<NSView>())
            .map(|view| view.retain())
    }
}

/// The page body, which sizes itself to its content, and the panel that updates it.
pub fn permission_page(
    mtm: MainThreadMarker,
    localizer: &Localizer,
    drawn: DrawnValues,
    request: impl Fn() + 'static,
    open_settings: impl Fn() + 'static,
) -> (Retained<NSView>, PermissionPanel) {
    let id = permission_page_id(&content_id());
    let (request_id, settings_id) = (request_id(&content_id()), settings_id(&content_id()));
    let events = Rc::new(move |event: UiEvent| {
        if let UiEvent::Control {
            node,
            input: Edit::Press,
        } = event
        {
            if node == permission_page_id(&content_id()).child("arrange") {
                crate::preferences::window::arrange_first();
            } else if node == request_id {
                request();
            } else if node == settings_id {
                open_settings();
            }
        }
    });
    let panel = PermissionPanel {
        body: RefCell::new(Realizer::new(AppKitFactory::new(
            mtm,
            Arc::new(tessera_ui::UnsupportedOpener),
            events,
        ))),
        localizer: RefCell::new(Localizer::with_locale(localizer.locale())),
        drawn,
    };
    // The first draw is the state the page starts in.
    panel.render(&PermissionPageState::new(&content_id()));
    let page = page_view(mtm);
    let group = panel.view(&id).expect("the page node has its peer");
    let mut below = page.topAnchor();
    let margin = tessera_ui_tables::macos::AppKitTable.page_margin();
    place_inset(&page, &group, &mut below, margin, (margin, margin));
    close_column(&page, &below, margin);
    (page, panel)
}

/// What [`render_preview`] draws: the page as the core's state shows it.
pub enum Preview {
    Page(PermissionPageState),
}

/// Draws `kind` in `locale` and the light or dark appearance into a PNG at `path`,
/// without showing a window or asking the system for anything. Main thread only.
pub fn render_preview(
    kind: Preview,
    locale: &str,
    dark: bool,
    path: &Path,
) -> Result<(), crate::PrefsError> {
    let localizer = Localizer::with_locale(locale);
    let mtm = MainThreadMarker::new().ok_or(NativeError::PreviewMainThread)?;
    let _app = NSApplication::sharedApplication(mtm);
    let (root, size, _keep): (Retained<NSView>, (f64, f64), Box<dyn std::any::Any>) = match kind {
        Preview::Page(state) => {
            let (page, panel) =
                permission_page(mtm, &localizer, DrawnValues::DEFAULT, || {}, || {});
            panel.render(&state);
            let backdrop = NSVisualEffectView::new(mtm);
            backdrop.setMaterial(NSVisualEffectMaterial::WindowBackground);
            backdrop.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
            backdrop.setState(NSVisualEffectState::Active);
            backdrop.addSubview(&page);
            page.setTranslatesAutoresizingMaskIntoConstraints(false);
            activate(&[
                page.topAnchor()
                    .constraintEqualToAnchor(&backdrop.topAnchor()),
                page.leadingAnchor()
                    .constraintEqualToAnchor(&backdrop.leadingAnchor()),
                page.trailingAnchor()
                    .constraintEqualToAnchor(&backdrop.trailingAnchor()),
            ]);
            (
                Retained::into_super(backdrop),
                (
                    f64::from(WindowSpec::PREFERENCES.width()),
                    f64::from(WindowSpec::PREFERENCES.height()),
                ),
                Box::new((page, panel)),
            )
        }
    };
    // SAFETY: reading AppKit constants.
    let name = unsafe {
        if dark {
            NSAppearanceNameDarkAqua
        } else {
            NSAppearanceNameAqua
        }
    };
    root.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
    let _window = Window::new(mtm, "Tessera", size, None, &root, || {});
    root.layoutSubtreeIfNeeded();
    let bounds = root.bounds();
    let bitmap = root
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .ok_or(NativeError::PreviewBitmap)?;
    root.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    // SAFETY: an empty properties dictionary contains no incorrectly typed values.
    let png = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    }
    .ok_or(NativeError::PreviewPng)?;
    std::fs::write(path, png.to_vec()).map_err(|error| crate::PrefsError::PreviewWrite {
        reason: error.to_string(),
    })
}
