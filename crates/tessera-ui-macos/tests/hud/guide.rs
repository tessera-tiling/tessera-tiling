// SPDX-License-Identifier: GPL-3.0-or-later
//! Inspect the document view, including cells scrolled out of sight.
use objc2::{AnyThread, MainThreadMarker, rc::Retained};
use objc2_app_kit::{
    NSAccessibility, NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication,
    NSAttributedStringNSStringDrawing, NSBitmapImageRep, NSButton, NSColor, NSColorRenderingIntent,
    NSColorSpace, NSDeviceRGBColorSpace, NSEvent, NSEventModifierFlags as Flags, NSEventType,
    NSImageView, NSScrollView, NSTextField, NSView, NSWindow,
};
use objc2_foundation::{NSPoint, NSRange, NSString};
use tessera_core::geometry::Rect;
use tessera_ui::panel::{PanelSurface, Scene};
use tessera_ui_macos::panel_for_test;
use tessera_ui_test_support::conformance::guide::{Value, fixture, json, strong, verify};

fn rgb(c: &NSColor) -> [u8; 3] {
    [c.redComponent(), c.greenComponent(), c.blueComponent()].map(|v| (v * 255.).round() as u8)
}

fn text_of(tile: &NSView) -> Retained<NSTextField> {
    let text = tile.subviews().firstObject().expect("the text of the tile");
    text.downcast().expect("a label")
}

/// The first letter that `tile` draws, in points from the left and the top of the document:
/// left, top, right and bottom side of its ink.
fn first_letter(tile: &NSView, scale: f64) -> [f64; 4] {
    let text = text_of(tile);
    let bounds = text.bounds();
    // SAFETY: null planes ask AppKit to allocate the RGBA pixels; the color space is a constant.
    let bitmap = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            std::ptr::null_mut(),
            (bounds.size.width * scale) as isize,
            (bounds.size.height * scale) as isize,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            0,
            0,
        )
    }
    .expect("an RGBA bitmap for the text");
    bitmap.setSize(bounds.size);
    text.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    let ink = |x| {
        (0..bitmap.pixelsHigh())
            .filter(|&y| {
                bitmap
                    .colorAtX_y(x, y)
                    .is_some_and(|c| c.alphaComponent() > 0.3)
            })
            .collect::<Vec<_>>()
    };
    let title = text.attributedStringValue();
    let first = title.string().to_string().chars().next().unwrap();
    // Kerning can leave no fully transparent column between the first few glyphs at 1x.
    let advance = title
        .attributedSubstringFromRange(NSRange::new(0, first.len_utf16()))
        .size()
        .width;
    let columns: Vec<_> = (0..bitmap.pixelsWide())
        .map(|x| (x, ink(x)))
        .skip_while(|(_, rows)| rows.is_empty())
        .take((advance * scale).ceil() as usize)
        .take_while(|(_, rows)| !rows.is_empty())
        .collect();
    let rows = columns.iter().flat_map(|(_, rows)| rows);
    let (top, bottom) = (rows.clone().min().unwrap(), rows.max().unwrap());
    let (left, right) = (columns[0].0, columns.last().unwrap().0);
    // SAFETY: the superview is read on the main thread while the panel keeps it.
    let document = unsafe { tile.superview() }.unwrap().bounds().size.height;
    let (cell, field) = (tile.frame(), text.frame());
    let x = cell.origin.x + field.origin.x;
    let y = document - cell.origin.y - field.origin.y - field.size.height;
    [
        x + left as f64 / scale,
        y + *top as f64 / scale,
        x + (right + 1) as f64 / scale,
        y + (*bottom + 1) as f64 / scale,
    ]
}

/// Each letter stands in the middle of its key, and the text beside a key on the line of the key.
fn letters_stand_in_the_middle(w: &NSWindow, scene: &Scene, scale: f64) {
    let scroll = w.contentView().unwrap().downcast::<NSScrollView>().unwrap();
    let tiles = scroll.documentView().unwrap().subviews();
    let middle = |[left, top, right, bottom]: [f64; 4]| ((left + right) / 2., (top + bottom) / 2.);
    let (mut keys, mut lines) = (0, 0);
    for (i, key) in scene.cells.iter().enumerate() {
        // A comma or a full stop stands low in its key, and a word has more than one letter.
        let letter = key.text.chars().all(|c| c.is_ascii_alphanumeric()) && key.text.len() == 1;
        if key.radius != 8 || !letter {
            continue;
        }
        keys += 1;
        let (x, y) = middle(first_letter(&tiles.objectAtIndex(i), scale));
        let wanted = (
            f64::from(key.x) + f64::from(key.width) / 2.,
            f64::from(key.y) + f64::from(key.height) / 2.,
        );
        assert!(
            (x - wanted.0).abs() <= 1. && (y - wanted.1).abs() <= 1.,
            "{:?} stands at {x}, {y}; the middle of its key is {wanted:?}",
            key.text
        );
        let beside = &scene.cells[i + 1];
        if beside.radius == 0 && 2 * key.y + key.height == 2 * beside.y + beside.height {
            lines += 1;
            let tile = tiles.objectAtIndex(i + 1);
            let ink = first_letter(&tile, scale);
            let text = middle(ink).1;
            assert!(
                (text - y).abs() <= 1.,
                "at {scale}x, {:?} stands at {text}, its key {:?} at {y}; ink {ink:?}; field {:?}",
                beside.text,
                key.text,
                text_of(&tile).frame(),
            );
        }
    }
    assert!(keys >= 20 && lines >= 10, "{keys} keys, {lines} lines");
}

/// Each picture of a layout shows its main window in the colour the scene gives it.
pub(super) fn pictures_show_their_main_window(w: &NSWindow, scene: &Scene) {
    let scroll = w.contentView().unwrap().downcast::<NSScrollView>().unwrap();
    let tiles = scroll.documentView().unwrap().subviews();
    let mut found = 0;
    for (i, cell) in scene.cells.iter().enumerate() {
        let Some(picture) = &cell.picture else {
            continue;
        };
        found += 1;
        let view = tiles.objectAtIndex(i);
        let bounds = view.bounds();
        let bitmap = view.bitmapImageRepForCachingDisplayInRect(bounds).unwrap();
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        // The bitmap has the colours of the display.
        let bitmap = bitmap
            .bitmapImageRepByConvertingToColorSpace_renderingIntent(
                &NSColorSpace::sRGBColorSpace(),
                NSColorRenderingIntent::Default,
            )
            .unwrap();
        let main = picture.palette.accent.fill;
        let near = |c: [u8; 3]| {
            let wanted = [main.0, main.1, main.2];
            c.iter().zip(wanted).all(|(a, b)| a.abs_diff(b) <= 12)
        };
        let painted = (0..bitmap.pixelsWide())
            .flat_map(|x| (0..bitmap.pixelsHigh()).map(move |y| (x, y)))
            .filter_map(|(x, y)| bitmap.colorAtX_y(x, y))
            .any(|c| c.alphaComponent() > 0.99 && near(rgb(&c)));
        assert!(painted, "cell {i} does not show {main:?}");
    }
    assert!(found > 0, "the panel has no picture");
}

fn observe(w: &NSWindow) -> (Value, Retained<NSButton>) {
    assert!(!w.isVisible() && !w.isKeyWindow());
    let scroll = w.contentView().unwrap().downcast::<NSScrollView>().unwrap();
    let doc = scroll.documentView().unwrap();
    let size = doc.frame().size;
    let mut button = None;
    let mut cells = Vec::new();
    for v in doc.subviews().iter() {
        let f = v.frame();
        let mut cell = json!({"x":f.origin.x as i32,"y":(size.height-f.origin.y-f.size.height) as i32,
            "width":f.size.width as i32,"height":f.size.height as i32,
            "name":v.accessibilityLabel().map(|s|s.to_string()),"edit":v.downcast_ref::<NSButton>().is_some(),
            "drawing":v.downcast_ref::<NSImageView>().is_some()});
        if let Some(icon) = v.downcast_ref::<NSImageView>() {
            assert!(icon.image().is_some_and(|image| image.size().width > 0.));
            assert!(!icon.isAccessibilityElement(), "a drawing is decoration");
            for (field, value) in [
                ("name", json!("")),
                ("text", json!("")),
                ("fill", json!(null)),
                ("line", json!(null)),
                ("radius", json!(0)),
            ] {
                cell[field] = value;
            }
            cells.push(cell);
            continue;
        }
        if v.downcast_ref::<NSButton>().is_none() {
            let field = text_of(&v);
            cell["name"] = json!(field.accessibilityLabel().map(|s| s.to_string()));
            cell["text"] = json!(field.stringValue().to_string());
            cell["size"] = json!(field.font().unwrap().pointSize() as i32);
            cell["ink"] = json!(rgb(&field.textColor().unwrap()));
            let layer = v.layer();
            cell["radius"] = json!(layer.as_ref().map_or(0, |l| l.cornerRadius() as i32));
            cell["fill"] = json!(
                layer
                    .as_ref()
                    .and_then(|l| l.backgroundColor())
                    .and_then(|c| NSColor::colorWithCGColor(&c))
                    .map(|c| rgb(&c))
            );
            cell["line"] = json!(layer.filter(|l| l.borderWidth() > 0.).map(|l| (
                l.borderWidth() as i32,
                rgb(&NSColor::colorWithCGColor(&l.borderColor().unwrap()).unwrap())
            )));
        } else {
            let b = v.downcast::<NSButton>().unwrap();
            cell["text"] = json!(b.title().to_string());
            cell["size"] = json!(b.font().unwrap().pointSize() as i32);
            cell["ink"] = json!(rgb(&b.contentTintColor().unwrap()));
            assert!(!b.isBordered(), "the link has no surface");
            for (field, none) in [
                ("fill", json!(null)),
                ("line", json!(null)),
                ("radius", json!(0)),
            ] {
                cell[field] = none;
            }
            button = Some(b);
        }
        cells.push(cell);
    }
    let role = w.accessibilityRole().unwrap().to_string();
    (
        json!({"role":role,"title":w.title().to_string(),
        "width":size.width as i32,"height":size.height as i32,"cells":cells}),
        button.unwrap(),
    )
}

fn modifiers(w: &NSWindow, flags: Flags) {
    let empty = NSString::from_str("");
    let event=NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
        NSEventType::FlagsChanged,NSPoint::new(0.,0.),flags,0.,w.windowNumber(),None,&empty,&empty,false,0).unwrap();
    w.flagsChanged(&event);
}

pub fn run() {
    let app = NSApplication::sharedApplication(MainThreadMarker::new().unwrap());
    let original = app.appearance();
    // SAFETY: immutable AppKit appearance names.
    let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    for (mode, name) in [("light", light), ("dark", dark), ("contrast", dark)] {
        let contrast = (mode == "contrast").then(strong);
        app.setAppearance(NSAppearance::appearanceNamed(name).as_deref());
        let (mut guide, w, _) = panel_for_test(contrast);
        guide.place_within(Rect::new(0, 0, 1120, 677).expect("the hosted test work area"));
        let mut panel = fixture(mode);
        guide.show(&panel);
        let (idle, _) = observe(&w);
        let scene = panel.scene_in(&[], contrast);
        for scale in [1., 2.] {
            letters_stand_in_the_middle(&w, &scene, scale);
        }
        for held in [Default::default(), panel.bands[1].chord, Default::default()] {
            panel.held = held;
            guide.show(&panel);
            pictures_show_their_main_window(&w, &panel.scene_in(&[], contrast));
        }
        let k = panel.bands[0].chord;
        let mut flags = Flags::empty();
        flags.set(Flags::Control, k.ctrl);
        flags.set(Flags::Shift, k.shift);
        flags.set(Flags::Command, k.meta);
        flags.set(Flags::Option, k.alt);
        modifiers(&w, flags);
        let held = guide.event().unwrap();
        panel.held = k;
        guide.show(&panel);
        let (lit, _) = observe(&w);
        modifiers(&w, Flags::empty());
        let released = guide.event().unwrap();
        panel.held = Default::default();
        guide.show(&panel);
        let (plain, button) = observe(&w);
        // SAFETY: the panel retains the button and its target is still alive.
        unsafe { assert!(button.sendAction_to(button.action(), button.target().as_deref())) };
        let change = guide.event().unwrap();
        guide.close();
        let (mut second, other, _) = panel_for_test(contrast);
        second.show(&panel);
        assert!(!other.isVisible() && !other.isKeyWindow());
        // SAFETY: the guide subclass implements cancelOperation: with a nullable sender.
        unsafe {
            let _: () =
                objc2::msg_send![&*other,cancelOperation:None::<&objc2::runtime::AnyObject>];
        }
        let closed = second.event().unwrap();
        second.close();
        verify(
            "macos",
            mode,
            contrast,
            [idle, lit, plain],
            [held, released, change, closed],
        );
    }
    app.setAppearance(original.as_deref());
}
