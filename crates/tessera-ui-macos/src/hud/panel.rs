// SPDX-License-Identifier: GPL-3.0-or-later
//! A nonactivating key panel. Ordering it out returns AppKit's key window.
use super::badge::{BadgeWindow, take_away};
use crate::peers::tessera_icon;
use crate::platform::AppKitEnvironmentAppearance;
use crate::preferences::widgets::decorative;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::AnyObject,
};
use objc2_app_kit::NSAccessibility;
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSFont, NSImageScaling, NSImageView, NSLineBreakMode,
    NSPanel, NSScreen, NSScrollView, NSTextAlignment, NSTextField, NSView, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use std::cell::Cell;
use tessera_core::geometry::Rect;
use tessera_i18n::TextDirection;
use tessera_ui::hud::HUD_CARD;
use tessera_ui::panel::{
    Contrast, GUIDE_ABOVE_WINDOWS, GuideViewport, Panel, PanelEvent, PanelSurface, Scene,
};

struct Input(Cell<Option<PanelEvent>>);
define_class!(
 // SAFETY: NSPanel permits subclassing, actions execute only on the main thread.
 #[unsafe(super(NSPanel))]
 #[thread_kind=MainThreadOnly]
 #[name="TesseraShortcutGuide"]
 #[ivars=Input]
 struct Window;
 impl Window {
 #[unsafe(method(flagsChanged:))]
 fn modifiers(&self,event:&objc2_app_kit::NSEvent){
 use objc2_app_kit::NSEventModifierFlags as M;
 let flags=event.modifierFlags();
 self.put(PanelEvent::Held(tessera_ui::panel::Held{ctrl:flags.contains(M::Control),alt:flags.contains(M::Option),shift:flags.contains(M::Shift),meta:flags.contains(M::Command)}));
 }
 #[unsafe(method(canBecomeKeyWindow))]
 fn can_key(&self)->bool{true}
 #[unsafe(method(cancelOperation:))]
 fn cancel(&self,_sender:Option<&AnyObject>){self.dismiss(PanelEvent::Closed)}
 #[unsafe(method(changeKeys:))]
 fn change(&self,_sender:Option<&AnyObject>){self.dismiss(PanelEvent::Change)}
 }
);
impl Window {
    fn put(&self, event: PanelEvent) {
        let cell = &self.ivars().0;
        cell.set(Some(event.after(cell.take())));
    }
    fn dismiss(&self, event: PanelEvent) {
        self.put(event);
        take_away(self);
    }
}
fn color([r, g, b]: [u8; 3]) -> Retained<NSColor> {
    NSColor::colorWithSRGBRed_green_blue_alpha(
        f64::from(r) / 255.,
        f64::from(g) / 255.,
        f64::from(b) / 255.,
        1.,
    )
}
fn rect(x: i32, y: i32, w: i32, h: i32) -> CGRect {
    CGRect::new(
        CGPoint::new(x.into(), y.into()),
        CGSize::new(w.into(), h.into()),
    )
}
enum Presentation {
    Desktop,
    Offscreen(Option<Contrast>),
}

/// Build the real panel and the one of its badge without ordering them onto the desktop or taking
/// the keyboard.
#[doc(hidden)]
pub fn panel_for_test(
    contrast: Option<Contrast>,
) -> (impl PanelSurface, Retained<NSPanel>, Retained<NSPanel>) {
    let mut guide = Guide::new();
    guide.presentation = Presentation::Offscreen(contrast);
    let window = Retained::into_super(guide.window.clone());
    let badge = guide.badge.panel.clone();
    (guide, window, badge)
}

pub struct Guide {
    presentation: Presentation,
    window: Retained<Window>,
    badge: BadgeWindow,
    area: Option<Rect>,
    /// The scene on the panel and the views of each cell.
    shown: Option<(Scene, Vec<Drawn>)>,
}

/// The views of one cell: a tile with its text, the picture of a layout, or the link.
enum Drawn {
    Tile(Retained<NSView>, Retained<NSTextField>),
    Picture(Retained<NSImageView>),
    Link(Retained<NSButton>),
}
impl Drawn {
    fn paint(&self, c: &tessera_ui::panel::Cell) {
        match self {
            Self::Tile(tile, text) => {
                text.setTextColor(Some(&color(c.ink)));
                if let (Some(fill), Some(layer)) = (c.fill, tile.layer()) {
                    paint_layer(&layer, c, fill);
                }
            }
            Self::Picture(view) => {
                let picture = c.picture.clone();
                let size = (f64::from(c.width), f64::from(c.height));
                let image = crate::thumbnail::drawn(size, false, move |_| {
                    if let Some(picture) = &picture {
                        picture.paint(&mut crate::hud::AppKitVectorPainter::new());
                    }
                });
                view.setImage(Some(&image));
            }
            Self::Link(link) => link.setContentTintColor(Some(&color(c.ink))),
        }
    }
}

/// A tile of the size of the cell. A label draws from its top, so it gets the height of its text
/// and stands on the middle line of the tile.
fn tile(c: &tessera_ui::panel::Cell, frame: CGRect, mtm: MainThreadMarker) -> Drawn {
    let tile = NSView::initWithFrame(NSView::alloc(mtm), frame);
    tile.setWantsLayer(c.fill.is_some());
    let text = NSTextField::labelWithString(&NSString::from_str(&c.text), mtm);
    text.setFont(Some(&NSFont::systemFontOfSize(c.size.into())));
    text.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
    text.setMaximumNumberOfLines(c.lines() as isize);
    if c.centers() {
        text.setAlignment(NSTextAlignment::Center);
    }
    text.setAccessibilityLabel(Some(&NSString::from_str(&c.name)));
    let CGSize { width, height } = frame.size;
    let needs = text.sizeThatFits(CGSize::new(width, f64::MAX)).height;
    let needs = needs.min(height);
    text.setFrame(CGRect::new(
        CGPoint::new(0., ((height - needs) / 2.).round()),
        CGSize::new(width, needs),
    ));
    tile.addSubview(&text);
    Drawn::Tile(tile, text)
}

fn paint_layer(layer: &objc2_quartz_core::CALayer, c: &tessera_ui::panel::Cell, fill: [u8; 3]) {
    layer.setCornerRadius(c.radius.into());
    layer.setBackgroundColor(Some(&color(fill).CGColor()));
    if let Some((width, line)) = c.line {
        layer.setBorderWidth(width.into());
        layer.setBorderColor(Some(&color(line).CGColor()));
    } else {
        layer.setBorderWidth(0.0);
    }
}

fn panel_scene(panel: &Panel, appearance: &dyn tessera_ui::EnvironmentAppearance) -> Scene {
    panel.scene_in(&[], Contrast::asked_by(appearance))
}

impl Guide {
    pub fn new() -> Self {
        let mtm = MainThreadMarker::new().expect("UI thread");
        let this = Window::alloc(mtm).set_ivars(Input(Cell::new(None)));
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: initialize the newly allocated subclass and retain ownership on close.
        let window: Retained<Window> = unsafe {
            msg_send![super(this),initWithContentRect:rect(0,0,1,1),styleMask:style,backing:NSBackingStoreType::Buffered,defer:false]
        };
        // SAFETY: Guide retains the panel until the poll loop releases its surface.
        unsafe { window.setReleasedWhenClosed(false) };
        window.setLevel(if GUIDE_ABOVE_WINDOWS { 3 } else { 0 });
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        window.setHidesOnDeactivate(false);
        let badge = BadgeWindow::new(mtm);
        let icon = NSImageView::new(mtm);
        icon.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        icon.setImage(tessera_icon(mtm).as_deref());
        decorative(&icon);
        badge.hold(&icon);
        Self {
            presentation: Presentation::Desktop,
            window,
            badge,
            area: None,
            shown: None,
        }
    }
}

impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.area = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        let mtm = self.window.mtm();
        let scene = match self.presentation {
            Presentation::Desktop => panel_scene(panel, &AppKitEnvironmentAppearance),
            Presentation::Offscreen(contrast) => panel.scene_in(&[], contrast),
        };
        if let Some((earlier, fields)) = &mut self.shown
            && scene.recolors(earlier)
        {
            for ((cell, old), drawn) in scene.cells.iter().zip(&earlier.cells).zip(fields) {
                if cell != old {
                    drawn.paint(cell);
                }
            }
            *earlier = scene;
            return;
        }
        let mut fields = Vec::new();
        let mut size = rect(0, 0, scene.width, scene.height).size;
        // The core counts from the top of the primary screen, AppKit from its foot.
        let frame = self
            .area
            .and_then(|area| scene.within(area))
            .zip(NSScreen::screens(mtm).firstObject());
        if let Some((frame, _)) = &frame {
            size = CGSize::new(frame.width().into(), frame.height().into());
        } else if let Some(screen) = NSScreen::mainScreen(mtm) {
            let area = screen.visibleFrame().size;
            (size.width, size.height) = GuideViewport::AppKit
                .fallback_size((size.width, size.height), (area.width, area.height));
        }
        self.window.setContentSize(size);
        self.window.setTitle(&NSString::from_str(&panel.title));
        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(mtm),
            CGRect::new(CGPoint::new(0., 0.), size),
        );
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setHasHorizontalScroller(true);
        scroll.setAutohidesScrollers(true);
        let doc = NSView::initWithFrame(NSView::alloc(mtm), rect(0, 0, scene.width, scene.height));
        for c in &scene.cells {
            let frame = rect(c.x, scene.height - c.y - c.height, c.width, c.height);
            let drawn = if c.edit {
                let b = NSButton::initWithFrame(NSButton::alloc(mtm), frame);
                b.setBordered(false);
                b.setTitle(&NSString::from_str(&c.text));
                b.setFont(Some(&NSFont::systemFontOfSize(c.size.into())));
                b.setAccessibilityLabel(Some(&NSString::from_str(&c.name)));
                // SAFETY: the target owns the button and implements this action.
                unsafe {
                    b.setTarget(Some(&self.window));
                    b.setAction(Some(objc2::sel!(changeKeys:)));
                }
                doc.addSubview(&b);
                Drawn::Link(b)
            } else if c.picture.is_some() {
                let image = NSImageView::initWithFrame(NSImageView::alloc(mtm), frame);
                image.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
                decorative(&image);
                doc.addSubview(&image);
                Drawn::Picture(image)
            } else {
                let drawn = tile(c, frame, mtm);
                if let Drawn::Tile(tile, _) = &drawn {
                    doc.addSubview(tile);
                }
                drawn
            };
            drawn.paint(c);
            fields.push(drawn);
        }
        scroll.setDocumentView(Some(&doc));
        doc.scrollPoint(CGPoint::new(
            0.,
            (f64::from(scene.height) - size.height).max(0.),
        ));
        self.window.setContentView(Some(&scroll));
        if let Some((frame, primary)) = frame {
            self.window.setFrameOrigin(CGPoint::new(
                frame.x().into(),
                primary.frame().size.height - f64::from(frame.y()) - f64::from(frame.height()),
            ));
        } else {
            self.window.center();
        }
        // The scene runs left to right in every language.
        self.badge
            .place(&self.window, &HUD_CARD, TextDirection::Ltr);
        if matches!(self.presentation, Presentation::Desktop) {
            self.window.makeKeyAndOrderFront(None);
            self.badge.show_on(&self.window);
        }
        // The arrow and page keys scroll the panel.
        self.window.makeFirstResponder(Some(&scroll));
        self.shown = Some((scene, fields));
    }
    fn event(&mut self) -> Option<PanelEvent> {
        self.window
            .ivars()
            .0
            .take()
            .or_else(|| PanelEvent::deactivated(self.window.isVisible(), self.window.isKeyWindow()))
    }
    fn close(&mut self) {
        take_away(&self.window);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::names::ColorScheme;

    struct IncreaseContrast(bool);
    impl tessera_ui::EnvironmentAppearance for IncreaseContrast {
        fn color_scheme(&self) -> ColorScheme {
            ColorScheme::Dark
        }

        fn prefers_high_contrast(&self) -> bool {
            self.0
        }
    }

    fn panel() -> Panel {
        let l = tessera_i18n::Localizer::with_locale("en");
        let model = tessera_ui::PreferencesModel::new(&l);
        Panel::build(&model, &l, 2, 3, "tall", [10, 132, 255])
    }

    #[test]
    fn increase_contrast_outlines_the_panel_layer_only_while_requested() {
        let panel = panel();
        let layer = objc2_quartz_core::CALayer::new();
        for asked in [false, true, false] {
            let scene = panel_scene(&panel, &IncreaseContrast(asked));
            let card = &scene.cells[0];
            paint_layer(&layer, card, card.fill.unwrap());
            assert_eq!(layer.borderWidth(), if asked { 1.0 } else { 0.0 });
            if asked {
                assert_eq!(layer.borderColor().unwrap(), color([255; 3]).CGColor());
            }
        }
    }

    #[test]
    fn without_increase_contrast_every_scene_value_matches_the_original() {
        use tessera_ui::panel::Cell;

        let mut panel = panel();
        for held in [Default::default(), panel.bands[0].chord] {
            panel.held = held;
            assert_eq!(
                panel_scene(&panel, &IncreaseContrast(false)),
                panel.scene(&[])
            );
        }

        // Check the title and footer against fixed geometry and colours without any bands.
        panel.toggle.clear();
        panel.bands.clear();
        let label = |x, y, width, text: &str| Cell {
            x,
            y,
            width,
            height: 28,
            radius: 0,
            fill: None,
            line: None,
            ink: [250, 250, 252],
            size: 13,
            text: text.into(),
            name: text.into(),
            edit: false,
            picture: None,
        };
        let original = Scene {
            width: 810,
            height: 126,
            cells: vec![
                Cell {
                    height: 126,
                    radius: 22,
                    fill: Some([28, 28, 31]),
                    ..label(0, 0, 810, "")
                },
                Cell {
                    size: 20,
                    ..label(24, 30, 746, &panel.title)
                },
                Cell {
                    radius: 8,
                    fill: Some([66, 66, 72]),
                    name: String::new(),
                    ..label(24, 76, 43, "Esc")
                },
                Cell {
                    ink: [193, 193, 200],
                    ..label(72, 76, 280, &panel.close)
                },
                Cell {
                    height: 36,
                    ink: [75, 165, 255],
                    edit: true,
                    ..label(643, 72, 153, &panel.change)
                },
            ],
        };
        assert_eq!(panel_scene(&panel, &IncreaseContrast(false)), original);
    }
}
