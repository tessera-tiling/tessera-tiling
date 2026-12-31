// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral symbol pictures published to QML, and the pixels of its `tessera-symbol`
//! image provider (`cpp/shim.cpp`).
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use tessera_ui::Design;
use tessera_ui::hud::HudColor;
use tessera_ui::preview::PreviewColor;
use tessera_ui::preview::artwork::{
    ArtworkContext, Playback, SymbolPictureContext, SymbolPictureSource,
};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::names::{Color, ColorScheme, ColorSpec, ThemePalette};
use tessera_ui_tables::qt::QtTable;

static NEXT_KEY: AtomicUsize = AtomicUsize::new(0);
static SOURCES: Mutex<BTreeMap<usize, (String, Weak<Registered>)>> = Mutex::new(BTreeMap::new());

#[derive(Debug)]
struct Registered {
    key: usize,
    identity: String,
    source: SymbolPictureSource,
}

impl Drop for Registered {
    fn drop(&mut self) {
        SOURCES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.key);
    }
}

/// A published symbol: the key of its picture and its logical size.
#[derive(Clone, Debug, serde::Serialize)]
pub struct SymbolArt {
    pub key: usize,
    #[serde(skip)]
    lease: Arc<Registered>,
}

impl PartialEq for SymbolArt {
    fn eq(&self, other: &Self) -> bool {
        self.lease.identity == other.lease.identity
    }
}

/// Publishes the symbol of `node`; `None` without one, or for one the core draws no artwork
/// for (an extension's icon, a regular expression).
pub fn publish(node: &ResolvedNode) -> Option<SymbolArt> {
    node.symbol?;
    let context = SymbolPictureContext {
        artwork: ArtworkContext {
            design: Design::Kde,
            dark: false,
            high_contrast: false,
            rtl: false,
            foreground: PreviewColor(0, 0, 0),
            size: (1.0, 1.0),
            playback: Playback::Still,
        },
        background: PreviewColor(255, 255, 255),
        scale: 1.0,
    };
    node.symbol_picture(context)?;
    let source = SymbolPictureSource::of(node);
    let identity = format!("{source:?}");
    // A live picture keeps its key: a page that did not change must serialize unchanged, or
    // QML rebuilds its delegates and drops the focus and the drag.
    let mut sources = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(lease) = sources
        .values()
        .find(|(known, _)| *known == identity)
        .and_then(|(_, lease)| lease.upgrade())
    {
        return Some(SymbolArt {
            key: lease.key,
            lease,
        });
    }
    #[allow(deprecated)]
    let key = NEXT_KEY
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |key| {
            key.checked_add(1)
        })
        .expect("symbol identifiers exhausted");
    let lease = Arc::new(Registered {
        key,
        identity: identity.clone(),
        source,
    });
    sources.insert(key, (identity, Arc::downgrade(&lease)));
    Some(SymbolArt { key, lease })
}

/// The colours of the Qt theme, as QML lists them (`Role=rrggbb` or `Role=aarrggbb`, comma
/// separated); the core's own for a role it does not list.
struct QmlPalette<'a>(&'a str);

impl QmlPalette<'_> {
    fn listed(&self, role: Color) -> Option<[u8; 4]> {
        let name = format!("{role:?}");
        let hex = self.0.split(',').find_map(|entry| {
            entry
                .split_once('=')
                .filter(|(listed, _)| *listed == name)
                .map(|(_, hex)| hex)
        })?;
        let value = u32::from_str_radix(hex, 16).ok()?;
        let [alpha, red, green, blue] = value.to_be_bytes();
        Some([red, green, blue, if hex.len() == 8 { alpha } else { 255 }])
    }
}

impl ThemePalette for QmlPalette<'_> {
    fn color(&self, role: Color, scheme: ColorScheme) -> HudColor {
        let Some([red, green, blue, alpha]) = self.listed(role) else {
            return ColorSpec::role(role).resolve(scheme.is_dark());
        };
        // A palette role is opaque: a translucent theme colour lies on the window.
        let ground = self
            .listed(Color::WindowBackground)
            .unwrap_or([0, 0, 0, 255]);
        let over = |top: u8, under: u8| {
            let alpha = u16::from(alpha);
            ((u16::from(top) * alpha + u16::from(under) * (255 - alpha) + 127) / 255) as u8
        };
        HudColor {
            red: over(red, ground[0]),
            green: over(green, ground[1]),
            blue: over(blue, ground[2]),
            alpha_percent: 100,
        }
    }
}

/// The pixels of the image `id`: `key/dark/contrast/rtl/scale/palette`, the flags `0` or `1`.
pub fn raster(id: &str) -> Option<Thumbnail> {
    let mut parts = id.split('/');
    let key: usize = parts.next()?.parse().ok()?;
    let mut flag = || parts.next().map(|part| part == "1");
    let (dark, contrast, rtl) = (flag()?, flag()?, flag()?);
    let scale: f64 = parts.next()?.parse().ok()?;
    let palette = QmlPalette(parts.next().unwrap_or_default());
    let measurements = parts
        .next()?
        .split(',')
        .map(str::parse::<f64>)
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let [grid, small, large, icon, body, caption, mono] = measurements.as_slice() else {
        return None;
    };
    let units = [
        ("grid", *grid),
        ("small", *small),
        ("large", *large),
        ("icon", *icon),
        ("body", *body),
        ("caption", *caption),
        ("mono", *mono),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_owned(), value))
    .collect();
    let table = QtTable::from_units(&units);
    let source = SOURCES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)?
        .1
        .upgrade()?;
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    source
        .source
        .picture(&palette, scheme, contrast, Design::Kde, rtl, scale, &table)?
        .raster()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;
    use tessera_ui::toolkit::component::{NodeKind, Symbol, TreeNode};
    use tessera_ui::toolkit::drawn::DrawnValues;
    use tessera_ui::toolkit::factory::Position;
    use tessera_ui::toolkit::id::{NodeId, Surface};
    use tessera_ui::toolkit::layout::Rect;

    #[test]
    fn symbol_is_available_until_its_last_lease_is_dropped() {
        let tree = TreeNode::new(NodeId::root(Surface::Preferences), NodeKind::Button)
            .with_symbol(Symbol::Copy);
        let node = ResolvedNode::of(
            &tree,
            None,
            0,
            Position::Frame(Rect {
                x: 0,
                y: 0,
                width: 16,
                height: 16,
            }),
            &tessera_i18n::Localizer::with_locale("en"),
            Rc::new(DrawnValues::DEFAULT),
        );
        let art = publish(&node).expect("symbol is published");
        assert_eq!(
            publish(&node).map(|again| again.key),
            Some(art.key),
            "an unchanged symbol keeps its key"
        );
        let url = format!("{}/0/0/0/1//18,4,8,16,19,15,18", art.key);
        let larger = format!("{}/0/0/0/1//18,4,8,24,19,15,18", art.key);
        assert_eq!(raster(&url).unwrap().width, 16);
        assert_eq!(raster(&larger).unwrap().width, 24);
        let retained = art.clone();
        drop(art);
        assert!(raster(&url).is_some(), "a live symbol must remain drawable");
        drop(retained);
        assert!(raster(&url).is_none(), "a released symbol must be evicted");
    }

    /// The card is dark in a light Plasma theme too, so its sign is fitted to the card.
    #[test]
    fn more_contrast_leaves_the_sign_of_a_hud_card_its_colour() {
        use tessera_ui::toolkit::component::Level;
        use tessera_ui::toolkit::realize::{Placement, resolve_tree};
        for level in [Level::Warning, Level::Failure] {
            let notice = tessera_ui::hud::HudNotice::told(level, "Not saved");
            let nodes = resolve_tree(
                &tessera_ui::hud::Hud::tree(&notice),
                &DrawnValues::for_design(Design::Kde),
                &tessera_i18n::Localizer::with_locale("en"),
                Placement::Containers,
                false,
            )
            .expect("the HUD tree resolves");
            let sign = nodes
                .iter()
                .find(|node| node.symbol == Some(Symbol::Level(level)))
                .expect("the card has a sign");
            let art = publish(sign).expect("the sign is published");
            let body = |contrast: u8| {
                let palette = "WindowBackground=eff0f1";
                let id = format!("{}/1/{contrast}/0/1/{palette}/18,4,8,16,19,15,18", art.key);
                let raster = raster(&id).expect("the sign is drawn");
                let pixels = raster.rgba.as_chunks::<4>().0;
                pixels
                    .iter()
                    .filter(|pixel| pixel[3] == 255)
                    .max_by_key(|pixel| pixel[..3].iter().map(|c| u32::from(*c)).sum::<u32>())
                    .copied()
                    .expect("the sign has opaque pixels")
            };
            assert_eq!(body(1), body(0), "{level:?}");
        }
    }
}
