// SPDX-License-Identifier: GPL-3.0-or-later
use objc2_app_kit::{NSColorRenderingIntent, NSColorSpace, NSScrollView, NSWindow};
use tessera_ui::panel::Scene;

pub(crate) fn pictures_show_their_main_window(w: &NSWindow, scene: &Scene) {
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
        let bitmap = bitmap
            .bitmapImageRepByConvertingToColorSpace_renderingIntent(
                &NSColorSpace::sRGBColorSpace(),
                NSColorRenderingIntent::Default,
            )
            .unwrap();
        let main = picture.palette.accent.fill;
        let wanted = [main.0, main.1, main.2];
        let painted = (0..bitmap.pixelsWide())
            .flat_map(|x| (0..bitmap.pixelsHigh()).map(move |y| (x, y)))
            .filter_map(|(x, y)| bitmap.colorAtX_y(x, y))
            .any(|c| {
                c.alphaComponent() > 0.99
                    && [c.redComponent(), c.greenComponent(), c.blueComponent()]
                        .map(|v| (v * 255.).round() as u8)
                        .iter()
                        .zip(wanted)
                        .all(|(a, b)| a.abs_diff(b) <= 12)
            });
        assert!(painted, "cell {i} does not show {main:?}");
    }
    assert!(found > 0, "the panel has no picture");
}
