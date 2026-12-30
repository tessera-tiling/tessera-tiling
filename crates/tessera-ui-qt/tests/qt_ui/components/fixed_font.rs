// SPDX-License-Identifier: GPL-3.0-or-later
//! The commands, reports and patterns that the panels draw stand in a font of one letter width, also
//! where Kirigami names none.

use crate::support;
use crate::support::fixtures::{Probe, QmlProbe};
use tessera_ui_qt::platform::shim;

const PROBE: &str = "import QtQuick\nimport app.tesseratiling.tessera\n\
     Window {\n objectName: \"wrapper\"\n width: 100\n height: 100\n visible: true\n \
     TextMetrics {\n id: slim\n font: Translation.fontFixedWidth\n text: \"iiiiiiii\"\n}\n \
     TextMetrics {\n id: broad\n font: Translation.fontFixedWidth\n text: \"WWWWWWWW\"\n}\n \
     readonly property real slimWidth: slim.advanceWidth\n \
     readonly property real broadWidth: broad.advanceWidth\n}\n";
/// Field 0 (family) of Qt's `QFont::toString` dump (`family,pointSize,...`).
pub(crate) fn family_of(dump: &str) -> String {
    dump.split(',').next().unwrap_or("").to_owned()
}

/// The family of `Translation.fontFixedWidth`, read off a probe: tests compare against the
/// resolved font instead of naming one.
pub(crate) fn fixed_width_family() -> String {
    const PROBE: &str = "import QtQuick\nimport app.tesseratiling.tessera\n\
         Window {\n objectName: \"wrapper\"\n width: 100\n height: 100\n visible: true\n \
         Text {\n objectName: \"probe-face\"\n font: Translation.fontFixedWidth\n text: \"Ag\"\n}\n}\n";
    let probe = QmlProbe::write_file("FixedWidthFamily.qml", PROBE);
    let root = shim::load_with(&probe.url, &[])
        .unwrap_or_else(|error| panic!("{} does not load: {error}", probe.url));
    support::settle();
    family_of(&root.text("probe-face", "font"))
}

crate::support::qt_tests! {
    fn every_letter_of_the_fixed_width_font_is_as_wide_as_the_others() {
        let probe = QmlProbe::write_file("FixedFont.qml", PROBE);
        let open = shim::load_with(&probe.url, &[])
            .unwrap_or_else(|error| panic!("{} does not load: {error}", probe.url));
        support::settle();
        let (slim, broad) = (open.number("wrapper", "slimWidth"), open.number("wrapper", "broadWidth"));
        assert!(slim > 0.0, "the font draws nothing");
        assert!((slim - broad).abs() < 0.5, "eight i take {slim} px, eight W take {broad} px");
    }
}
