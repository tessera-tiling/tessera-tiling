// SPDX-License-Identifier: GPL-3.0-or-later
use super::{LayoutId, SwapScore};
use std::collections::BTreeMap;

/// An available layout, identified independently of its display name.
#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum SwapChoice {
    Builtin(LayoutId),
    Custom(String),
}

/// The state of a candidate search.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SwapSearchResult {
    Waiting,
    Found(SwapChoice),
    NoFit,
    Incomplete,
}

/// Collects candidate answers regardless of completion order.
pub struct SwapRanking {
    pending: BTreeMap<SwapChoice, usize>,
    best: Option<(SwapChoice, usize, SwapScore)>,
    incomplete: bool,
}

impl SwapChoice {
    fn key(&self) -> &str {
        match self {
            Self::Builtin(layout) => layout.key(),
            Self::Custom(key) => key,
        }
    }
}

impl SwapRanking {
    pub fn new(candidates: impl IntoIterator<Item = (SwapChoice, usize)>) -> Self {
        let mut pending = BTreeMap::<SwapChoice, usize>::new();
        for (choice, order) in candidates {
            pending
                .entry(choice)
                .and_modify(|old| *old = (*old).min(order))
                .or_insert(order);
        }
        Self {
            pending,
            best: None,
            incomplete: false,
        }
    }

    pub fn answer(&mut self, choice: &SwapChoice, result: Result<Option<SwapScore>, ()>) {
        let Some(order) = self.pending.remove(choice) else {
            return;
        };
        let score = match result {
            Ok(Some(score)) => score,
            Ok(None) => return,
            Err(()) => {
                self.incomplete = true;
                return;
            }
        };
        let better = self
            .best
            .as_ref()
            .is_none_or(|(previous, previous_order, previous_score)| {
                score.better_than(previous_score)
                    || (!previous_score.better_than(&score)
                        && (order, choice.key(), choice)
                            < (*previous_order, previous.key(), previous))
            });
        if better {
            self.best = Some((choice.clone(), order, score));
        }
    }

    /// The best answered candidate, even while other candidates are pending.
    pub fn leader(&self) -> Option<&SwapChoice> {
        self.best.as_ref().map(|(choice, _, _)| choice)
    }
    pub fn result(&self) -> SwapSearchResult {
        if !self.pending.is_empty() {
            SwapSearchResult::Waiting
        } else if let Some((choice, _, _)) = &self.best {
            SwapSearchResult::Found(choice.clone())
        } else if self.incomplete {
            SwapSearchResult::Incomplete
        } else {
            SwapSearchResult::NoFit
        }
    }
}
