// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;

fn encode(image: &tessera_ui::thumbnail::Thumbnail) -> Option<EncodedImage> {
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(
            &mut bytes,
            image.width.try_into().ok()?,
            image.height.try_into().ok()?,
        );
        encoder.set_color(png::ColorType::Rgba);
        encoder
            .write_header()
            .ok()?
            .write_image_data(&image.rgba)
            .ok()?;
    }
    Some(EncodedImage::new(bytes))
}

fn comparison_of(
    parts: &tessera_ui::toolkit::hud::HudComparisonParts<'_>,
    localizer: &Localizer,
    drawn: &DrawnValues,
    room: u32,
    dpi: u32,
) -> Comparison {
    use tessera_ui::EnvironmentAppearance;
    let say = |node: &tessera_ui::toolkit::component::TreeNode| {
        node.text
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let description = |node: &tessera_ui::toolkit::component::TreeNode| {
        node.accessible_name
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let pin = super::probe::pinned();
    let reduced = pin.map_or_else(
        || crate::appearance::WindowsEnvironmentAppearance::default().prefers_reduced_motion(),
        |pin| pin.reduced,
    );
    let width = pin.map_or_else(
        || tessera_ui::hud::swap_picture_width(room).unwrap_or(0),
        |pin| pin.width,
    );
    let height = (f64::from(width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
    let frames = parts
        .now
        .miniature
        .as_ref()
        .zip(parts.suggested.miniature.as_ref())
        .and_then(|(now, suggested)| {
            let width = u32::try_from(scale_dpi(width, dpi)).ok()?;
            let height = u32::try_from(scale_dpi(height, dpi)).ok()?;
            tessera_ui::preview::artwork::PreparedSwap::for_hud(
                now,
                suggested,
                drawn,
                (width, height),
                true,
                reduced,
            )
        })
        .and_then(|frames| frames.map(|frame| encode(&frame.pixels)));
    Comparison {
        _held: frames.is_some().then(super::probe::Held::new),
        frames,
        captions: [say(parts.now_caption), say(parts.suggested_caption)],
        names: [say(parts.now_name), say(parts.suggested_name)],
        descriptions: [description(parts.now), description(parts.suggested)],
        width,
        direction: localizer.text_direction(),
        reduced,
    }
}

/// The card `parts` declare, placed on the monitor that holds `area`. `None` when there is no
/// area (the surface picks no screen of its own) or the core finds the card does not fit.
pub(crate) fn plan_show(
    parts: &HudParts<'_>,
    content: (String, Vec<String>, bool),
    localizer: &Localizer,
    drawn: &DrawnValues,
    contrast: Option<ContrastTheme>,
    area: Option<Rect>,
    timeout: Duration,
) -> Option<HudShow> {
    let (name, buttons, speak) = content;
    let card = drawn.hud;
    let say = |node: &tessera_ui::toolkit::component::TreeNode| {
        node.text
            .as_ref()
            .map(|text| text.resolve(localizer))
            .unwrap_or_default()
    };
    let title = say(parts.title);
    let detail = parts.detail.map(say);
    let stage = pick_stage(area?)?;
    let thumbnail = parts
        .thumbnail
        .and_then(|node| node.miniature.as_ref())
        .and_then(|miniature| {
            miniature_svg(
                miniature,
                drawn,
                picture_scheme(contrast),
                f64::from(card.thumbnail_width),
                f64::from(card.thumbnail_height()),
            )
        });
    let sign = parts.sign().and_then(|level| {
        let picture = sign_picture(parts.title, drawn, localizer, contrast, stage.dpi)?;
        Some((level, encode(&picture)?))
    });
    // Lengths of the text are logical, as its font sizes are.
    let device = |logical: u32| scale_dpi(logical, stage.dpi);
    let room = if parts.comparison.is_some() {
        stage.swap_text_room(&card)
    } else {
        to_logical(
            u32::try_from(stage.text_room(&card, thumbnail.is_some())).unwrap_or(0),
            stage.dpi,
        )
    };
    let comparison = parts
        .comparison
        .as_ref()
        .map(|parts| comparison_of(parts, localizer, drawn, room, stage.dpi));
    let block_in = |text: &str, size: u32, weight: u16, room: u32| {
        text.split('\n').fold((0, 0), |(wide, high), line| {
            let (width, _) = text_size(line, size, weight.into(), room);
            // GDI rounds each line to whole pixels, and WinUI cuts a line that lacks a part of one:
            // the height is read at a larger size and rounded up.
            const FINE: u32 = 8;
            let high_at = room.saturating_mul(FINE);
            let height = text_size(line, size * FINE, weight.into(), high_at)
                .1
                .div_ceil(FINE);
            // WinUI may give a glyph a fraction more than GDI does.
            let width = (width + width / 50 + 2).min(room);
            (wide.max(width), high + height)
        })
    };
    let block = |text: &str, size: u32, weight: u16| block_in(text, size, weight, room);
    let title_weight = card.title_font_weight.css();
    let lead = sign.as_ref().map_or_else(String::new, |_| sign_room(&card));
    let sign = sign.map(|(level, picture)| {
        let line = text_size(&lead, card.title_font_size, title_weight.into(), room).1;
        (level, picture, card.sign_top(f64::from(line)))
    });
    let (title_w, title_h) = block(
        &format!("{lead}{title}"),
        card.title_font_size,
        title_weight,
    );
    let (detail_w, detail_h) = detail.as_deref().map_or((0, 0), |text| {
        block(text, card.detail_font_size, card.detail_font_weight.css())
    });
    let label_weight = HUD_BUTTON.font_weight.css();
    let buttons: Vec<(String, u32)> = buttons
        .into_iter()
        .map(|label| {
            let words = block(&label, HUD_BUTTON.font_size, label_weight).0;
            (label, HUD_BUTTON.width(words, room))
        })
        .collect();
    let button_width = buttons.iter().map(|(_, width)| *width).max().unwrap_or(0);
    let button_height = buttons.len() as u32 * HUD_BUTTON.height;
    let gap = parts.gap.map_or(0, |gap| Win32Translation.spacing(gap));
    let comparison_height = comparison.as_ref().map_or(0, |comparison| {
        if comparison.frames.is_none() {
            return 0;
        }
        let image =
            (f64::from(comparison.width) * tessera_ui::hud::SWAP_PICTURE_ASPECT).round() as u32;
        let caption = comparison
            .captions
            .iter()
            .map(|text| {
                block_in(
                    text,
                    card.detail_font_size,
                    card.detail_font_weight.css(),
                    comparison.width,
                )
                .1
            })
            .max()
            .unwrap_or(0);
        let names = comparison
            .names
            .iter()
            .map(|text| {
                block_in(
                    text,
                    card.title_font_size,
                    card.title_font_weight.css(),
                    comparison.width,
                )
                .1
            })
            .max()
            .unwrap_or(0);
        image + caption + names + gap
    });
    let gaps = gap * (usize::from(detail.is_some()) + buttons.len()) as u32;
    let text_width = if comparison.is_some() {
        room
    } else {
        title_w.max(detail_w).max(button_width)
    };
    let height = title_h + detail_h + button_height + gaps + comparison_height;
    let frame = if comparison.is_some() {
        stage.swap_card(&card, height)?
    } else {
        stage.card(
            &card,
            thumbnail.is_some(),
            (device(text_width), device(height)),
        )?
    };
    let inside = |device: i32| to_logical(device.unsigned_abs(), stage.dpi);
    let size = (
        inside(frame.right - frame.left),
        inside(frame.bottom - frame.top),
    );
    let (top, side, bottom) = card.shadow_room();
    let around = Rect::new(side as i32, top as i32, size.0, size.1).map(|place| Around {
        bounds: (
            frame.left - device(side),
            frame.top - device(top),
            frame.right - frame.left + 2 * device(side),
            frame.bottom - frame.top + device(top) + device(bottom),
        ),
        card: size,
        badge: card.badge(place, localizer.text_direction()),
    });
    Some(HudShow {
        name,
        title,
        detail,
        thumbnail,
        comparison,
        around,
        sign,
        lead,
        gap,
        text_width,
        card,
        contrast,
        buttons,
        speak,
        bounds: (
            frame.left,
            frame.top,
            frame.right - frame.left,
            frame.bottom - frame.top,
        ),
        deadline: Instant::now().checked_add(timeout),
        seq: 0,
        press: Default::default(),
        alpha: Arc::new(std::sync::atomic::AtomicU8::new(u8::MAX)),
    })
}
pub(crate) struct RefreshHandle {
    sender: std::sync::mpsc::Sender<(u64, Rect)>,
    generation: Arc<std::sync::atomic::AtomicU64>,
}

impl RefreshHandle {
    pub(crate) fn place(&self, area: Rect) {
        let revision = self
            .generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel)
            + 1;
        let _ = self.sender.send((revision, area));
    }
}
impl Drop for RefreshHandle {
    fn drop(&mut self) {
        self.generation
            .fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    }
}

pub(crate) struct RefreshSource {
    pub(crate) tree: tessera_ui::toolkit::component::Tree,
    pub(crate) content: (String, Vec<String>, bool),
    pub(crate) localizer: Arc<Localizer>,
    pub(crate) drawn: DrawnValues,
    pub(crate) press: tessera_ui::hud::HudPress,
    pub(crate) alpha: Arc<std::sync::atomic::AtomicU8>,
    pub(crate) seq: u64,
    pub(crate) deadline: Option<Instant>,
}

fn display_state(
    area: Rect,
) -> (
    Option<super::super::stage::Stage>,
    Option<ContrastTheme>,
    tessera_ui::toolkit::names::ColorScheme,
    bool,
    [u8; 3],
) {
    use tessera_ui::EnvironmentAppearance;
    let appearance = crate::appearance::WindowsEnvironmentAppearance::default();
    let scheme = appearance.color_scheme();
    (
        pick_stage(area),
        crate::appearance::contrast_theme(),
        scheme,
        appearance.prefers_reduced_motion(),
        crate::appearance::system_raw_accent(scheme.is_dark()),
    )
}

pub(crate) fn refresh_worker(source: RefreshSource, initial: Rect) -> RefreshHandle {
    let (sender, receiver) = std::sync::mpsc::channel();
    let generation = Arc::new(std::sync::atomic::AtomicU64::new(0));
    let worker_generation = Arc::clone(&generation);
    let initial_state = display_state(initial);
    std::thread::spawn(move || {
        use std::sync::atomic::Ordering;
        use std::sync::mpsc::RecvTimeoutError;
        let mut area = initial;
        let mut state = initial_state;
        let mut revision = 0;
        loop {
            if source
                .deadline
                .is_some_and(|deadline| Instant::now() >= deadline)
            {
                break;
            }
            match receiver.recv_timeout(Duration::from_millis(250)) {
                Ok((next, next_area)) => {
                    revision = next;
                    area = next_area;
                }
                Err(RecvTimeoutError::Disconnected) => break,
                Err(RecvTimeoutError::Timeout) => {
                    let next = display_state(area);
                    if next == state {
                        continue;
                    }
                    let Ok(_) = worker_generation.compare_exchange(
                        revision,
                        revision + 1,
                        Ordering::AcqRel,
                        Ordering::Acquire,
                    ) else {
                        continue;
                    };
                    revision += 1;
                }
            }
            if worker_generation.load(Ordering::Acquire) != revision {
                continue;
            }
            state = display_state(area);
            let Some(parts) = HudParts::of(&source.tree) else {
                break;
            };
            let appearance = crate::appearance::WindowsEnvironmentAppearance::default();
            let timeout = source.deadline.map_or(Duration::MAX, |deadline| {
                deadline.saturating_duration_since(Instant::now())
            });
            let Some(mut card) = plan_show(
                &parts,
                source.content.clone(),
                &source.localizer,
                &source.drawn.for_notice(&appearance),
                crate::appearance::contrast_theme(),
                Some(area),
                timeout,
            ) else {
                continue;
            };
            card.seq = source.seq;
            card.deadline = source.deadline;
            card.press = source.press.clone();
            card.alpha = Arc::clone(&source.alpha);
            crate::shell::refresh_hud(card, Arc::clone(&worker_generation), revision);
        }
    });
    RefreshHandle { sender, generation }
}
