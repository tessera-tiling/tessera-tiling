// SPDX-License-Identifier: GPL-3.0-or-later
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::Bool;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSBitmapImageFileType, NSBitmapImageRep, NSImage, NSView,
};
use objc2_foundation::{NSDictionary, NSPoint, NSRect, NSSize};
use tessera_i18n::Localizer;
use tessera_ui::hud::{Hud, HudMessage, HudNotice};
use tessera_ui::preferences::OpenWindows;
use tessera_ui::{HudSurface, PreferencesHost, SectionId};
use tessera_ui_macos::{AppKitHudSurface, AppKitRuntimeAdapter};

use crate::common;

fn bitmap(view: &NSView) -> Retained<NSBitmapImageRep> {
    view.layoutSubtreeIfNeeded();
    view.displayIfNeeded();
    let bounds = view.bounds();
    let snapshot = view
        .bitmapImageRepForCachingDisplayInRect(bounds)
        .expect("a view bitmap");
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &snapshot);
    snapshot
}

pub fn run() {
    let Some(dir) = std::env::var_os("TESSERA_NOTICE_CAPTURE_DIR") else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    std::fs::create_dir_all(&dir).expect("capture directory");
    let mtm = MainThreadMarker::new().expect("AppKit main thread");
    let app = NSApplication::sharedApplication(mtm);
    let former = app.appearance();
    let localizer = Arc::new(Localizer::with_locale("en"));
    let adapter = AppKitRuntimeAdapter::new();
    common::grant(&adapter);
    let model = common::mac_model(&localizer);
    adapter.configure_preferences(
        model.clone(),
        Rc::new(move || model.clone()),
        Rc::new(|| OpenWindows::Listed(Vec::new())),
        None,
        Rc::new(|_| Ok(())),
    );
    let page = common::present_invisibly(&adapter, mtm, SectionId::About);
    let (kind, notice) = match std::env::var("TESSERA_NOTICE_CAPTURE_KIND").as_deref() {
        Ok("ignored-settings") => {
            use tessera_ui::preferences::{
                FileWarning,
                problems::{self, Problem},
            };
            let mut model = common::mac_model(&localizer);
            model.debug.file_warnings = ["1  not-a-setting", "3  padding", "layouts"]
                .map(|row| FileWarning {
                    row: row.to_owned(),
                    ..Default::default()
                })
                .into();
            (
                "ignored-settings",
                problems::notice(
                    &model,
                    &[Problem::Settings],
                    true,
                    false,
                    false,
                    true,
                    &localizer,
                ),
            )
        }
        Ok("new-version") | Err(std::env::VarError::NotPresent) => (
            "new-version",
            HudNotice::new(
                HudMessage::NewVersion {
                    version: "2.0.0",
                    running: "1.0.0",
                },
                &localizer,
            ),
        ),
        other => panic!("unknown notice capture kind: {other:?}"),
    };
    let notice = Hud::tree(&notice);
    // SAFETY: the AppKit appearance names are immutable system constants.
    for (name, appearance) in unsafe {
        [
            ("light", NSAppearanceNameAqua),
            ("dark", NSAppearanceNameDarkAqua),
        ]
    } {
        let appearance = NSAppearance::appearanceNamed(appearance).expect("native appearance");
        app.setAppearance(Some(&appearance));
        page.setAppearance(Some(&appearance));
        common::settle(&page);
        let hud = AppKitHudSurface::new(
            Duration::from_secs(8),
            Arc::clone(&localizer),
            tessera_ui::toolkit::drawn::DrawnValues::DEFAULT,
        );
        hud.place_within(tessera_core::geometry::Rect::new(0, 0, 1280, 900).expect("capture area"));
        hud.show(&notice);
        let card = common::shown_cards(mtm)
            .into_iter()
            .find(|window| window.downcast_ref::<objc2_app_kit::NSPanel>().is_some())
            .expect("notice panel");
        common::make_invisible(&card);
        card.setAppearance(Some(&appearance));
        common::settle(&card);
        let page_view = page.contentView().expect("About page");
        let notice_view = card.contentView().expect("notice content");
        let page_size = page_view.bounds().size;
        let card_size = notice_view.bounds().size;
        assert!(
            page_size.width > card_size.width && page_size.height > card_size.height,
            "page {page_size:?}, card {card_size:?}"
        );
        let card_pixels = bitmap(&notice_view);
        let ground = std::cell::RefCell::new(None);
        appearance.performAsCurrentDrawingAppearance(&block2::StackBlock::new(|| {
            ground.replace(
                objc2_app_kit::NSColor::windowBackgroundColor()
                    .colorUsingColorSpace(&objc2_app_kit::NSColorSpace::sRGBColorSpace()),
            );
        }));
        let ground = ground.into_inner().expect("resolved window colour");
        let image = NSImage::imageWithSize_flipped_drawingHandler(
            page_size,
            false,
            &block2::RcBlock::new(move |rect| {
                ground.setFill();
                objc2_app_kit::NSBezierPath::fillRect(rect);
                page_view.displayRectIgnoringOpacity_inContext(
                    rect,
                    &objc2_app_kit::NSGraphicsContext::currentContext().expect("capture context"),
                );
                let origin = NSPoint::new(page_size.width - card_size.width - 24.0, 24.0);
                assert!(card_pixels.drawInRect(NSRect::new(
                    origin,
                    NSSize::new(card_size.width, card_size.height)
                )));
                Bool::YES
            }),
        );
        let tiff = image.TIFFRepresentation().expect("composite pixels");
        let image = NSBitmapImageRep::imageRepWithData(&tiff).expect("composite bitmap");
        // SAFETY: the PNG properties dictionary is empty.
        let png = unsafe {
            image.representationUsingType_properties(
                NSBitmapImageFileType::PNG,
                &NSDictionary::new(),
            )
        }
        .expect("PNG representation");
        let file = dir.join(format!("macos-{kind}-{name}.png"));
        std::fs::write(&file, png.to_vec()).expect("capture file");
        println!(
            "captured {} ({}x{})",
            file.display(),
            image.pixelsWide(),
            image.pixelsHigh()
        );
        hud.destroy();
    }
    page.close();
    app.setAppearance(former.as_deref());
}
