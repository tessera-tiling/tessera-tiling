// SPDX-License-Identifier: GPL-3.0-or-later
//! The highest `window-resize-step` the settings accept is a step the core policy takes.

use tessera_config::persistence::decode_config;
use tessera_core::Policy;

#[test]
fn the_highest_accepted_resize_step_is_a_step_the_core_policy_takes() {
    let text = format!(
        "window-resize-step: {}\n",
        tessera_settings::WINDOW_RESIZE_STEP_MAX
    );
    let (config, _) =
        decode_config(&text, std::path::Path::new("tessera.yml")).expect("the file loads");
    let settings = config.project().expect("the settings project");
    Policy::default()
        .set_resize_step(settings.resize_step)
        .expect("the core takes the step the settings accept");
}
