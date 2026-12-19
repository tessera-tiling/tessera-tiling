// SPDX-License-Identifier: GPL-3.0-or-later
//! The menu-bar menu with its layout list and help open: every layout row of the tray menu
//! carries a
//! thumbnail AppKit keeps visible, drawn with a faint grey backing, the main window
//! filled with the plan's accent, the others outlined in it, in the fixed light-surface colours.
//! is drawn in, and "Restore layouts…" asks first. The notice's thumbnail is
//! checked in `hud_native.rs::the_notice_thumbnail_fills_the_main_window_on_a_tile`.
//! `harness = false`: `NSMenuItem` is main-thread-only, which libtest never gives a test. It
//! opens no window, menu bar item or panel; how the open menu looks needs an eye on a real Mac.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
use tessera_ui::toolkit::drawn::DrawnValues;
#[cfg(target_os = "macos")]
use tessera_ui_macos::thumbnail;

#[cfg(target_os = "macos")]
pub fn run() {
    use std::cell::RefCell;

    use block2::StackBlock;
    use objc2::MainThreadMarker;
    use objc2_app_kit::{
        NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSImage, NSMenu, NSMenuItem,
    };
    use objc2_foundation::NSString;
    use tessera_core::layout::LayoutId;
    use tessera_i18n::Localizer;
    use tessera_ui::preview::tiles::{MenuThumbnailPlan, menu_thumbnail_plan};
    use tessera_ui::toolkit::tray::{tray_items, tray_menu};
    use tessera_ui::tray::{TrayAction, TrayMenuModel};

    /// `image` drawn at 1x while `dark` (or the light appearance) is the one AppKit draws in.
    fn pixels_in(image: &NSImage, dark: bool) -> Vec<[u8; 4]> {
        // SAFETY: AppKit's appearance-name constants, never mutated.
        let name = unsafe {
            if dark {
                NSAppearanceNameDarkAqua
            } else {
                NSAppearanceNameAqua
            }
        };
        let appearance = NSAppearance::appearanceNamed(name).expect("a system appearance");
        let drawn = RefCell::new(Vec::new());
        appearance.performAsCurrentDrawingAppearance(&StackBlock::new(|| {
            *drawn.borrow_mut() = tessera_ui_test_support::macos::thumbnail::pixels(image);
        }));
        drawn.into_inner()
    }

    let mtm = MainThreadMarker::new().expect("harness = false runs on the main thread");

    // The core's colours, in both appearances, per layout.
    for layout in LayoutId::ALL {
        let plan =
            menu_thumbnail_plan(layout, &DrawnValues::DEFAULT).expect("the layout's thumbnail");
        let image = thumbnail::menu(&plan);
        assert!(
            !image.isTemplate(),
            "{layout:?}: a template loses the accent colour"
        );
        if layout == LayoutId::Maximized {
            // The "+2" is drawn over the fill.
            let bare = thumbnail::menu(&MenuThumbnailPlan {
                badge: None,
                ..plan.clone()
            });
            assert_ne!(
                tessera_ui_test_support::macos::thumbnail::pixels(&image),
                tessera_ui_test_support::macos::thumbnail::pixels(&bare),
                "maximized: no +N drawn"
            );
        }
        let size = image.size();
        assert_eq!((size.width, size.height), plan.size, "{layout:?}: size");
        let width = size.width as usize;
        let mut main_pixels = Vec::new();
        for dark in [true, false] {
            let pixels = pixels_in(&image, dark);
            let at = |x: f64, y: f64| pixels[y as usize * width + x as usize];
            let accent = [plan.accent.0, plan.accent.1, plan.accent.2];
            let accented =
                |pixel: [u8; 4]| pixel[3] > 100 && pixel[1] > pixel[0].saturating_add(30);
            assert!(
                f64::from(at(0.0, 0.0)[3]) < plan.backdrop_opacity * 255.0,
                "{layout:?}: the backing's corner is rounded"
            );
            for tile in &plan.tiles {
                let (x, y, w, h) = (
                    tile.shape.rect.x,
                    tile.shape.rect.y,
                    tile.shape.rect.width,
                    tile.shape.rect.height,
                );
                let main = tile.main;
                if w < 4.0 || h < 4.0 {
                    continue;
                }
                // The "+N" of a stacked layout is drawn over the middle: read the main fill beside it.
                let centre = if main {
                    at((x + 2.0).floor(), (y + 2.0).floor())
                } else {
                    at((x + w / 2.0).floor(), (y + h / 2.0).floor())
                };
                if main {
                    assert_eq!(centre[3], 255, "{layout:?}: the main window is opaque");
                    for (got, want) in centre[..3].iter().zip(accent) {
                        assert!(
                            got.abs_diff(want) <= 3,
                            "{layout:?} dark={dark}: main {centre:?} is not the accent {accent:?}"
                        );
                    }
                    main_pixels.push(centre);
                } else {
                    // Floating windows overlap, so another's outline can cross this centre.
                    assert!(
                        layout == LayoutId::Floating || !accented(centre),
                        "{layout:?} dark={dark}: another window is outlined, not filled: {centre:?}"
                    );
                    let outlined = (x as usize..(x + w).ceil() as usize)
                        .flat_map(|column| {
                            (y as usize..(y + h).ceil() as usize).map(move |row| (column, row))
                        })
                        .filter(|&(column, row)| accented(pixels[row * width + column]))
                        .count();
                    assert!(
                        outlined > 0,
                        "{layout:?} dark={dark}: another window has no accent outline"
                    );
                }
            }
        }
        // The menu thumbnail keeps the plan's fixed light-surface accent in both appearances.
        for pair in main_pixels.chunks(2) {
            assert_eq!(
                pair[0], pair[1],
                "{layout:?}: different colours across appearances"
            );
        }
    }

    // The backing's corner is the radius the menu thumbnail declares: the pixel one point in
    // from a 3 pt corner is painted as the backing is, and the outermost one is fainter.
    let plan = menu_thumbnail_plan(LayoutId::Grid, &DrawnValues::DEFAULT).expect("a thumbnail");
    let backing = thumbnail::menu(&MenuThumbnailPlan {
        tiles: Vec::new(),
        badge: None,
        ..plan.clone()
    });
    let backing = tessera_ui_test_support::macos::thumbnail::pixels(&backing);
    let painted = (plan.backdrop_opacity * 255.0) as u8 * 3 / 4;
    let width = plan.size.0 as usize;
    assert!(
        backing[0][3] < painted,
        "the outermost pixel of the corner is fainter than the backing"
    );
    assert!(
        backing[width + 1][3] >= painted,
        "the backing is rounded by menu.thumbnail_radius, not by the picture's canvas radius"
    );

    // The rows the tray menu publishes.
    let localizer = Localizer::with_locale("pt-BR");
    let model = TrayMenuModel::new(true, LayoutId::Column, LayoutId::ALL.to_vec());
    let items = tray_items(&tray_menu(&model), &localizer);
    let layouts = items
        .iter()
        .find(|item| item.is_submenu() && item.children().iter().any(|row| row.layout.is_some()))
        .expect("the layout submenu");
    // The submenu also holds a separator and "All layouts…", which stand for no layout.
    let rows: Vec<_> = layouts
        .children()
        .iter()
        .filter(|row| row.layout.is_some())
        .collect();
    assert_eq!(rows.len(), LayoutId::ALL.len());
    let menu = NSMenu::new(mtm);
    for row in rows {
        let layout = row.layout.expect("filtered to the layout rows");
        let plan =
            menu_thumbnail_plan(layout, &DrawnValues::DEFAULT).expect("the layout's thumbnail");
        let image = thumbnail::menu(&plan);
        assert!(
            tessera_ui_test_support::macos::thumbnail::painted(&image) > 0,
            "{layout:?}: blank thumbnail"
        );
        let item = NSMenuItem::new(mtm);
        item.setTitle(&NSString::from_str(&row.label));
        thumbnail::show_in_menu(&item, Some(&image));
        menu.addItem(&item);
        assert!(item.image().is_some(), "{layout:?}: no image");
        assert!(
            crate::common::image_always_visible(&item),
            "{layout:?}: AppKit may hide the image"
        );
    }
    assert_eq!(menu.numberOfItems() as usize, LayoutId::ALL.len());

    let help = items
        .iter()
        .rev()
        .find(|item| {
            item.is_submenu()
                && item
                    .children()
                    .iter()
                    .any(|row| row.action == Some(TrayAction::ResetLayouts))
        })
        .expect("the help submenu");
    let reset = help
        .children()
        .iter()
        .find(|row| row.action == Some(TrayAction::ResetLayouts))
        .expect("restore layouts");
    assert!(
        reset.label.ends_with('…'),
        "{:?}: it asks before restoring, so it ends in an ellipsis",
        reset.label
    );
    println!("test menubar_menu_draws_its_thumbnails ... ok");
}
