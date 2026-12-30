// SPDX-License-Identifier: GPL-3.0-or-later
//! The spacing picture of the Spacing page draws the windows where the shared model puts
//! them (`tessera_ui::preview::spacing_rects`), the same as the GTK and Windows pictures.
//!
//! `harness = false`: the page is `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it and closed at
//! the end. Needs a macOS session with a window server.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {
    use crate::common::run_case;
    use crate::common::spin_for;
    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::{MainThreadMarker, Message};
    use objc2_app_kit::{
        NSAccessibility, NSApplication, NSApplicationActivationPolicy, NSView, NSWindow,
    };

    use tessera_core::layout::{LayoutId, LayoutOptions};
    use tessera_i18n::Localizer;
    use tessera_ui::PreferencesHost;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::settings_state::SettingsState;
    use tessera_ui::preferences::{OpenWindows, PreferencesChange, PreferencesModel};
    use tessera_ui::preview::{SpacingStyle, spacing_rects, spacing_windows};
    use tessera_ui::toolkit::component::NodeKind;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};
    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::profile::AppKitProfile;

    /// The canvas the picture draws on, in logical units.
    const WIDTH: f64 = 160.0;
    const HEIGHT: f64 = 100.0;

    /// The picture named `label`: the pages of the window are all built, and the Layouts page
    /// has a picture of its own.
    fn preview_view(view: &NSView, label: &str) -> Option<Retained<NSView>> {
        if view.downcast_ref::<objc2_app_kit::NSImageView>().is_some()
            && view
                .accessibilityLabel()
                .is_some_and(|name| name.to_string() == label)
        {
            return Some(view.retain());
        }
        view.subviews()
            .iter()
            .find_map(|child| preview_view(&child, label))
    }

    /// The drawn picture: its pixels, top row first, and its size in pixels. The bitmap of a
    /// view comes out opaque, so a window is told from the ground by its fill: the accent of the
    /// main window, the plain one of the others.
    struct Drawn {
        pixels: Vec<[u8; 3]>,
        fills: [[u8; 3]; 2],
        width: usize,
        height: usize,
        /// The picture in points: the screen it stands on takes an inset and a bar of it.
        points: (f64, f64),
    }

    fn draw(view: &NSView) -> Drawn {
        let bounds = view.bounds();
        let bitmap = view
            .bitmapImageRepForCachingDisplayInRect(bounds)
            .expect("a bitmap for the view");
        view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
        let (width, height) = (bitmap.pixelsWide() as usize, bitmap.pixelsHigh() as usize);
        let per_row = bitmap.bytesPerRow() as usize;
        let per_pixel = bitmap.bitsPerPixel() as usize / 8;
        assert_eq!(per_pixel, 4, "an RGBA bitmap");
        // SAFETY: `bitmapData` points at `bytesPerRow * pixelsHigh` bytes owned by `bitmap`,
        // alive for this borrow.
        let data = unsafe { std::slice::from_raw_parts(bitmap.bitmapData(), per_row * height) };
        let pixels = (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .map(|(x, y)| {
                let at = y * per_row + x * per_pixel;
                [data[at], data[at + 1], data[at + 2]]
            })
            .collect();
        Drawn {
            fills: [[0; 3]; 2],
            pixels,
            width,
            height,
            points: (bounds.size.width, bounds.size.height),
        }
    }

    impl Drawn {
        /// Pixels per logical unit, and where the canvas starts: the picture is a screen (an
        /// inset and a bar above) whose inner rect `spacing_thumbnail` sizes from the picture,
        /// with the 160 x 100 canvas scaled to fit and centred in it (`draw`), which
        /// letterboxes it.
        fn frame(&self) -> (f64, f64, f64) {
            let screen = tessera_ui::toolkit::drawn::DrawnValues::DEFAULT.screen;
            let per_point = self.width as f64 / self.points.0;
            // The picture is the view: the inset off each side, and the inset, bar and gap off
            // the top (`spacing_thumbnail`).
            let top = screen.padding + screen.bar + screen.bar_gap;
            let inner_width = (self.points.0 - 2.0 * screen.padding).max(0.0);
            let inner_height = (self.points.1 - top - screen.padding).max(0.0);
            let scale = per_point * (inner_width / WIDTH).min(inner_height / HEIGHT);
            // `draw` centres the canvas in what the inset leaves: the same term, in pixels.
            let left = per_point * screen.padding + (per_point * inner_width - WIDTH * scale) / 2.0;
            let top = per_point * top + (per_point * inner_height - HEIGHT * scale) / 2.0;
            (scale, left, top)
        }

        fn drawn(&self, x: usize, y: usize, background: [u8; 3]) -> bool {
            self.pixels[y * self.width + x]
                .iter()
                .zip(background)
                .map(|(a, b)| u32::from(a.abs_diff(b)))
                .sum::<u32>()
                > 36
        }

        /// The runs of drawn pixels along the row `y` (logical), as `[start, end)` in logical
        /// units.
        fn row_runs(&self, y: f64) -> Vec<(f64, f64)> {
            let (scale, left, top) = self.frame();
            let row = (top + y * scale) as usize;
            windows(
                runs((0..self.width).map(|x| {
                    x as f64 >= left
                        && (x as f64) < left + WIDTH * scale
                        && self.drawn(
                            x,
                            row,
                            self.pixels[row * self.width + (left + WIDTH * scale / 2.0) as usize],
                        )
                }))
                .into_iter()
                .map(|(a, b)| ((a as f64 - left) / scale, (b as f64 - left) / scale))
                .collect(),
            )
        }

        /// The runs of drawn pixels along the column `x` (logical).
        fn column_runs(&self, x: f64) -> Vec<(f64, f64)> {
            let (scale, left, top) = self.frame();
            let column = (left + x * scale) as usize;
            windows(
                runs((0..self.height).map(|y| {
                    y as f64 >= top
                        && (y as f64) < top + HEIGHT * scale
                        && self.drawn(column, y, self.pixels[(top as usize) * self.width + column])
                }))
                .into_iter()
                .map(|(a, b)| ((a as f64 - top) / scale, (b as f64 - top) / scale))
                .collect(),
            )
        }
    }

    /// The windows in `runs`: the title bar line splits a window in two runs, and a sliver of
    /// antialiased stroke that matches a fill is no window.
    fn windows(runs: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
        let mut merged: Vec<(f64, f64)> = Vec::new();
        for run in runs {
            match merged.last_mut() {
                Some(last) if run.0 - last.1 < 1.5 => last.1 = run.1,
                _ => merged.push(run),
            }
        }
        merged.retain(|(from, to)| to - from > 2.0);
        merged
    }

    /// The `[start, end)` index ranges where `on` holds.
    fn runs(on: impl Iterator<Item = bool>) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        let mut start = None;
        let mut len = 0;
        for (index, on) in on.enumerate() {
            len = index + 1;
            match (on, start) {
                (true, None) => start = Some(index),
                (false, Some(from)) => {
                    found.push((from, index));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(from) = start {
            found.push((from, len));
        }
        found
    }

    fn assert_runs(what: &str, found: &[(f64, f64)], expected: &[(f64, f64)]) {
        // The stroke is centred on the edge and the pixels round: half a unit of slack.
        const SLACK: f64 = 0.8;
        assert_eq!(
            found.len(),
            expected.len(),
            "{what}: drawn {found:?}, expected {expected:?}"
        );
        for (found, expected) in found.iter().zip(expected) {
            assert!(
                (found.0 - expected.0).abs() <= SLACK + f64::EPSILON * 128.0
                    && (found.1 - expected.1).abs() <= SLACK + f64::EPSILON * 128.0,
                "{what}: drawn {found:?}, expected {expected:?}"
            );
        }
    }

    fn model() -> PreferencesModel {
        let mut model = crate::common::mac_model(&Localizer::with_locale("en"));
        model.selected_layout = LayoutId::Tall;
        model.main_pane_count = 1;
        model.main_pane_ratio_percent = 50;
        model.general.window_margins = true;
        model.general.window_margin_size = 16;
        model.general.screen_padding = tessera_ui::preferences::Margins {
            top: 8,
            right: 8,
            bottom: 8,
            left: 8,
        };
        model
    }

    fn open(adapter: &AppKitRuntimeAdapter, mtm: MainThreadMarker) -> Retained<NSWindow> {
        let window = crate::common::present_invisibly(adapter, mtm, SectionId::Spacing);
        spin_for(0.3);
        window
    }

    /// The name the core gives the picture of the spacing on the Spacing page of `model`, in
    /// English.
    fn declared_picture_name(model: PreferencesModel) -> String {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let state = SettingsState::<AppKitProfile>::new(
            NodeId::root(Surface::Preferences)
                .child("window")
                .child("content"),
            SectionId::Spacing,
            Rc::clone(&localizer),
            Box::new(move || {
                let mut ui = UiModel::for_locale(model.locale);
                ui.preferences = model.clone();
                PreferencesDraft::from_model(ui)
            }),
        )
        .expect("the Spacing page builds");
        state
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::Preview)
            .and_then(|node| node.accessible_name.as_ref())
            .expect("the core names the picture")
            .resolve(&localizer)
    }

    /// The Spacing page of a window built from `model`, and its picture drawn.
    fn open_picture(model: PreferencesModel, mtm: MainThreadMarker) -> (Retained<NSWindow>, Drawn) {
        let label = declared_picture_name(model.clone());
        let provided = model.clone();
        let adapter = AppKitRuntimeAdapter::new();
        crate::common::grant(&adapter);
        adapter.configure_preferences(
            model,
            Rc::new(move || provided.clone()),
            Rc::new(|| OpenWindows::Listed(Vec::new())),
            None,
            Rc::new(|_: PreferencesChange| Ok(())),
        );
        let window = open(&adapter, mtm);
        let content = window.contentView().expect("the window has content");
        let view = preview_view(&content, &label).expect("the Spacing page has a picture");
        crate::common::wait_until("the Spacing picture was not painted", || {
            crate::common::painted(&view)
        });
        let drawn = draw(&view);
        (window, drawn)
    }

    /// The three windows stand where `spacing_rects` puts them: the large one on the left and
    /// two stacked on the right, `gap` apart and `padding` from the canvas edge.
    fn the_picture_draws_the_shared_spacing_rects(mtm: MainThreadMarker) {
        let model = model();
        let general = &model.general;
        let [main, top, bottom] =
            spacing_rects(Some(general.window_margin_size), general.screen_padding);
        let (window, mut drawn) = open_picture(model.clone(), mtm);

        // Read the two fills where the model puts the centre of the main and the top window.
        let (scale, left, up) = drawn.frame();
        let at = |rect: &tessera_ui::preview::PreviewRect| {
            let column = (left + (rect.x + rect.width / 2.0) * scale) as usize;
            let row = (up + (rect.y + rect.height / 2.0) * scale) as usize;
            drawn.pixels[row * drawn.width + column]
        };
        drawn.fills = [at(&main), at(&top)];
        assert_ne!(drawn.fills[0], drawn.fills[1], "the main window is filled");

        let x = |rect: &tessera_ui::preview::PreviewRect| (rect.x, rect.x + rect.width);
        let y = |rect: &tessera_ui::preview::PreviewRect| (rect.y, rect.y + rect.height);
        let middle = |(from, to): (f64, f64)| (from + to) / 2.0;
        // Through the middle of each window, across and down.
        assert_runs(
            "row through the top right window",
            &drawn.row_runs(middle(y(&top))),
            &[x(&main), x(&top)],
        );
        assert_runs(
            "row through the bottom right window",
            &drawn.row_runs(middle(y(&bottom))),
            &[x(&main), x(&bottom)],
        );
        assert_runs(
            "column through the main window",
            &drawn.column_runs(middle(x(&main))),
            &[y(&main)],
        );
        assert_runs(
            "column through the right windows",
            &drawn.column_runs(middle(x(&top))),
            &[y(&top), y(&bottom)],
        );
        window.close();
    }

    /// The windows that take the accent are the ones the shared model marks: the main panes of
    /// a layout with panes (here two of them), the last window of one without.
    fn the_picture_fills_the_accent_windows_of_the_shared_model(mtm: MainThreadMarker) {
        for (layout, main_panes) in [(LayoutId::Tall, 2), (LayoutId::Bsp, 1)] {
            let mut model = model();
            model.selected_layout = layout;
            model.main_pane_count = main_panes;
            let options = LayoutOptions {
                main_pane_count: main_panes as usize,
                main_pane_ratio: 0.5,
                ..LayoutOptions::default()
            };
            let style = SpacingStyle::uniform(Some(16), 8);
            let windows =
                spacing_windows(layout, 3, &options, style).expect("three windows of the layout");
            let (window, drawn) = open_picture(model, mtm);
            let (scale, left, up) = drawn.frame();
            let centres: Vec<[u8; 3]> = windows
                .iter()
                .map(|window| {
                    let rect = window.rect;
                    let column = (left + (rect.x + rect.width / 2.0) * scale) as usize;
                    let row = (up + (rect.y + rect.height / 2.0) * scale) as usize;
                    drawn.pixels[row * drawn.width + column]
                })
                .collect();
            let same = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 3);
            assert!(
                windows.iter().any(|w| w.accent) && windows.iter().any(|w| !w.accent),
                "{layout:?}: the model marks some windows and not others"
            );
            for (i, a) in windows.iter().enumerate() {
                for (j, b) in windows.iter().enumerate().skip(i + 1) {
                    assert_eq!(
                        same(centres[i], centres[j]),
                        a.accent == b.accent,
                        "{layout:?}: windows {i} (accent {}) and {j} (accent {}) drawn {:?} and {:?}",
                        a.accent,
                        b.accent,
                        centres[i],
                        centres[j]
                    );
                }
            }
            window.close();
        }
    }

    /// `.lv` (`margin: 0 auto`): the picture stands in the middle of the page column,
    /// the same room on both sides.
    fn the_picture_is_centred_in_the_column(mtm: MainThreadMarker) {
        let model = model();
        let (window, _) = open_picture(model.clone(), mtm);
        let content = window.contentView().expect("the window has content");
        let view = preview_view(&content, &declared_picture_name(model))
            .expect("the Spacing page has a picture");
        let document = view
            .enclosingScrollView()
            .and_then(|scroll| scroll.documentView())
            .expect("the page scrolls");
        let at = document.convertRect_fromView(view.bounds(), Some(&view));
        let left = at.origin.x;
        let right = document.bounds().size.width - at.origin.x - at.size.width;
        assert!(
            (left - right).abs() <= 2.0,
            "{left} pt on the left of the picture, {right} pt on the right"
        );
        assert!(left > 2.0, "the picture is narrower than its column");
        window.close();
    }

    pub fn main() {
        let mtm = MainThreadMarker::new().expect("runner must own the main thread");
        NSApplication::sharedApplication(mtm)
            .setActivationPolicy(NSApplicationActivationPolicy::Accessory);
        type Case = (&'static str, Box<dyn Fn()>);
        let tests: Vec<Case> = vec![
            (
                "the_picture_draws_the_shared_spacing_rects",
                Box::new(move || the_picture_draws_the_shared_spacing_rects(mtm)),
            ),
            (
                "the_picture_fills_the_accent_windows_of_the_shared_model",
                Box::new(move || the_picture_fills_the_accent_windows_of_the_shared_model(mtm)),
            ),
            (
                "the_picture_is_centred_in_the_column",
                Box::new(move || the_picture_is_centred_in_the_column(mtm)),
            ),
        ];
        let mut failed = Vec::new();
        for (name, run) in &tests {
            if !run_case(mtm, name, run) {
                failed.push(*name);
            }
        }
        assert!(failed.is_empty(), "failed tests: {failed:?}");
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
