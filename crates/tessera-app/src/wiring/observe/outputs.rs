// SPDX-License-Identifier: GPL-3.0-or-later
//! Outputs: runtime output identity assignment and label disambiguation.

use super::*;

/// No runtime output identity is left to assign; the composition root localizes it.
#[derive(Debug, thiserror::Error)]
#[error("output identity space exhausted")]
pub(in crate::wiring) struct OutputIdentitySpaceExhausted;

/// Assigns runtime-only core identities without coupling them to topology order.
/// The candidate map is committed only after every new output can be assigned.
pub(super) fn reconcile_output_ids<'a>(
    current: &BTreeMap<BackendOutputId, OutputId>,
    outputs: &'a [tessera_backend::OutputInfo],
    screen: Rect,
) -> Result<
    (
        BTreeMap<BackendOutputId, OutputId>,
        Vec<&'a tessera_backend::OutputInfo>,
    ),
    OutputIdentitySpaceExhausted,
> {
    let mut candidate = current.clone();
    let mut connected = outputs
        .iter()
        .filter(|output| output.connected)
        .collect::<Vec<_>>();
    connected.sort_by_key(|output| {
        let frame = output.frame.unwrap_or(screen);
        (frame.x(), frame.y(), !output.primary, output.output)
    });

    for output in &connected {
        if candidate.contains_key(&output.output) {
            continue;
        }
        let next = candidate
            .values()
            .map(|id| id.raw())
            .max()
            .map_or(Some(0), |id| id.checked_add(1))
            .ok_or(OutputIdentitySpaceExhausted)?;
        candidate.insert(output.output, OutputId::new(next));
    }
    Ok((candidate, connected))
}

/// Makes the labels shown for outputs distinct: two monitors of one model carry the same name,
/// and the selector must tell them apart. The later ones get " (2)", " (3)"… in output order.
/// Only the label changes; what a file stores follows `output_keys`.
pub(super) fn distinct_labels(names: &mut BTreeMap<OutputId, String>) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for name in names.values_mut() {
        let count = seen.entry(name.clone()).or_default();
        *count += 1;
        if *count > 1 {
            *name = format!("{name} ({count})");
        }
    }
}
