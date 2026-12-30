// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use tessera_ui::preview::artwork::SymbolPictureContext;
use tessera_ui::toolkit::factory::ResolvedNode;
use tessera_ui::toolkit::names::{ColorSpec, ThemePalette};

pub(super) struct Palette(pub(super) Option<tessera_ui_tables::windows::ContrastTheme>);
impl ThemePalette for Palette {
    fn color(&self, role: Role, scheme: ColorScheme) -> tessera_ui::hud::HudColor {
        let dark = scheme.is_dark();
        let value = match role {
            Role::WindowBackground
            | Role::Field
            | Role::Card
            | Role::Sidebar
            | Role::Inset
            | Role::Selection
            | Role::Surface
            | Role::Hover
            | Role::Overlay
            | Role::ToastFill
            | Role::ToastErrorFill
            | Role::ToastOsdFill => self.0.map_or_else(
                || Win32Translation::role(role, dark),
                |contrast| contrast.fill(ColorSpec::role(role)),
            ),
            _ => {
                let color = ink_with(ColorSpec::role(role), dark, self.0.as_ref());
                u32::from_le_bytes([color.r, color.g, color.b, 0])
            }
        };
        let [red, green, blue, _] = value.to_le_bytes();
        tessera_ui::hud::HudColor {
            red,
            green,
            blue,
            alpha_percent: 100,
        }
    }
}

pub(crate) fn symbol_data(
    node: &ResolvedNode,
    localizer: &Localizer,
) -> Option<(EncodedImage, (f64, f64))> {
    let contrast = crate::platform::theme::contrast();
    let scheme = if contrast.map_or_else(is_dark, |theme| theme.is_dark()) {
        ColorScheme::Dark
    } else {
        ColorScheme::Light
    };
    let secondary = node.id.surface() == tessera_ui::toolkit::id::Surface::Secondary;
    // SAFETY: the window handle is live; both calls only query DPI.
    let dpi = crate::platform::window::surface_window(secondary)
        .map_or_else(
            || unsafe { windows::Win32::UI::HiDpi::GetDpiForSystem() },
            |window| unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(window) },
        )
        .max(96);
    let context = SymbolPictureContext::of(
        node,
        &Palette(contrast),
        scheme,
        contrast.is_some(),
        Design::Windows,
        localizer.text_direction() == tessera_i18n::TextDirection::Rtl,
        f64::from(dpi) / 96.0,
        &WinUiTranslation::default(),
    );
    let size = context.artwork.size;
    let raster = node.symbol_picture(context)?.raster()?;
    Some((
        EncodedImage::new(crate::preferences::svg::thumbnail_png(&raster)?),
        size,
    ))
}

pub(crate) fn symbol_image(node: &ResolvedNode, localizer: &Localizer) -> Option<Image> {
    let (data, (width, height)) = symbol_data(node, localizer)?;
    Some(
        Image::new()
            .source_data(data)
            .width(width)
            .height(height)
            .stretch(Stretch::Uniform)
            .automation_raw(true),
    )
}
