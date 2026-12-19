// SPDX-License-Identifier: GPL-3.0-or-later
//! The toast of the window: the node and style the core gives a saved or failed change.

use serde_json::{Value, json};
use tessera_ui::hud::HudColor;
use tessera_ui::preferences::pages::notices;
use tessera_ui::toolkit::component::{Level, TextRef, TreeNode};
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::id::{NodeId, Surface};

/// The window the toast floats over: the id the core gives it.
pub(crate) fn window() -> NodeId {
    NodeId::root(Surface::Preferences).child("window")
}

/// The toast the core declares, with the action it carries or without one. The text the
/// window shows travels with the notice, so the node holds none; the core reads the action
/// of the node to say how long the toast stays.
pub fn toast(failure: bool, action: bool) -> TreeNode {
    notices::toast(
        &window(),
        "0",
        level(failure),
        TextRef::verbatim(""),
        action.then(|| TextRef::verbatim("")),
    )
}

/// What the toast draws, as the JSON object `Toast.qml` reads: the fill its level asks for
/// in each scheme, the ink on it in each scheme, the measures of the toast and the time it
/// stays, all from the core.
pub fn toast_style(drawn: &DrawnValues, failure: bool, action: bool) -> Value {
    let node = toast(failure, action);
    let values = drawn.toast;
    json!({
        // The fill the core asks for at this level: the rule is the core's, so the look draws
        // the fill of the scheme it draws in.
        "background": {
            "light": tessera_ui_qt::palette::css(drawn.light.toast_fill(node.level), false),
            "dark": tessera_ui_qt::palette::css(drawn.dark.toast_fill(node.level), true),
        },
        // The ink on the pill, in each scheme.
        "ink": {
            "light": tessera_ui_qt::palette::css(drawn.light.toast.text, false),
            "dark": tessera_ui_qt::palette::css(drawn.dark.toast.text, true),
        },
        "radius": values.pill_radius,
        "gap": values.gap,
        "paddingBlock": values.padding_block,
        "paddingStart": values.padding_start,
        "paddingEnd": values.padding_end,
        // `box-shadow: 0 10px 30px #0006`: the toast has a shadow, no outline.
        "shadowOffsetY": values.shadow_offset_y,
        "shadowBlur": values.shadow_blur,
        "shadowColor": crate::hud::qml_color(HudColor {
            red: values.shadow_color.0,
            green: values.shadow_color.1,
            blue: values.shadow_color.2,
            alpha_percent: values.shadow_alpha_percent,
        }),
        "lifetimeMs": i32::try_from(notices::lifetime(&node).as_millis()).unwrap_or(i32::MAX),
    })
}

/// The level of a toast that reports a failure or one that does not.
pub(crate) fn level(failure: bool) -> Level {
    if failure { Level::Failure } else { Level::Info }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::toolkit::component::NodeKind;

    fn millis(duration: std::time::Duration) -> u64 {
        u64::try_from(duration.as_millis()).expect("the lifetime of a toast fits in milliseconds")
    }

    /// The toast is the node the core declares: its kind, its level and the action it carries.
    #[test]
    fn the_toast_is_the_node_the_core_declares() {
        let plain = toast(false, false);
        assert_eq!(plain.kind, NodeKind::Toast);
        assert_eq!(plain.level, Level::Info);
        assert_eq!(plain.id.to_string(), "preferences/window/toast:0");
        assert!(
            plain.children.is_empty(),
            "a toast without an action has no button"
        );

        let failure = toast(true, true);
        assert_eq!(failure.level, Level::Failure);
        assert_eq!(
            failure.children.len(),
            1,
            "the toast with an action carries its button"
        );
        assert_eq!(failure.children[0].kind, NodeKind::Button);
    }

    /// The fill of the toast is the one the core's scheme values hold, in each scheme: the
    /// plain colour for a notice, the failure colour for a failure.
    #[test]
    fn the_toast_takes_its_fill_from_the_core() {
        let light = DrawnValues::DEFAULT.light.toast;
        let dark = DrawnValues::DEFAULT.dark.toast;
        assert_eq!(
            toast_style(&DrawnValues::DEFAULT, false, false)["background"]["light"],
            Value::from(tessera_ui_qt::palette::css(light.background, false))
        );
        assert_eq!(
            toast_style(&DrawnValues::DEFAULT, false, false)["background"]["dark"],
            Value::from(tessera_ui_qt::palette::css(dark.background, true))
        );
        assert_eq!(
            toast_style(&DrawnValues::DEFAULT, true, true)["background"]["light"],
            Value::from(tessera_ui_qt::palette::css(light.error_background, false))
        );
        assert_eq!(
            toast_style(&DrawnValues::DEFAULT, true, true)["background"]["dark"],
            Value::from(tessera_ui_qt::palette::css(dark.error_background, true))
        );
    }

    /// The measures of the toast are the ones the core declares for it.
    #[test]
    fn the_toast_takes_its_measures_from_the_core() {
        let values = DrawnValues::DEFAULT.toast;
        let style = toast_style(&DrawnValues::DEFAULT, false, false);
        assert_eq!(
            style["ink"]["light"],
            Value::from(tessera_ui_qt::palette::css(
                DrawnValues::DEFAULT.light.toast.text,
                false
            ))
        );
        assert_eq!(
            style["ink"]["dark"],
            Value::from(tessera_ui_qt::palette::css(
                DrawnValues::DEFAULT.dark.toast.text,
                true
            ))
        );
        assert_eq!(style["radius"], Value::from(values.pill_radius));
        assert_eq!(style["gap"], Value::from(values.gap));
        assert_eq!(style["paddingBlock"], Value::from(values.padding_block));
        assert_eq!(style["paddingStart"], Value::from(values.padding_start));
        assert_eq!(style["paddingEnd"], Value::from(values.padding_end));
        assert_eq!(style["shadowOffsetY"], Value::from(values.shadow_offset_y));
        assert_eq!(style["shadowBlur"], Value::from(values.shadow_blur));
        // `0 10px 30px #0006`: black at 40 % is `#66000000` in the `#aarrggbb` Qt reads.
        assert_eq!(style["shadowColor"], Value::from("#66000000"));
    }

    /// The toast stays as long as the core says: five seconds, nine when it carries an action.
    #[test]
    fn the_toast_stays_as_long_as_the_core_says() {
        let plain = toast_style(&DrawnValues::DEFAULT, false, false);
        assert_eq!(
            plain["lifetimeMs"],
            Value::from(millis(notices::TOAST_LIFETIME))
        );
        let with_action = toast_style(&DrawnValues::DEFAULT, false, true);
        assert_eq!(
            with_action["lifetimeMs"],
            Value::from(millis(notices::TOAST_ACTION_LIFETIME))
        );
        // The lifetime is the one the core gives the node it declares, not a number of the
        // library's own.
        assert_eq!(
            plain["lifetimeMs"],
            Value::from(millis(notices::lifetime(&toast(false, false))))
        );
        assert_eq!(
            with_action["lifetimeMs"],
            Value::from(millis(notices::lifetime(&toast(false, true))))
        );
    }
}
