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
pub struct Guide {
    window: Retained<Window>,
    area: Option<Rect>,
    /// The scene on the panel and the text of each cell; the button of the system has none.
    shown: Option<(Scene, Vec<Option<Retained<NSTextField>>>)>,
}
fn paint(field: &NSTextField, c: &tessera_ui::panel::Cell) {
    field.setTextColor(Some(&color(c.ink)));
    if let (Some(fill), Some(layer)) = (c.fill, field.layer()) {
        layer.setCornerRadius(c.radius.into());
        layer.setBackgroundColor(Some(&color(fill).CGColor()));
        if let Some((width, line)) = c.line {
            layer.setBorderWidth(width.into());
            layer.setBorderColor(Some(&color(line).CGColor()));
        }
    }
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
            window,
            area: None,
            shown: None,
        }
    }
}
/// Logical tree consumed by the panel renderer.
pub fn guide_tree(panel: &Panel, contrast: Option<Contrast>) -> tessera_ui::panel::Scene {
    panel.scene_in(&[], contrast)
}

impl PanelSurface for Guide {
    fn place_within(&mut self, area: Rect) {
        self.area = Some(area);
    }
    fn show(&mut self, panel: &Panel) {
        let mtm = self.window.mtm();
        let scene = guide_tree(panel, Contrast::asked_by(&AppKitEnvironmentAppearance));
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
        self.window.makeKeyAndOrderFront(None);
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
#[test]
fn shortcuts_panel_conforms() {
    tessera_ui_test_support::conformance::assert_guide(Some("macos"), guide_tree);
}
