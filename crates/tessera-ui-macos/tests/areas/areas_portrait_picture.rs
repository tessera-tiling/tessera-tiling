// SPDX-License-Identifier: GPL-3.0-or-later
//! The picture of a portrait monitor stands in the centre of the picture area of its card, and it
//! is drawn for the width the card has: when the page opens, and each time the window changes width.
//!
//! The page is a view that only exists on the process main thread, so the test has
//! `harness = false`; it needs a macOS session.

#[cfg(target_os = "macos")]
#[path = "monitor_width.rs"]
pub mod monitor_width;

#[cfg(target_os = "macos")]
mod native {
    use super::monitor_width::{OPEN, WIDE, check_cards, model};
    use std::rc::Rc;

    use objc2::MainThreadMarker;
    use objc2::rc::Retained;
    use objc2_app_kit::{
        NSApplication, NSApplicationActivationPolicy, NSImageView, NSLayoutAttribute,
        NSLayoutRelation, NSView, NSWindow,
    };
    use objc2_foundation::NSSize;
    use tessera_ui::preferences::OpenWindows;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::{ActionBus, PreferencesHost, SESSION_CHANGED_ACTION};
    use tessera_ui_macos::AppKitRuntimeAdapter;

    // Window::split locks both the window and the split controller's view.
    // Move both limits in this fixture so the existing peers see a new width.
    fn widen(window: &NSWindow) {
        let root = window.contentViewController().expect("split").view();
        let pins: Vec<_> = root
            .constraints()
            .iter()
            .filter(|c| {
                c.firstAttribute() == NSLayoutAttribute::Width
                    && c.secondAttribute() == NSLayoutAttribute::NotAnAttribute
                    && c.relation() == NSLayoutRelation::Equal
                    && (c.constant() - f64::from(OPEN)).abs() < 0.5
                    && c.priority() < 1000.0
            })
            .collect();
        assert_eq!(pins.len(), 1, "one fixed split width");
        let width = f64::from(WIDE);
        window.setContentMaxSize(NSSize::new(width, window.contentMaxSize().height));
        pins[0].setConstant(width);
        window.setContentSize(NSSize::new(width, root.frame().size.height));
        crate::common::settle(window);
        assert!(
            (root.bounds().size.width - width).abs() <= 1.0,
            "split must grow"
        );
    }

    // The pictures share a board. Its direct children are the two card peers. Each card is as
    // wide as the core solves it, and its picture fills it between its insets.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    fn check_board(when: &str, window: &NSWindow, pictures: &[Retained<NSImageView>]) -> f64 {
        let mut board = window.contentView().expect("content");
        while let Some(child) = board
            .subviews()
            .iter()
            .find(|child| pictures.iter().all(|picture| picture.isDescendantOf(child)))
        {
            board = child;
        }
        let width = board.bounds().size.width;
        let cards: [f64; 2] = std::array::from_fn(|i| {
            let card = board
                .subviews()
                .iter()
                .find(|child| pictures[i].isDescendantOf(child))
                .expect("monitor card");
            card.alignmentRectForFrame(card.frame()).size.width
        });
        println!("{when}: board {width}, cards {cards:?}");
        check_cards(width as u32, cards);
        let inset = f64::from(DrawnValues::DEFAULT.card.padding_inline);
        for (picture, card) in pictures.iter().zip(cards) {
            let filled = picture.frame().size.width + 2.0 * inset;
            assert!(
                (filled - card).abs() <= 1.0,
                "{when}: picture must fill its card: {filled} of {card}"
            );
        }
        width
    }

    /// The free space at the left and at the right of what `view` draws, and the size of what it
    /// draws, in points.
    struct Drawn {
        left: f64,
        right: f64,
        width: f64,
        height: f64,
    }

    fn drawn(view: &NSView) -> Drawn {
        let bounds = view.bounds();
        assert!(
            bounds.size.width > 0.0 && bounds.size.height > 0.0,
            "empty picture bounds: {bounds:?}"
        );
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the view");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let (wide, high) = (bitmap.pixelsWide(), bitmap.pixelsHigh());
        let painted = |x: isize, y: isize| {
            bitmap
                .colorAtX_y(x, y)
                .is_some_and(|pixel| pixel.alphaComponent() > 0.02)
        };
        let columns: Vec<isize> = (0..wide)
            .filter(|x| (0..high).any(|y| painted(*x, y)))
            .collect();
        let rows: Vec<isize> = (0..high)
            .filter(|y| (0..wide).any(|x| painted(x, *y)))
            .collect();
        #[allow(clippy::cast_precision_loss)]
        let points = |pixels: isize| pixels as f64 * bounds.size.width / wide as f64;
        let (first, last) = (columns[0], columns[columns.len() - 1]);
        Drawn {
            left: points(first),
            right: points(wide - 1 - last),
            width: points(last + 1 - first),
            height: points(rows[rows.len() - 1] + 1 - rows[0]),
        }
    }

    /// The pictures of the two cards, the landscape one first.
    fn thumbnails(window: &NSWindow) -> Vec<Retained<NSImageView>> {
        let page = window.contentView().expect("the window has content");
        page.layoutSubtreeIfNeeded();
        let mut views = Vec::new();
        crate::common::pictures(&page, &mut views);
        let mut cards: Vec<_> = views
            .into_iter()
            .filter_map(|view| view.downcast::<NSImageView>().ok())
            .filter(|view| view.frame().size.width > 100.0)
            .collect();
        cards.sort_by(|a, b| {
            let left = |view: &NSImageView| page.convertRect_fromView(view.bounds(), Some(view));
            left(a).origin.x.total_cmp(&left(b).origin.x)
        });
        cards
    }

    fn assert_centred(when: &str, window: &NSWindow) -> (f64, [f64; 2]) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        let cards = loop {
            let cards = thumbnails(window);
            if cards.len() == 2
                && cards.iter().all(|view| {
                    let frame = view.frame().size;
                    frame.height > 0.0
                        && view.image().is_some_and(|image| {
                            let size = image.size();
                            (size.width - frame.width).abs() <= 1.0
                                && (size.height - frame.height).abs() <= 1.0
                        })
                })
            {
                break cards;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "{when}: pictures were not prepared"
            );
            crate::common::spin();
        };
        assert_eq!(cards.len(), 2, "{when}: one picture per card");
        let board = check_board(when, window, &cards);
        let aspect = DrawnValues::DEFAULT.areas.thumbnail_aspect;
        let size = |view: &NSImageView| {
            let (frame, image) = (view.frame().size, view.image().expect("a picture").size());
            let (left, right) = (drawn(view).left, drawn(view).right);
            println!("{when}: view {frame:?} image {image:?} free {left} and {right}");
            (frame, image)
        };
        for card in &cards {
            let (frame, image) = size(card);
            assert!(
                (frame.width - image.width).abs() <= 1.0
                    && (frame.height - image.height).abs() <= 1.0
                    && (frame.height - frame.width * aspect).abs() <= 1.0,
                "{when}: the picture is drawn for the picture area of its card: \
                 view {frame:?}, image {image:?}"
            );
        }
        let portrait = drawn(&cards[1]);
        assert!(
            portrait.height > portrait.width,
            "{when}: the picture is taller than wide: {} x {}",
            portrait.width,
            portrait.height
        );
        assert!(
            (portrait.left - portrait.right).abs() <= 1.0 && portrait.left > 1.0,
            "{when}: the free space at both sides is equal: {} and {}",
            portrait.left,
            portrait.right
        );
        (board, std::array::from_fn(|i| cards[i].frame().size.width))
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);

        let model = model();
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        let snapshot = Rc::new(move || model.clone());
        adapter.configure_preferences(
            snapshot(),
            snapshot,
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_| Ok(())),
        );
        adapter.set_work_area_width_for_test(Some(OPEN));
        let window = crate::common::present_invisibly(&adapter, mtm, SectionId::Session);
        let opened = assert_centred("on opening", &window);

        widen(&window);
        let wider = assert_centred("in a wider window", &window);
        assert!(
            wider.0 > opened.0 + 1.0,
            "board must grow: {opened:?}, {wider:?}"
        );
        for (before, after) in opened.1.into_iter().zip(wider.1) {
            assert!(after > before + 1.0, "picture must grow: {before}, {after}");
        }

        let content = window
            .contentView()
            .expect("the window has content")
            .frame();
        // A sidebar can absorb the whole increase. Check that transition too,
        // then exercise both ends of the range to force a change of track.
        let mut widths = vec![opened.1[0]];
        for width in [1000.0, 1120.0, 430.0] {
            window.setContentSize(NSSize::new(width, content.size.height));
            crate::common::settle(&window);
            widths.push(assert_centred(&format!("at {width}"), &window).1[0]);
        }
        assert!(
            widths.iter().any(|width| (width - opened.1[0]).abs() > 1.0),
            "the resize must exercise different solved tracks: {widths:?}"
        );

        adapter.activate_action(SESSION_CHANGED_ACTION);
        assert_centred("after the session changed", &window);
        println!("test areas_portrait_picture ... ok");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
