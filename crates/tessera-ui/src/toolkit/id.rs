// SPDX-License-Identifier: GPL-3.0-or-later
//! Stable node identity: surface, semantic path and domain key, never a list position.

use std::fmt::{self, Display, Formatter};

/// The surface a tree describes; the first part of every [`NodeId`].
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, strum::EnumIter)]
pub enum Surface {
    Preferences,
    Hud,
    Tray,
    Notification,
    Secondary,
}

impl Surface {
    const fn slug(self) -> &'static str {
        match self {
            Self::Preferences => "preferences",
            Self::Hud => "hud",
            Self::Tray => "tray",
            Self::Notification => "notification",
            Self::Secondary => "secondary",
        }
    }
}

#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
struct Segment {
    name: &'static str,
    /// The domain key (rule id, layout id, area id, command id) of a node that repeats.
    key: Option<String>,
}

/// Names one node of a surface across rebuilds, so a peer keeps its focus, scroll and
/// text in edit when the tree changes around it.
///
/// A node that repeats takes a key from its domain through [`NodeId::keyed`]; there is
/// no constructor from an index.
#[derive(Clone, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub struct NodeId {
    surface: Surface,
    path: Vec<Segment>,
}

impl NodeId {
    /// The id above every node of `surface`.
    pub const fn root(surface: Surface) -> Self {
        Self {
            surface,
            path: Vec::new(),
        }
    }

    /// The node `name` under this one, when only one such node exists there.
    pub fn child(&self, name: &'static str) -> Self {
        self.pushed(Segment { name, key: None })
    }

    /// The node `name` under this one that `key` picks among the others of its kind.
    pub fn keyed(&self, name: &'static str, key: impl Into<String>) -> Self {
        self.pushed(Segment {
            name,
            key: Some(key.into()),
        })
    }

    pub const fn surface(&self) -> Surface {
        self.surface
    }

    /// The name of the last segment, `None` for the root of a surface.
    pub fn name(&self) -> Option<&'static str> {
        self.path.last().map(|segment| segment.name)
    }

    /// Whether this id is `parent` plus exactly one more segment.
    pub fn is_child_of(&self, parent: &Self) -> bool {
        self.surface == parent.surface
            && self.path.len() == parent.path.len() + 1
            && self.path.starts_with(&parent.path)
    }

    /// The name and key of the one segment that this id has below `parent`, `None` when it is not
    /// a child of `parent`. Two children of one parent have one id when these are equal.
    pub(crate) fn relative_to(&self, parent: &Self) -> Option<(&'static str, Option<&str>)> {
        if !self.is_child_of(parent) {
            return None;
        }
        self.path
            .last()
            .map(|segment| (segment.name, segment.key.as_deref()))
    }

    /// Whether this id is `ancestor` itself or below it.
    pub fn is_under(&self, ancestor: &Self) -> bool {
        self.surface == ancestor.surface && self.path.starts_with(&ancestor.path)
    }

    /// The id of this node once the nodes under `from` move under `to`: `to` followed by what
    /// comes after `from` in this id. `None` when this id is not `from` or below it.
    pub fn moved(&self, from: &Self, to: &Self) -> Option<Self> {
        if !self.is_under(from) || to.surface != self.surface {
            return None;
        }
        let rest = &self.path[from.path.len()..];
        let mut path = Vec::with_capacity(to.path.len() + rest.len());
        path.extend_from_slice(&to.path);
        path.extend_from_slice(rest);
        Some(Self {
            surface: self.surface,
            path,
        })
    }

    /// The domain key of the nearest segment called `name`, from this node up: the control
    /// id of `row:<id>` for every node of that row.
    pub fn key(&self, name: &str) -> Option<&str> {
        self.path
            .iter()
            .rev()
            .find(|segment| segment.name == name)?
            .key
            .as_deref()
    }

    /// This id with the domain key of every segment rewritten by `key`; the names stay.
    pub fn rekeyed(&self, key: impl Fn(&str) -> String) -> Self {
        let path = self.path.iter().map(|segment| Segment {
            name: segment.name,
            key: segment.key.as_deref().map(&key),
        });
        Self {
            surface: self.surface,
            path: path.collect(),
        }
    }

    fn pushed(&self, segment: Segment) -> Self {
        let mut path = Vec::with_capacity(self.path.len() + 1);
        path.extend_from_slice(&self.path);
        path.push(segment);
        Self {
            surface: self.surface,
            path,
        }
    }
}

impl Display for NodeId {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        f.write_str(self.surface.slug())?;
        for segment in &self.path {
            write!(f, "/{}", segment.name)?;
            if let Some(key) = &segment.key {
                write!(f, ":{key}")?;
            }
        }
        Ok(())
    }
}
