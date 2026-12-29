// SPDX-License-Identifier: GPL-3.0-or-later
//! GUI-thread ownership of picture sources published to QML.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::marker::PhantomData;
use std::rc::Rc;

use serde::{Deserialize, Serialize};
use tessera_ui::preview::artwork::PictureSource;
use tessera_ui::toolkit::component::TreeNode;
use tessera_ui::toolkit::drawn::DrawnValues;
use tessera_ui::toolkit::factory::{Position, ResolvedNode};
use tessera_ui::toolkit::layout::Rect;

pub(crate) fn source_for(
    node: &TreeNode,
    drawn: Rc<DrawnValues>,
    localizer: &tessera_i18n::Localizer,
) -> Option<PictureSource> {
    if node.diagram.is_none()
        && node.preview.is_none()
        && node.miniature.is_none()
        && node.monitor_topology.is_none()
    {
        return None;
    }
    let resolved = ResolvedNode::of(
        node,
        None,
        0,
        Position::Frame(Rect {
            x: 0,
            y: 0,
            width: 0,
            height: 0,
        }),
        localizer,
        drawn,
    );
    Some(PictureSource::of(&resolved))
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct PictureKey {
    scope: String,
    node: String,
    revision: String,
}

struct Published {
    revision: u64,
    sources: HashMap<String, PictureSource>,
}

thread_local! {
    static NEXT_SCOPE: Cell<u64> = const { Cell::new(0) };
    static SOURCES: RefCell<HashMap<u64, Published>> = RefCell::new(HashMap::new());
}

/// One publisher owns its entire current set; dropping it removes that set.
pub(crate) struct PictureScope {
    id: u64,
    revision: u64,
    symbols: Vec<crate::symbols::SymbolArt>,
    _gui_thread: PhantomData<Rc<()>>,
}

impl Default for PictureScope {
    fn default() -> Self {
        let id = NEXT_SCOPE.with(|next| {
            let id = next
                .get()
                .checked_add(1)
                .expect("picture scope identifiers exhausted");
            next.set(id);
            id
        });
        Self {
            id,
            revision: 0,
            symbols: Vec::new(),
            _gui_thread: PhantomData,
        }
    }
}

impl PictureScope {
    pub(crate) fn replace_symbols(&mut self, symbols: Vec<crate::symbols::SymbolArt>) {
        self.symbols = symbols;
    }
    pub(crate) fn replace(&mut self, sources: HashMap<String, PictureSource>) {
        // Unchanged pictures keep their keys, so an unchanged page serializes unchanged.
        if SOURCES.with_borrow(|all| {
            all.get(&self.id)
                .is_some_and(|published| published.sources == sources)
        }) {
            return;
        }
        self.revision = self
            .revision
            .checked_add(1)
            .expect("picture revisions exhausted");
        SOURCES.with_borrow_mut(|all| {
            all.insert(
                self.id,
                Published {
                    revision: self.revision,
                    sources,
                },
            );
        });
    }

    pub(crate) fn clear(&mut self) {
        self.symbols.clear();
        self.revision = self
            .revision
            .checked_add(1)
            .expect("picture revisions exhausted");
        SOURCES.with_borrow_mut(|all| {
            all.remove(&self.id);
        });
    }

    pub(crate) fn key(&self, node: &str) -> PictureKey {
        PictureKey {
            scope: self.id.to_string(),
            node: node.to_owned(),
            revision: self.revision.to_string(),
        }
    }
}

impl Drop for PictureScope {
    fn drop(&mut self) {
        let _ = SOURCES.try_with(|sources| {
            sources.borrow_mut().remove(&self.id);
        });
    }
}

pub(crate) fn lookup(key: &PictureKey) -> Option<PictureSource> {
    let scope = key.scope.parse::<u64>().ok()?;
    let revision = key.revision.parse::<u64>().ok()?;
    SOURCES.with_borrow(|all| {
        let published = all.get(&scope)?;
        (published.revision == revision)
            .then(|| published.sources.get(&key.node))
            .flatten()
            .cloned()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tessera_ui::preferences::diagram::RowDiagram;
    use tessera_ui::preview::artwork::{PictureContext, Playback};
    use tessera_ui::toolkit::component::{NodeKind, TreeNode};
    use tessera_ui::toolkit::id::{NodeId, Surface};

    #[test]
    fn scope_drops_after_thread_local_registry() {
        thread_local! {
            static HELD: RefCell<Option<PictureScope>> = const { RefCell::new(None) };
        }
        std::thread::spawn(|| {
            HELD.with(|held| *held.borrow_mut() = Some(PictureScope::default()));
        })
        .join()
        .expect("a scope retained in thread-local state must drop cleanly");
    }

    #[test]
    fn replacement_and_drop_remove_keys_but_not_cloned_sources() {
        let node = TreeNode::new(
            NodeId::root(Surface::Preferences).child("picture"),
            NodeKind::Diagram,
        )
        .with_diagram(RowDiagram::SwapOnDrag.geometry());
        let source = source_for(
            &node,
            Rc::new(DrawnValues::DEFAULT),
            &tessera_i18n::Localizer::with_locale("en"),
        )
        .unwrap();
        let mut scope = PictureScope::default();
        scope.replace(HashMap::from([(node.id.to_string(), source.clone())]));
        let old = scope.key(&node.id.to_string());
        scope.replace(HashMap::from([(node.id.to_string(), source)]));
        assert_eq!(scope.key(&node.id.to_string()).revision, old.revision);
        let first = lookup(&old).unwrap();
        let second = lookup(&old).unwrap();
        scope.replace(HashMap::new());
        assert!(lookup(&old).is_none());
        let context = PictureContext {
            dark: false,
            high_contrast: false,
            size: (72.0, 48.0),
            playback: Playback::Still,
        };
        assert!(first.artwork(context).is_some());
        assert!(second.artwork(context).is_some());
        scope.replace(HashMap::from([(node.id.to_string(), first)]));
        let current = scope.key(&node.id.to_string());
        drop(scope);
        assert!(lookup(&current).is_none());
    }
}
