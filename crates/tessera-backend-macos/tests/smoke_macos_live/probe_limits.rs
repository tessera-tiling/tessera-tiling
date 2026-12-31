// SPDX-License-Identifier: GPL-3.0-or-later
//! What a quiet run of the reconcile probe must keep. The three limits stand only here.

/// A new window stands in the inventory, in ms after it opened: the median in the normal case, and
/// the 90th percentile while one application never answers.
pub const TO_INVENTORY: f64 = 150.0;
/// The latest event of a new window while one application never answers, in ms.
pub const TO_EVENT: f64 = 100.0;
/// The longest tick, in ms.
pub const TICK: f64 = 5.0;

/// The measured times of one quiet run, in ms.
#[derive(Default)]
pub struct Quiet {
    /// Window to inventory: a window of a running application, and the first one of a new one.
    pub windows: Vec<f64>,
    pub first_windows: Vec<f64>,
    /// The same for a running application, and window to event, beside a silent application.
    pub windows_beside_silence: Vec<f64>,
    pub events_beside_silence: Vec<f64>,
    /// The ticks while the pointer rests on a window.
    pub ticks_under_pointer: Vec<f64>,
}

/// The value at `part` (0 to 1) of the sorted `values`; `None` without a value.
pub fn quantile(values: &[f64], part: f64) -> Option<f64> {
    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);
    let last = sorted.len().checked_sub(1)?;
    Some(sorted[(last as f64 * part).round() as usize])
}

impl Quiet {
    /// Each limit this run breaks. A time that was not measured keeps no limit.
    pub fn broken(&self) -> Vec<String> {
        [
            (
                "median, window to inventory",
                &self.windows,
                0.5,
                TO_INVENTORY,
            ),
            (
                "median, first window to inventory",
                &self.first_windows,
                0.5,
                TO_INVENTORY,
            ),
            (
                "90th percentile, window to inventory beside a silent application",
                &self.windows_beside_silence,
                0.9,
                TO_INVENTORY,
            ),
            (
                "latest event beside a silent application",
                &self.events_beside_silence,
                1.0,
                TO_EVENT,
            ),
            (
                "longest tick with the pointer on a window",
                &self.ticks_under_pointer,
                1.0,
                TICK,
            ),
        ]
        .into_iter()
        .filter_map(|(what, values, part, limit)| match quantile(values, part) {
            Some(value) if value <= limit => None,
            Some(value) => Some(format!("{what}: {value:.1} ms, limit {limit} ms")),
            None => Some(format!("{what}: not measured")),
        })
        .collect()
    }
}
