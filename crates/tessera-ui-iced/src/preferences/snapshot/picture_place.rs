// SPDX-License-Identifier: GPL-3.0-or-later
use super::super::tests::{host_of, monitors};
use super::*;

/// One item of the page: its node, the rectangle iced gives it, and the one of what it draws. An
/// item without an area draws nothing: the stack of iced drops it.
type Place = (NodeId, Rectangle, Option<Rectangle>);

fn places(items: &[Item], size: (u32, u32)) -> Vec<Place> {
    let renderer = iced::futures::executor::block_on(iced::Renderer::new(
        crate::surface_draw::FONT,
        Pixels(16.0),
        Some("tiny-skia"),
    ))
    .expect("tiny-skia lays out without a display");
    let mut page = crate::surface_draw::element_at_scale(items, false, None, None, 1.0);
    let mut tree = Tree::new(&page);
    let window = Size::new(size.0 as f32, size.1 as f32);
    let node = page.as_widget_mut().layout(
        &mut tree,
        &renderer,
        &layout::Limits::new(Size::ZERO, window),
    );
    let stack = Layout::new(&node).child(0);
    assert_eq!(
        stack.children().len(),
        items.len(),
        "one place for each item"
    );
    items
        .iter()
        .zip(stack.children())
        .map(|(item, pin)| {
            let place = pin.child(0).child(0);
            let bounds = place.bounds();
            let (x, y, ..) = item.frame;
            assert_eq!(
                (bounds.x, bounds.y),
                (x as f32, y as f32),
                "the place is not the one of {:?}",
                item.id
            );
            let drawn = place.children().next().map(|drawn| drawn.bounds());
            (item.id.clone(), bounds, drawn)
        })
        .collect()
}

/// An empty picture place already has its final rectangle, and its first picture moves nothing on
/// the page. The raster has half the side of the place: a place that took the size of its picture
/// would shrink.
#[test]
fn a_picture_place_has_its_final_rectangle_before_its_first_picture() {
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    let sink = Rc::new(RefCell::new(Vec::new()));
    let mut host = host_of(monitors(), Rc::clone(&sink));
    for section in [SectionId::Layouts, SectionId::Session] {
        for page_width in [1120, 800] {
            host.open(section);
            host.resized(page_width, 780);
            let items = sink.borrow().clone();
            let empty = places(&items, host.size);
            let mut shown = 0;
            for (item, place) in items.iter().zip(&empty) {
                let Widget::Picture(picture) = &item.widget else {
                    continue;
                };
                let (x, y, width, height) = item.frame;
                assert!(
                    picture.image(false, width, height).is_none(),
                    "{:?} has a picture already",
                    item.id
                );
                let frame = Rectangle {
                    x: x as f32,
                    y: y as f32,
                    width: width as f32,
                    height: height as f32,
                };
                assert_eq!(
                    *place,
                    (item.id.clone(), frame, Some(frame)),
                    "{:?} while empty",
                    item.id
                );
                picture.prepare_for_snapshot(false, width, height, 0.5, std::time::Duration::ZERO);
                let artwork = picture.source.artwork(PictureContext {
                    dark: false,
                    high_contrast: false,
                    size: (f64::from(width), f64::from(height)),
                    playback: Playback::Still,
                });
                let arrived = picture.image(false, width, height).is_some();
                assert_eq!(arrived, artwork.is_some(), "the picture of {:?}", item.id);
                shown += usize::from(arrived);
            }
            assert!(shown > 0, "{section:?} at {page_width} shows no picture");
            let filled = places(&items, host.size);
            assert_eq!(filled.len(), empty.len());
            let moved: Vec<_> = empty.iter().zip(&filled).filter(|(a, b)| a != b).collect();
            assert!(
                moved.is_empty(),
                "{section:?} at {page_width}: a picture moved its page: {moved:?}"
            );
            println!(
                "{section:?} at {page_width}: {shown} pictures, {} places",
                empty.len()
            );
        }
    }
}
