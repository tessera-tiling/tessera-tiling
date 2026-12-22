// SPDX-License-Identifier: GPL-3.0-or-later
//! The splits the session remembers for each area: BSP positions and flips, and the line
//! weights of the other layouts.

use super::*;
use tessera_core::layout::LayoutId;

impl App {
    /// Hands the stored splits to the areas of `workspaces` on the connected monitors `include`
    /// names; a tree takes them once it has the shape they describe. The splits of one layout for
    /// every area do not depend on `workspaces`.
    pub(super) fn seed_splits(
        &mut self,
        workspaces: &BTreeSet<CoreWorkspaceId>,
        include: impl Fn(OutputId) -> bool,
    ) {
        let config = &self.store.config;
        let (ratios, flips) = if self.per_workspace_layouts_enabled() {
            let mut lists = (Vec::new(), Vec::new());
            for index in workspaces.iter().map(|workspace| workspace.raw()) {
                let ratios = config.bsp_splits(index).into_iter();
                lists.0.extend(ratios.map(|(key, list)| (index, key, list)));
                let flips = config.bsp_flips(index).into_iter();
                lists.1.extend(flips.map(|(key, list)| (index, key, list)));
            }
            lists
        } else {
            (config.every_output_splits(), config.every_output_flips())
        };
        for (area, layout, ratios) in self.splits_by_area(ratios, &include) {
            let area = self.state.areas.entry(area).or_default();
            match layout {
                Some(layout) => drop(area.weights.insert(layout, ratios)),
                None => area.bsp.get_or_insert_default().remember(&ratios),
            }
        }
        for (area, _, flips) in self.splits_by_area(flips, &include) {
            let area = self.state.areas.entry(area).or_default();
            area.bsp.get_or_insert_default().remember_flips(&flips);
        }
    }

    /// Resolves the keys of stored lists: `output` holds what belongs to the BSP tree,
    /// `output:layout` the line weights of that layout.
    fn splits_by_area<T>(
        &self,
        stored: Vec<(u32, String, T)>,
        include: impl Fn(OutputId) -> bool,
    ) -> Vec<((CoreWorkspaceId, OutputId), Option<LayoutId>, T)> {
        let mut entries: Vec<_> = stored
            .into_iter()
            .filter_map(|(index, key, list)| {
                let (name, layout) = match key.rsplit_once(':') {
                    Some((name, layout)) => (name, Some(LayoutId::from_key(layout)?)),
                    None => (key.as_str(), None),
                };
                let (output, legacy) = self.output_of_key(name)?;
                let area = (CoreWorkspaceId::new(index), output);
                include(output).then_some((legacy, (area, layout, list)))
            })
            .collect();
        // Legacy keys first: the entry under the current key wins when both exist.
        entries.sort_by_key(|(legacy, _)| !legacy);
        entries.into_iter().map(|(_, entry)| entry).collect()
    }

    /// Writes the splits of the areas of the connected monitors, in the entry of each workspace
    /// or, with one layout for every area, in the shared one. A workspace without an entry
    /// stores nothing. Returns whether the configuration changed.
    pub(super) fn persist_splits(&mut self) -> bool {
        let per_workspace = self.per_workspace_layouts_enabled();
        let shared = self.state.effective(None).layout();
        let mut changed = false;
        for ((workspace, output), area) in &self.state.areas {
            let Some(key) = self.translator.output_keys().get(output) else {
                continue;
            };
            let (key, workspace) = (&key.key, workspace.raw());
            let tree = area.bsp.as_ref();
            let positions = tree.map(|tree| (key.clone(), tree.stored_ratios()));
            let lines = area
                .weights
                .iter()
                .map(|(layout, weights)| (format!("{key}:{}", layout.key()), weights.as_slice()));
            for (key, ratios) in positions.into_iter().chain(lines) {
                changed |= self.store.layout_changed(
                    |config| {
                        if per_workspace {
                            config.set_bsp_splits(workspace, &key, ratios)
                        } else {
                            config.set_every_output_splits(shared, workspace, &key, ratios)
                        }
                    },
                    &self.localizer,
                );
            }
            if let Some(tree) = tree {
                changed |= self.store.layout_changed(
                    |config| {
                        if per_workspace {
                            config.set_bsp_flips(workspace, key, tree.stored_flips())
                        } else {
                            config.set_every_output_flips(
                                shared,
                                workspace,
                                key,
                                tree.stored_flips(),
                            )
                        }
                    },
                    &self.localizer,
                );
            }
        }
        changed
    }
}
