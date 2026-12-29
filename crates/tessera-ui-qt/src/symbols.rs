// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral symbol pictures published to QML, and the pixels of its `tessera-symbol`
//! image provider (`cpp/shim.cpp`).
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use tessera_ui::Design;
use tessera_ui::hud::HudColor;
use tessera_ui::preview::artwork::{SymbolPictureContext, SymbolPictureSource};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::names::{
    Color, ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette,
};
use tessera_ui_tables::qt::QtTable;

static NEXT_KEY: AtomicUsize = AtomicUsize::new(0);
static SOURCES: Mutex<BTreeMap<usize, Weak<Registered>>> = Mutex::new(BTreeMap::new());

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
    pub width: f64,
    pub height: f64,
    #[serde(skip)]
    lease: Arc<Registered>,
}

impl PartialEq for SymbolArt {
    fn eq(&self, other: &Self) -> bool {
        self.lease.identity == other.lease.identity
            && self.width == other.width
            && self.height == other.height
    }
}

/// Publishes the symbol of `node`; `None` without one, or for one the core draws no artwork
/// for (an extension's icon, a regular expression).
pub fn publish(node: &ResolvedNode) -> Option<SymbolArt> {
    node.symbol?;
    // shortcut: the reference Kirigami units size the symbol, pass the live units when a theme
    // changes its small icon size.
    let context = SymbolPictureContext::of(
        node,
        &DefaultThemePalette,
        ColorScheme::Light,
        false,
        Design::Kde,
        false,
        1.0,
        &QtTable::REFERENCE,
    );
    node.symbol_picture(context)?;
    let (width, height) = context.artwork.size;
    let source = SymbolPictureSource::of(node);
    let identity = format!("{source:?}");
    let key = NEXT_KEY
        .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |key| {
            key.checked_add(1)
        })
        .expect("symbol identifiers exhausted");
    let lease = Arc::new(Registered {
        key,
        identity,
        source,
    });
    SOURCES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(key, Arc::downgrade(&lease));
    Some(SymbolArt {
        key,
        width,
        height,
        lease,
    })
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
    let source = SOURCES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .get(&key)?
        .upgrade()?;
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    source
        .source
        .picture(
            &palette,
            scheme,
            contrast,
            Design::Kde,
            rtl,
            scale,
            &QtTable::REFERENCE,
        )?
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
        let url = format!("{}/0/0/0/1/", art.key);
        let retained = art.clone();
        drop(art);
        assert!(raster(&url).is_some(), "a live symbol must remain drawable");
        drop(retained);
        assert!(raster(&url).is_none(), "a released symbol must be evicted");
    }
}
