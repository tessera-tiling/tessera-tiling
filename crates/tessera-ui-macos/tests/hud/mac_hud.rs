// SPDX-License-Identifier: GPL-3.0-or-later
//! The live HUD of this library as the conformance suite reads it.

use std::sync::Arc;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAccessibility, NSApplication, NSButton, NSImageView, NSTextField,
    NSUserInterfaceItemIdentification, NSView, NSWindow,
};
use objc2_foundation::NSRect;
use tessera_core::geometry::Rect;
use tessera_i18n::Localizer;
use tessera_ui::toolkit::component::{Level, Symbol};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui_test_support::assert_eq;
use tessera_ui_test_support::conformance::hud::DrawnBadge;
use tessera_ui_test_support::conformance::{RealizedHud, RealizedOffer};

use crate::common;

/// The work area of the main screen, in the core's screen-root space.
pub fn main_area(mtm: MainThreadMarker) -> tessera_core::geometry::Rect {
    let primary = objc2_app_kit::NSScreen::screens(mtm)
        .iter()
        .next()
        .expect("a screen");
    let view = objc2_app_kit::NSScreen::mainScreen(mtm)
        .expect("a main screen")
        .visibleFrame();
    tessera_core::geometry::Rect::new(
        view.origin.x.round() as i32,
        (primary.frame().size.height - view.origin.y - view.size.height).round() as i32,
        view.size.width.round() as u32,
        view.size.height.round() as u32,
    )
    .expect("a screen has an area")
}

/// The live HUD panel: its texts read from its labels, its accessible text from what it
/// announced to VoiceOver.
pub struct MacHud {
    pub surface: tessera_ui_macos::AppKitHudSurface,
    mtm: MainThreadMarker,
    announced: String,
}

impl RealizedHud for MacHud {
    fn show(&mut self, tree: &tessera_ui::toolkit::component::Tree) {
        use tessera_ui::HudSurface;
        let _ = common::take_posted();
        self.surface.place_within(main_area(self.mtm));
        self.surface.show(tree);
        common::spin_for(0.05);
        self.announced = common::take_posted().pop().unwrap_or_default();
    }
    fn drawn_texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        self.walk(&mut |view| {
            if let Some(field) = view.downcast_ref::<NSTextField>()
                && !field.isHidden()
            {
                let text = field.stringValue().to_string();
                if !text.is_empty() {
                    texts.push(text);
                }
            }
        });
        texts
    }
    fn accessible_text(&self) -> String {
        self.announced.clone()
    }
    /// The picture of a layout is the one image of the card that is not square.
    fn drawn_symbols(&self) -> Vec<(Symbol, u32)> {
        let mut symbols = Vec::new();
        self.walk(&mut |view| {
            let size = view.frame().size;
            if view.downcast_ref::<NSImageView>().is_some() && size.width == size.height {
                let name = view.identifier().map(|name| name.to_string());
                let symbol = match name.as_deref() {
                    Some("Warning") => Symbol::Level(Level::Warning),
                    Some("Failure") => Symbol::Level(Level::Failure),
                    _ => Symbol::BrandMark,
                };
                symbols.push((symbol, size.width as u32));
            }
        });
        symbols
    }
    fn drawn_badge(&self) -> DrawnBadge {
        let card = self.card();
        let badge = badge_of(&card);
        let mut tops = Vec::new();
        common::walk(&card.contentView().expect("the card"), &mut |view| {
            let own = view.alignmentRectForFrame(view.bounds());
            if !view.isHidden()
                && (view.downcast_ref::<NSTextField>().is_some()
                    || view.downcast_ref::<NSImageView>().is_some()
                    || view.downcast_ref::<NSButton>().is_some())
            {
                tops.push(on_screen(view, own).y());
            }
        });
        let image = badge
            .contentView()
            .and_then(|view| view.subviews().firstObject())
            .expect("the image of the badge");
        DrawnBadge {
            window: downwards(badge.frame()),
            card: downwards(card.frame()),
            badge: on_screen(&image, image.bounds()),
            content_top: tops.into_iter().min().expect("the card draws something"),
        }
    }
}

impl RealizedOffer for MacHud {
    fn show_in(&mut self, area: Rect, tree: &tessera_ui::toolkit::component::Tree) {
        use tessera_ui::HudSurface;
        let input = self.surface.input().expect("a card input");
        input.bind(Arc::new(|_| {}));
        let screen = main_area(self.mtm);
        let area = Rect::new(screen.x(), screen.y(), area.width(), area.height());
        let _ = common::take_posted();
        self.surface.place_within(area.expect("a work area"));
        self.surface.show(tree);
        common::spin_for(0.05);
        self.announced = common::take_posted().pop().unwrap_or_default();
    }
    fn whole_texts(&self) -> Vec<String> {
        let mut texts = Vec::new();
        self.walk(&mut |view| {
            if view.isHiddenOrHasHiddenAncestor() {
                return;
            }
            if let Some(field) = view.downcast_ref::<NSTextField>()
                && !crate::new_pages::text_is_cut(field)
            {
                texts.push(field.stringValue().to_string());
            } else if let Some(button) = view.downcast_ref::<NSButton>()
                && !crate::new_pages::text_is_cut(button)
            {
                texts.push(button.title().to_string());
            }
        });
        texts
    }
    fn spoken(&self) -> String {
        self.announced.clone()
    }
    fn picture_names(&self) -> Vec<String> {
        let mut names = Vec::new();
        self.walk(&mut |view| {
            if let Some(picture) = view.downcast_ref::<NSImageView>()
                && !picture.isHiddenOrHasHiddenAncestor()
                && let Some(name) = picture.accessibilityLabel()
            {
                names.push(name.to_string());
            }
        });
        names
    }
    fn card_and_button(&self, label: &str) -> (Rect, Rect) {
        let card = self.card();
        let content = card.contentView().expect("the card");
        let button = common::titled(&content, label).expect("the button with the label");
        (
            downwards(card.frame()),
            on_screen(&button, button.alignmentRectForFrame(button.bounds())),
        )
    }
    fn close(&mut self) {
        tessera_ui::HudSurface::destroy(&self.surface);
    }
}

/// `frame`, whose y grows upwards, in a space whose y grows downwards.
pub fn downwards(frame: NSRect) -> Rect {
    Rect::new(
        frame.origin.x.round() as i32,
        -(frame.origin.y + frame.size.height).round() as i32,
        frame.size.width.round() as u32,
        frame.size.height.round() as u32,
    )
    .expect("a window has a size")
}

fn on_screen(view: &NSView, part: NSRect) -> Rect {
    let window = view.window().expect("the view is in a window");
    downwards(window.convertRectToScreen(view.convertRect_toView(part, None)))
}

/// The panel that holds the badge of `card`.
pub fn badge_of(card: &NSWindow) -> Retained<NSWindow> {
    let children = card.childWindows().expect("the card has its badge");
    assert_eq!(children.len(), 1, "one badge");
    children.firstObject().expect("the badge")
}

impl MacHud {
    pub fn new(mtm: MainThreadMarker, locale: &str) -> Self {
        Self {
            surface: tessera_ui_macos::AppKitHudSurface::new(
                std::time::Duration::from_secs(5),
                Arc::new(Localizer::with_locale(locale)),
                DrawnValues::DEFAULT,
            ),
            mtm,
            announced: String::new(),
        }
    }

    pub fn card(&self) -> Retained<NSWindow> {
        common::shown_cards(self.mtm)
            .into_iter()
            .next()
            .expect("the card is on screen")
    }

    fn walk(&self, visit: &mut impl FnMut(&NSView)) {
        for window in NSApplication::sharedApplication(self.mtm).windows() {
            if window.isVisible()
                && window.downcast_ref::<objc2_app_kit::NSPanel>().is_some()
                && let Some(content) = window.contentView()
            {
                common::walk(&content, visit);
            }
        }
    }
}
