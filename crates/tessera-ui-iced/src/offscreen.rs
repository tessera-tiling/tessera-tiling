// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in offscreen Preferences capture adapter over the private iced [`Host`]
//! and `tiny-skia` software renderer.

use std::cell::RefCell;
use std::rc::Rc;

use tessera_ui::preferences::offscreen::{
    CapturedNode, ObservedIcon, ObservedIconSource, OffscreenCaptureError, OffscreenCaptureRequest,
    OffscreenCaptureResult, OffscreenPreferencesCapture, validate_request, validate_result,
};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::drawn::DrawnValues;

use crate::preferences::{Host, Services};
use crate::surface_draw::offscreen::{premultiplied_to_straight_rgba, render_frame};
use crate::surface_draw::{Item, TabIcon, Widget};

/// Captures a genuine Preferences page through a private iced host without
/// creating a window, runtime, event loop, or native accessibility adapter.
#[derive(Clone, Copy, Debug, Default)]
pub struct IcedOffscreenCapture;

impl OffscreenPreferencesCapture for IcedOffscreenCapture {
    fn capture(
        &self,
        request: OffscreenCaptureRequest,
    ) -> Result<OffscreenCaptureResult, OffscreenCaptureError> {
        let (phys_w, phys_h, _expected_len) = validate_request(&request)?;
        let viewport = request.viewport;
        let scale = request.scale;
        let dark = request.dark;

        let unexpected: Rc<RefCell<Option<&'static str>>> = Rc::new(RefCell::new(None));
        let sink: Rc<RefCell<Vec<Item>>> = Rc::new(RefCell::new(Vec::new()));
        let sink_out = Rc::clone(&sink);
        let mark = |slot: &Rc<RefCell<Option<&'static str>>>| {
            let slot = Rc::clone(slot);
            move || {
                slot.borrow_mut().get_or_insert("unexpected");
            }
        };
        let services = Services {
            focus: Box::new(|_| {}),
            raise: Box::new(|| {}),
            copy: {
                let slot = Rc::clone(&unexpected);
                Box::new(move |_| {
                    slot.borrow_mut().get_or_insert("clipboard");
                })
            },
            run: {
                let slot = Rc::clone(&unexpected);
                Box::new(move |_| {
                    slot.borrow_mut().get_or_insert("action");
                })
            },
            paint_dialog: {
                let slot = Rc::clone(&unexpected);
                Rc::new(move |shown, _| {
                    if shown.is_some() {
                        slot.borrow_mut().get_or_insert("dialog");
                    }
                })
            },
            after: {
                let slot = Rc::clone(&unexpected);
                Box::new(move |_, _| {
                    slot.borrow_mut().get_or_insert("timer");
                })
            },
            wake: Rc::new(mark(&unexpected)),
        };

        let mut host = Host::new(
            request.session,
            DrawnValues::DEFAULT,
            Box::new(move |items, _, _| *sink_out.borrow_mut() = items),
            Box::new({
                let slot = Rc::clone(&unexpected);
                move || {
                    slot.borrow_mut().get_or_insert("close");
                }
            }),
            services,
        );
        host.set_dark(dark);
        host.resized(viewport.size.width, viewport.size.height);
        for &section in &request.sequence {
            host.open(section);
        }
        host.resized(viewport.size.width, viewport.size.height);

        if let Some(service) = *unexpected.borrow() {
            return Err(OffscreenCaptureError::UnexpectedExternalService { service });
        }

        let items = sink.borrow();
        if items.is_empty() {
            return Err(OffscreenCaptureError::RenderFailed {
                reason: "empty-items",
            });
        }

        let size = (viewport.size.width, viewport.size.height);
        let mut rendered = render_frame(
            &items,
            size,
            dark,
            None,
            scale,
            None,
            std::time::Duration::ZERO,
        );
        premultiplied_to_straight_rgba(&mut rendered.pixels);

        let nodes = items
            .iter()
            .map(|item| {
                let (selected, icon) = match &item.widget {
                    Widget::Tab { icon, open, .. } => {
                        let observed_icon = icon.and_then(|source| {
                            let bounds = rendered.icon_bounds.get(&item.id).copied()?;
                            let source = match source {
                                TabIcon::Glyph(glyph) => ObservedIconSource::Glyph(glyph),
                                TabIcon::Svg(svg) => ObservedIconSource::Svg(svg),
                            };
                            Some(ObservedIcon { source, bounds })
                        });
                        (Some(*open), observed_icon)
                    }
                    _ => (item.semantics.selected, None),
                };
                CapturedNode {
                    id: item.id.clone(),
                    frame: tessera_ui::toolkit::layout::Rect {
                        x: item.frame.0,
                        y: item.frame.1,
                        width: item.frame.2,
                        height: item.frame.3,
                    },
                    role: item.semantics.role,
                    selected,
                    icon,
                }
            })
            .collect();

        let result = OffscreenCaptureResult {
            image: Thumbnail {
                width: phys_w,
                height: phys_h,
                rgba: rendered.pixels,
            },
            nodes,
        };
        validate_result(viewport, scale, &result)?;
        Ok(result)
    }
}

/// The fill and ink an offscreen capture paints a selected navigation row with.
///
/// The painter resolves the neutral selected pair through the stock iced theme
/// (the weak primary as the fill, the base text as the ink). Captures run with
/// no user accent in force, so the stock theme applies with or without high
/// contrast; keep this beside the painter if that changes.
#[must_use]
pub fn selected_nav_paint(dark: bool) -> ([u8; 3], [u8; 3]) {
    let theme = if dark {
        iced::Theme::Dark
    } else {
        iced::Theme::Light
    };
    let palette = theme.extended_palette();
    let bytes = |color: iced::Color| {
        let [red, green, blue, _] = color.into_rgba8();
        [red, green, blue]
    };
    (
        bytes(palette.primary.weak.color),
        bytes(palette.background.base.text),
    )
}

#[cfg(test)]
mod tests;
