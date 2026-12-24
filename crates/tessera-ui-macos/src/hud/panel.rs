// SPDX-License-Identifier: GPL-3.0-or-later
//! A nonactivating key panel. Ordering it out returns AppKit's key window.
use crate::platform::AppKitEnvironmentAppearance;
use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, rc::Retained,
    runtime::AnyObject,
};
use objc2_app_kit::NSAccessibility;
use objc2_app_kit::{
    NSBackingStoreType, NSButton, NSColor, NSFont, NSLineBreakMode, NSPanel, NSScreen,
    NSScrollView, NSTextField, NSView, NSWindowStyleMask,
};
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_foundation::NSString;
use std::cell::Cell;
use tessera_core::geometry::Rect;
use tessera_ui::panel::{Contrast, Panel, PanelEvent, PanelSurface, Scene};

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
        self.orderOut(None);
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

/// Build the real panel without ordering it onto the desktop or taking the keyboard.
#[doc(hidden)]
pub fn panel_for_test(contrast: Option<Contrast>) -> (impl PanelSurface, Retained<NSPanel>) {
    let mut guide = Guide::new();
    guide.presentation = Presentation::Offscreen(contrast);
    let window = Retained::into_super(guide.window.clone());
    (guide, window)
}

pub struct Guide {
    presentation: Presentation,
    window: Retained<Window>,
    area: Option<Rect>,
    /// The scene on the panel and the text of each cell; the button of the system has none.
    shown: Option<(Scene, Vec<Option<Retained<NSTextField>>>)>,
}
fn paint(field: &NSTextField, c: &tessera_ui::panel::Cell) {
    field.setTextColor(Some(&color(c.ink)));
    if let (Some(fill), Some(layer)) = (c.fill, field.layer()) {
        paint_layer(&layer, c, fill);
    }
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
        window.setLevel(3);
        window.setOpaque(false);
        window.setBackgroundColor(Some(&NSColor::clearColor()));
        window.setHasShadow(true);
        window.setHidesOnDeactivate(false);
        Self {
            presentation: Presentation::Desktop,
            window,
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
            for ((cell, old), field) in scene.cells.iter().zip(&earlier.cells).zip(fields) {
                if let Some(field) = field.as_ref().filter(|_| cell != old) {
                    paint(field, cell);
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
            size.width = size.width.min(area.width - 32.);
            size.height = size.height.min(area.height - 32.);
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
            let text = NSString::from_str(&c.text);
            if c.edit {
                let b = NSButton::initWithFrame(NSButton::alloc(mtm), frame);
                b.setTitle(&text);
                b.setFont(Some(&NSFont::systemFontOfSize(c.size.into())));
                b.setAccessibilityLabel(Some(&NSString::from_str(&c.name)));
                // SAFETY: the target owns the button and implements this action.
                unsafe {
                    b.setTarget(Some(&self.window));
                    b.setAction(Some(objc2::sel!(changeKeys:)));
                }
                doc.addSubview(&b);
                fields.push(None);
                continue;
            }
            let field = NSTextField::labelWithString(&text, mtm);
            field.setFrame(frame);
            field.setFont(Some(&NSFont::systemFontOfSize(c.size.into())));
            field.setLineBreakMode(NSLineBreakMode::ByWordWrapping);
            field.setMaximumNumberOfLines(c.lines() as isize);
            field.setAccessibilityLabel(Some(&NSString::from_str(&c.name)));
            field.setWantsLayer(c.fill.is_some());
            paint(&field, c);
            doc.addSubview(&field);
            fields.push(Some(field));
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
        if matches!(self.presentation, Presentation::Desktop) {
            self.window.makeKeyAndOrderFront(None);
        }
        // The arrow and page keys scroll the panel.
        self.window.makeFirstResponder(Some(&scroll));
        self.shown = Some((scene, fields));
    }
    fn event(&mut self) -> Option<PanelEvent> {
        self.window.ivars().0.take().or_else(|| {
            (self.window.isVisible() && !self.window.isKeyWindow()).then_some(PanelEvent::Closed)
        })
    }
    fn close(&mut self) {
        self.window.orderOut(None);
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
        };
        let original = Scene {
            width: 1120,
            height: 108,
            cells: vec![
                Cell {
                    height: 108,
                    radius: 22,
                    fill: Some([28, 28, 31]),
                    ..label(0, 0, 1120, "")
                },
                Cell {
                    size: 20,
                    ..label(24, 16, 340, &panel.title)
                },
                Cell {
                    radius: 8,
                    fill: Some([66, 66, 72]),
                    name: String::new(),
                    ..label(24, 62, 43, "Esc")
                },
                Cell {
                    ink: [193, 193, 200],
                    ..label(72, 62, 280, &panel.close)
                },
                Cell {
                    radius: 8,
                    fill: Some([64, 64, 70]),
                    edit: true,
                    ..label(850, 62, 246, &panel.change)
                },
            ],
        };
        assert_eq!(panel_scene(&panel, &IncreaseContrast(false)), original);
    }
}
