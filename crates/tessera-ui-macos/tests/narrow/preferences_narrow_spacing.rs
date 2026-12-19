// SPDX-License-Identifier: GPL-3.0-or-later
//! The Spacing page breaks for the width.
//!
//! The preferences window on a work area at or under `COMPACT_WIDTH`, measured on the live
//! AppKit views. No Mac offers such a
//! screen, so the adapter is told a narrower work area (`set_work_area_width_for_test`).
//!
//! `harness = false`: the pages are `NSView`s that only exist on the process main thread. The
//! window is made transparent and click-through before the run loop can draw it. Needs a macOS
//! session with a window server. Each case builds its own adapter; a name on the command line
//! runs only the cases it matches.
#![allow(unsafe_code)]

#[cfg(target_os = "macos")]
mod native {

    use crate::narrow_form::*;

    use std::rc::Rc;

    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_app_kit::{NSAccessibility, NSTextField, NSView, NSWindow};
    use objc2_foundation::NSNumber;

    use tessera_i18n::Localizer;
    use tessera_ui::preferences::edit::ControlId;
    use tessera_ui::preferences::navigation::SectionId;
    use tessera_ui::preferences::pages::settings_state::SettingsState;
    use tessera_ui::toolkit::component::{NodeKind, NodeState};
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::view_model::{PreferencesDraft, UiModel};

    use tessera_ui_macos::AppKitRuntimeAdapter;
    use tessera_ui_macos::profile::AppKitProfile;

    /// What the core declares for the page `model()` builds: the picture of the spacing (its
    /// name, its aspect, height over width, and the width it never passes) and the range of
    /// every number, by the key of its row.
    struct Declared {
        picture: String,
        aspect: f64,
        cap: f64,
        ranges: Vec<(String, u32, u32)>,
    }

    fn declared() -> Declared {
        let localizer = Rc::new(Localizer::with_locale("en"));
        let state = SettingsState::<AppKitProfile>::new(
            NodeId::root(Surface::Preferences)
                .child("window")
                .child("content"),
            SectionId::Spacing,
            Rc::clone(&localizer),
            Box::new(|| {
                let model = model();
                let mut ui = UiModel::for_locale(model.locale);
                ui.preferences = model;
                PreferencesDraft::from_model(ui)
            }),
        )
        .expect("the Spacing page builds");
        let picture = state
            .tree()
            .nodes()
            .find(|node| node.kind == NodeKind::Preview)
            .expect("the page has a picture");
        let frame = picture
            .preview
            .as_ref()
            .expect("the core frames the picture");
        let ranges = state
            .tree()
            .nodes()
            .filter_map(|node| match &node.state {
                NodeState::Number(number) if node.kind == NodeKind::Number => {
                    Some((node.id.key("row")?.to_owned(), number.low, number.high))
                }
                _ => None,
            })
            .collect();
        Declared {
            picture: picture
                .accessible_name
                .as_ref()
                .expect("the core names the picture")
                .resolve(&localizer),
            aspect: frame.aspect,
            cap: frame.cap_width.expect("the core caps the picture"),
            ranges,
        }
    }

    /// The shown view of `window` the accessibility tree knows as `id`.
    fn shown(window: &NSWindow, id: &str) -> Option<Retained<NSView>> {
        found(window, "NSView").into_iter().find(|view| {
            !view.isHiddenOrHasHiddenAncestor()
                && view
                    .accessibilityIdentifier()
                    .is_some_and(|name| name.to_string() == id)
        })
    }

    /// The sides as the core declares them: two pairs, top with right and bottom with left. A
    /// pair keeps its two boxes on one line as equal parts of its width, and the compact form
    /// puts the pairs one over the other, each as wide as the other. Each side is its box
    /// alone: the box carries the side's own identifier, has no knob beside it and tells the
    /// accessibility tree the range the core declares (`ranges`).
    fn sides_broken(window: &NSWindow, ranges: &[(String, u32, u32)]) -> Vec<String> {
        let mut broken = Vec::new();
        let sides = [
            ControlId::PaddingTop,
            ControlId::PaddingRight,
            ControlId::PaddingBottom,
            ControlId::PaddingLeft,
        ]
        .map(|side| side.id());
        let mut boxes = Vec::new();
        for side in sides {
            let Some(view) = shown(window, side) else {
                continue;
            };
            let field = view.downcast_ref::<NSTextField>();
            if !field.is_some_and(|field| field.isEditable()) {
                broken.push(format!("{side} is not a box"));
            }
            let bound = |value: Option<Retained<AnyObject>>| {
                value
                    .and_then(|value| value.downcast::<NSNumber>().ok())
                    .map(|value| value.as_u32())
            };
            let shown = field.map(|field| {
                (
                    bound(field.accessibilityMinValue()),
                    bound(field.accessibilityMaxValue()),
                )
            });
            let range = ranges
                .iter()
                .find(|(key, ..)| key == side)
                .map(|(_, low, high)| (Some(*low), Some(*high)));
            if range.is_none() || shown != range {
                broken.push(format!(
                    "{side} tells the range {shown:?}, the core declares {range:?}"
                ));
            }
            let mut knobs = Vec::new();
            if let Some(outer) = superview(&view) {
                all_of_class(&outer, "NSSlider", &mut knobs);
            }
            if !knobs.is_empty() {
                broken.push(format!("{side} shows a knob beside its box"));
            }
            boxes.push(rect(&view));
        }
        let [top, right, bottom, left] = boxes[..] else {
            broken.push(format!("{} of the four side boxes show", boxes.len()));
            return broken;
        };
        for (name, first, second) in [
            ("top and right", top, right),
            ("bottom and left", bottom, left),
        ] {
            if (first.origin.y - second.origin.y).abs() > 1.0
                || second.origin.x < first.origin.x + first.size.width
            {
                broken.push(format!("{name} are not side by side on one line"));
            }
            if (first.size.width - second.size.width).abs() > 1.0 {
                broken.push(format!(
                    "{name} are {:.0} and {:.0} pt wide, not equal parts",
                    first.size.width, second.size.width
                ));
            }
        }
        // The window's origin is at the bottom: the first pair stands higher.
        if top.origin.y - bottom.origin.y < 10.0 {
            broken.push("the pairs are not one over the other".to_owned());
        }
        if (top.origin.x - bottom.origin.x).abs() > 1.0
            || (right.origin.x + right.size.width - left.origin.x - left.size.width).abs() > 1.0
        {
            broken.push("the two lines of sides are not as wide as each other".to_owned());
        }
        broken
    }

    /// The picture of the spacing keeps the aspect the core declares and is never wider than
    /// the cap the node declares, in the compact form and in the wide one, which draws it at
    /// the cap. "Distance on each side" is two lines of two boxes.
    fn the_appearance_page_breaks_for_the_width(adapter: &AppKitRuntimeAdapter) -> Vec<String> {
        let Declared {
            picture: label,
            aspect,
            cap,
            ranges,
        } = declared();
        let picture_of = |window: &NSWindow| {
            found(window, "NSImageView").into_iter().find(|view| {
                !view.isHiddenOrHasHiddenAncestor()
                    && view
                        .accessibilityLabel()
                        .is_some_and(|name| name.to_string() == label)
            })
        };
        let mut broken = Vec::new();
        let window = open(adapter, COMPACT, SectionId::Spacing);
        match picture_of(&window) {
            None => broken.push("no preview picture".to_owned()),
            Some(picture) => {
                let picture = rect(&picture);
                if picture.size.width > cap + 1.0
                    || (picture.size.height / picture.size.width - aspect).abs() > 0.01
                {
                    broken.push(format!(
                        "the preview picture is {:.0} x {:.0} pt",
                        picture.size.width, picture.size.height
                    ));
                }
            }
        }
        broken.extend(sides_broken(&window, &ranges));
        close(&window);
        // The wide form draws it at the cap.
        let window = open(
            adapter,
            tessera_ui::toolkit::layout::WindowSpec::PREFERENCES.width(),
            SectionId::Spacing,
        );
        match picture_of(&window) {
            None => broken.push("no preview in the wide form".to_owned()),
            Some(picture) if (rect(&picture).size.width - cap).abs() > 1.0 => {
                broken.push(format!(
                    "the wide preview is {:.0} pt, not {cap:.0}",
                    rect(&picture).size.width
                ));
            }
            Some(_) => {}
        }
        close(&window);
        broken
    }

    pub fn main() {
        let cases: [Case; 1] = [(
            "the_appearance_page_breaks_for_the_width",
            the_appearance_page_breaks_for_the_width,
        )];
        run(&cases);
    }
}

#[cfg(target_os = "macos")]
pub fn run() {
    native::main();
}
