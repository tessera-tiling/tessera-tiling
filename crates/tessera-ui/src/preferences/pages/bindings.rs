// SPDX-License-Identifier: GPL-3.0-or-later
//! Messages recorded while building one page.
use crate::toolkit::{
    component::{NodeKind, TreeNode},
    id::NodeId,
};
use std::collections::HashMap;

pub(super) struct Bindings<M>(pub(super) HashMap<NodeId, M>);
impl<M> Default for Bindings<M> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}
impl<M> Bindings<M> {
    pub(super) fn control(&mut self, id: NodeId, kind: NodeKind, message: M) -> TreeNode {
        self.0.insert(id.clone(), message);
        TreeNode::new(id, kind)
    }
}
