// SPDX-License-Identifier: GPL-3.0-or-later
//! Measures the desktop style's button content and applies the neutral padding rule.
#![allow(unsafe_code)]

use cxx_qt_lib::{QString, QVariant};
use tessera_ui::toolkit::layout::padded_button_size;
use tessera_ui_tables::qt::QtTable;

#[derive(Default)]
pub struct ButtonGeometryRust {}

#[cxx_qt::bridge]
mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("button_geometry.h");
        #[namespace = "tessera_qt"]
        fn button_icon_present(property: &QVariant) -> bool;
    }

    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_singleton]
        type ButtonGeometry = super::ButtonGeometryRust;

        #[qinvokable]
        #[cxx_name = "contentWidth"]
        fn content_width(
            self: &ButtonGeometry,
            caption: f64,
            icon: &QVariant,
            icon_width: f64,
        ) -> f64;
        #[qinvokable]
        fn resolve(
            self: &ButtonGeometry,
            intrinsic: f64,
            content: f64,
            padding: u32,
            border: u32,
            captioned: bool,
        ) -> QString;
    }
}

impl qobject::ButtonGeometry {
    fn content_width(&self, caption: f64, icon: &QVariant, icon_width: f64) -> f64 {
        caption.round()
            + if qobject::button_icon_present(icon) {
                icon_width + QtTable::NATIVE_BUTTON_ICON_GAP
            } else {
                0.0
            }
    }

    fn resolve(
        &self,
        intrinsic: f64,
        content: f64,
        padding: u32,
        border: u32,
        captioned: bool,
    ) -> QString {
        padded_button_size(intrinsic, content, padding, border, captioned)
            .map_or(
                serde_json::Value::Null,
                |size| serde_json::json!({ "inlineInset": size.inline_inset, "width": size.width }),
            )
            .to_string()
            .into()
    }
}
