// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

#[derive(Clone)]
struct LiveComparison {
    root: Root,
    source: CardComparison,
    drawn: DrawnValues,
    room: u32,
    direction: TextDirection,
    key: String,
    generation: u64,
    started: std::time::Instant,
    frame_ms: u32,
    count: u32,
    reduced: bool,
    timer_running: bool,
}
thread_local! { static LIVE_COMPARISON: RefCell<Option<LiveComparison>> = const { RefCell::new(None) }; }

pub(in super::super) fn forget_comparison(root: Root) {
    LIVE_COMPARISON.with(|slot| {
        if slot.borrow().as_ref().is_some_and(|live| live.root == root) {
            slot.borrow_mut().take();
        }
    });
}
pub(crate) fn forget_comparison_key(key: &str) {
    LIVE_COMPARISON.with(|slot| {
        if slot.borrow().as_ref().is_some_and(|live| live.key == key) {
            slot.borrow_mut().take();
            shim::clear_swap_frames(key);
        }
    });
}

pub(in super::super) fn set_comparison_base(root: Root, drawn: DrawnValues) {
    LIVE_COMPARISON.with(|slot| {
        if let Some(live) = slot.borrow_mut().as_mut().filter(|live| live.root == root) {
            live.drawn = drawn;
        }
    });
}

fn start_comparison_timer(root: Root, generation: u64) {
    let interval = LIVE_COMPARISON.with(|slot| {
        let mut slot = slot.borrow_mut();
        let live = slot.as_mut()?;
        if live.root != root || live.generation != generation || live.timer_running || live.reduced
        {
            return None;
        }
        live.timer_running = true;
        Some(live.frame_ms)
    });
    let Some(interval) = interval else {
        return;
    };
    tessera_ui::Timers::every(
        &super::super::QtTimers,
        Duration::from_millis(u64::from(interval)),
        Box::new(move || {
            let sample = LIVE_COMPARISON.with(|slot| {
                let mut slot = slot.borrow_mut();
                let live = slot
                    .as_mut()
                    .filter(|live| live.root == root && live.generation == generation)?;
                if live.reduced || root.text_of(OBJECT_NAME, "visible").as_deref() != Some("true") {
                    live.timer_running = false;
                    return None;
                }
                let mut clock = tessera_ui::hud::SwapContentTimeline::new(false);
                clock.advance(live.started.elapsed());
                if !clock.needs_frame() {
                    live.timer_running = false;
                }
                Some((
                    clock.frame_index(live.frame_ms).min(live.count),
                    clock.needs_frame(),
                ))
            });
            let Some((index, continuing)) = sample else {
                return false;
            };
            root.set_text(CARD_OBJECT_NAME, "comparisonIndex", &index.to_string());
            continuing
        }),
    );
}

pub(crate) fn refresh_comparison(key: Option<&str>) {
    let current = LIVE_COMPARISON.with(|slot| slot.borrow().clone());
    let Some(mut live) = current.filter(|live| key.is_none_or(|key| key == live.key)) else {
        return;
    };
    if live.root.text_of(OBJECT_NAME, "visible").as_deref() != Some("true") {
        return;
    }
    let scale = read_number(live.root, OBJECT_NAME, "deviceScale")
        .round()
        .max(1.0) as u32;
    let reduced = live.root.text_of(OBJECT_NAME, "lessMotion").as_deref() == Some("true");
    let more = live.root.text_of(OBJECT_NAME, "moreContrast").as_deref() == Some("true");
    let appearance = crate::platform::QtEnvironmentAppearance::new(None, None, reduced, more);
    let drawn = live.drawn.for_notice(&appearance);
    shim::clear_swap_frames(&live.key);
    let Some((next, value)) = prepare_comparison(
        &live.source,
        &drawn,
        live.room,
        scale,
        reduced,
        live.direction,
    ) else {
        forget_comparison(live.root);
        live.root.set_text(OBJECT_NAME, "swapCacheKey", "");
        live.root.invoke("clearSwapPicture");
        return;
    };
    live.frame_ms = value["frameMs"].as_u64().expect("prepared frame duration") as u32;
    live.count = value["count"].as_u64().expect("prepared frame count") as u32;
    live.reduced = reduced;
    let mut clock = tessera_ui::hud::SwapContentTimeline::new(reduced);
    if !reduced {
        clock.advance(live.started.elapsed());
    }
    let index = clock.frame_index(live.frame_ms).min(live.count) as i32;
    if live
        .root
        .invoke_text("refreshSwapPicture", &value.to_string(), index)
    {
        live.root.set_text(OBJECT_NAME, "swapCacheKey", &next);
        live.key = next;
        let generation = live.generation;
        let root = live.root;
        LIVE_COMPARISON.with(|slot| slot.replace(Some(live)));
        if clock.needs_frame() {
            start_comparison_timer(root, generation);
        }
    } else {
        forget_comparison(live.root);
        live.root.set_text(OBJECT_NAME, "swapCacheKey", "");
        live.root.invoke("clearSwapPicture");
        shim::clear_swap_frames(&next);
    }
}

fn prepare_comparison(
    comparison: &CardComparison,
    drawn: &DrawnValues,
    room: u32,
    scale: u32,
    reduced: bool,
    direction: TextDirection,
) -> Option<(String, serde_json::Value)> {
    use std::sync::atomic::{AtomicU64, Ordering};
    use tessera_ui::preview::artwork::{PASS_MS, PreparedSwap};
    static NEXT: AtomicU64 = AtomicU64::new(1);
    let id = NEXT.fetch_add(1, Ordering::Relaxed).to_string();
    let width = tessera_ui::hud::swap_picture_width(room)?;
    let size = (
        width.checked_mul(scale)?,
        ((f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32)
            .checked_mul(scale)?,
    );
    let frames = PreparedSwap::for_hud(
        &comparison.now,
        &comparison.suggested,
        drawn,
        size,
        true,
        reduced,
    )?;
    let count = if reduced {
        0
    } else {
        PASS_MS.div_ceil(frames.frame_ms)
    };
    let mut index = 0usize;
    let frames = frames.map(|frame| {
        let key = format!("{id}/{}/{}", index / 2, index % 2);
        index += 1;
        shim::put_swap_frame(&key, &frame.pixels).then_some(())
    });
    let Some(frames) = frames else {
        shim::clear_swap_frames(&id);
        return None;
    };
    Some((
        id.clone(),
        serde_json::json!({
            "id": id, "count": count, "frameMs": frames.frame_ms,
            "gap": tessera_ui::hud::SWAP_PICTURE_GAP, "arrowWidth": tessera_ui::hud::SWAP_ARROW_WIDTH, "aspect": tessera_ui::hud::SWAP_PICTURE_ASPECT,
            "nowCaption": comparison.now_caption, "suggestedCaption": comparison.suggested_caption,
            "nowName": comparison.now_name, "suggestedName": comparison.suggested_name,
            "nowDescription": comparison.now_description, "suggestedDescription": comparison.suggested_description,
            "arrow": tessera_ui::hud::swap_arrow(direction), "rtl": direction == TextDirection::Rtl,
        }),
    ))
}

/// Shows `content` on a card the core fits: the text wraps in the room [`fit_card`] leaves in
/// the work area, then the card takes the rectangle the core fits around the text Qt laid out
/// and the window is put where that rectangle sits, its room around it. `area` is the work
/// area the composition root handed over ([`HudSurface::place_within`]); without one nothing is
/// shown, as no screen is picked here and the card has no size or place of its own. The badge
/// stands on the leading side of `direction`, and only the card takes the mouse.
pub fn show_card(
    root: Root,
    content: &CardContent,
    drawn: &DrawnValues,
    direction: TextDirection,
    area: Option<Rect>,
    milliseconds: i32,
) {
    let Some(work) = area else {
        if let Some(key) = root
            .text_of(OBJECT_NAME, "swapCacheKey")
            .filter(|key| !key.is_empty())
        {
            shim::clear_swap_frames(&key);
            root.set_text(OBJECT_NAME, "swapCacheKey", "");
        }
        root.invoke("dismiss");
        return;
    };
    let screens = screens(root);
    let thumbnail = !content.frames.is_empty();
    let comparison = content.comparison.as_ref();
    let text_room = if comparison.is_some() {
        tessera_ui::hud::fit_swap_card(&drawn.hud, work, None).text_room
    } else {
        fit_card(&drawn.hud, work, thumbnail, None).text_room
    };
    let (top, bottom, horizontal) = if comparison.is_some() {
        (
            tessera_ui::hud::SWAP_CARD_PADDING_TOP,
            tessera_ui::hud::SWAP_CARD_PADDING_BOTTOM,
            tessera_ui::hud::SWAP_CARD_PADDING_X,
        )
    } else {
        (
            drawn.hud.padding_top,
            drawn.hud.padding_bottom,
            drawn.hud.padding_left,
        )
    };
    set_card_number(root, "paddingTop", f64::from(top));
    set_card_number(root, "paddingBottom", f64::from(bottom));
    set_card_number(root, "paddingLeft", f64::from(horizontal));
    set_card_number(
        root,
        "paddingRight",
        f64::from(if comparison.is_some() {
            horizontal
        } else {
            drawn.hud.padding_right
        }),
    );
    set_card_number(root, "textRoom", f64::from(text_room));
    size_buttons(root, text_room);
    let old_key = root
        .text_of(OBJECT_NAME, "swapCacheKey")
        .unwrap_or_default();
    if !old_key.is_empty() {
        shim::clear_swap_frames(&old_key);
    }
    let mut json: serde_json::Value =
        serde_json::from_str(&content.json()).expect("card content is valid JSON");
    if let Some(comparison) = comparison {
        let scale = read_number(root, OBJECT_NAME, "deviceScale")
            .round()
            .max(1.0) as u32;
        let reduced = root.text_of(OBJECT_NAME, "lessMotion").as_deref() == Some("true");
        if let Some((key, value)) =
            prepare_comparison(comparison, drawn, text_room, scale, reduced, direction)
        {
            root.set_text(OBJECT_NAME, "swapCacheKey", &key);
            LIVE_COMPARISON.with(|slot| {
                slot.replace(Some(LiveComparison {
                    root,
                    source: comparison.clone(),
                    drawn: *drawn,
                    room: text_room,
                    direction,
                    key: key.clone(),
                    generation: key.parse().expect("numeric comparison generation"),
                    started: std::time::Instant::now(),
                    frame_ms: value["frameMs"].as_u64().expect("prepared frame duration") as u32,
                    count: value["count"].as_u64().expect("prepared frame count") as u32,
                    reduced,
                    timer_running: false,
                }))
            });
            json["comparison"] = value;
        } else {
            forget_comparison(root);
            root.set_text(OBJECT_NAME, "swapCacheKey", "");
        }
    } else {
        forget_comparison(root);
        root.set_text(OBJECT_NAME, "swapCacheKey", "");
    }
    root.invoke_text("present", &json.to_string(), milliseconds);
    if let Some(generation) = LIVE_COMPARISON.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|live| live.root == root)
            .map(|live| live.generation)
    }) {
        start_comparison_timer(root, generation);
    }
    let text = measured_text(root, !content.detail.is_empty());
    let line = read_number(root, "message", "firstLineHeight");
    set_card_number(root, "signTop", drawn.hud.sign_top(line));
    // A card the work area cannot hold stays at the size of its wrapped text.
    let fitted = if comparison.is_some() {
        tessera_ui::hud::fit_swap_card(&drawn.hud, work, Some(text.1)).card
    } else {
        fit_card(&drawn.hud, work, thumbnail, Some(text)).card
    };
    let Some(card) = fitted else {
        set_fitted(root, false);
        let side = |property| read_number(root, CARD_OBJECT_NAME, property).ceil() as u32;
        finish_card(root, &drawn.hud, direction, (side("width"), side("height")));
        return;
    };
    // The lines keep the width Qt measured, so the wrap does not move.
    set_fitted(root, true);
    set_card_number(
        root,
        "textRoom",
        f64::from(if comparison.is_some() {
            text_room
        } else {
            text.0
        }),
    );
    set_card_number(root, "fittedWidth", f64::from(card.width()));
    set_card_number(root, "fittedHeight", f64::from(card.height()));
    finish_card(root, &drawn.hud, direction, (card.width(), card.height()));
    let centre = Point::new(
        work.x().saturating_add_unsigned(work.width() / 2),
        work.y().saturating_add_unsigned(work.height() / 2),
    );
    let index = screens
        .iter()
        .position(|screen| screen.contains_point(centre));
    let origin = index.map_or(work, |index| screens[index]);
    let room = i64::from(card_room(&drawn.hud));
    let offset = |card: i32, origin: i32| (i64::from(card) - i64::from(origin) - room).to_string();
    root.set_text(OBJECT_NAME, "screenIndex", &index.unwrap_or(0).to_string());
    root.set_text(OBJECT_NAME, "placeLeft", &offset(card.x(), origin.x()));
    root.set_text(OBJECT_NAME, "placeTop", &offset(card.y(), origin.y()));
}

/// Puts the badge on a card of `size` and leaves the mouse to the card alone.
fn finish_card(root: Root, card: &HudCard, direction: TextDirection, size: (u32, u32)) {
    let badge = Rect::new(0, 0, size.0, size.1).map(|at| badge_json(card, at, direction));
    root.set_text(CARD_OBJECT_NAME, "badge", &badge.unwrap_or_default());
    let room = i32::try_from(card_room(card)).unwrap_or_default();
    if let Some(area) = Rect::new(room, room, size.0, size.1) {
        root.set_input_area(area);
    }
}

pub(in super::super) fn set_card_number(root: Root, property: &str, value: f64) {
    root.set_text(CARD_OBJECT_NAME, property, &value.to_string());
}
