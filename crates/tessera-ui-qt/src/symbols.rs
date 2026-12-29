// SPDX-License-Identifier: GPL-3.0-or-later
//! The neutral symbol pictures published to QML, and the pixels of its `tessera-symbol`
//! image provider (`cpp/shim.cpp`).
use std::sync::{Mutex, PoisonError};

use tessera_ui::Design;
use tessera_ui::hud::HudColor;
use tessera_ui::preview::artwork::{SymbolPictureContext, SymbolPictureSource};
use tessera_ui::thumbnail::Thumbnail;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::names::{
    Color, ColorScheme, ColorSpec, DefaultThemePalette, ThemePalette,
};
use tessera_ui_tables::qt::QtTable;

static SOURCES: Mutex<Vec<(String, SymbolPictureSource)>> = Mutex::new(Vec::new());

/// A published symbol: the key of its picture and its logical size.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
pub struct SymbolArt {
    pub key: usize,
    pub width: f64,
    pub height: f64,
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
    let mut sources = SOURCES.lock().unwrap_or_else(PoisonError::into_inner);
    let key = sources
        .iter()
        .position(|(known, _)| *known == identity)
        .unwrap_or_else(|| {
            sources.push((identity, source));
            sources.len() - 1
        });
    Some(SymbolArt { key, width, height })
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
        .get(key)?
        .1
        .clone();
    let scheme = if dark {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    source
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
