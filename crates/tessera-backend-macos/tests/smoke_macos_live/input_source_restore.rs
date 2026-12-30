// SPDX-License-Identifier: GPL-3.0-or-later

#[derive(Debug)]
pub struct SourceSnapshot {
    pub selected: String,
    pub enabled: Vec<String>,
}

pub fn restore_plan<'a>(
    snapshot: &'a SourceSnapshot,
    current: &'a [String],
) -> (&'a str, Vec<&'a str>, Vec<&'a str>) {
    let enable = snapshot
        .enabled
        .iter()
        .filter(|id| !current.contains(id))
        .map(String::as_str)
        .collect();
    let disable = current
        .iter()
        .filter(|id| !snapshot.enabled.contains(id))
        .map(String::as_str)
        .collect();
    (&snapshot.selected, enable, disable)
}
