//! Shared table-column policy, independent of GTK and source row projection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Selection {
    total: usize,
    limit: usize,
    selected: Vec<usize>,
}
impl Selection {
    pub fn new(total: usize, mut selected: Vec<usize>, limit: usize) -> Self {
        selected.retain(|index| *index < total);
        selected.sort_unstable();
        selected.dedup();
        let limit = limit.max(1).min(total);
        selected.truncate(limit);
        if selected.is_empty() && total > 0 {
            selected.push(0);
        }
        Self {
            total,
            limit,
            selected,
        }
    }
    pub fn selected(&self) -> &[usize] {
        &self.selected
    }
    pub fn propose(&self, index: usize, active: bool) -> Option<Self> {
        if index >= self.total {
            return None;
        }
        let position = self.selected.binary_search(&index);
        let mut next = self.clone();
        match (position, active) {
            (Ok(_), true) | (Err(_), false) => return None,
            (Ok(_), false) if self.selected.len() == 1 => return None,
            (Err(_), true) if self.selected.len() >= self.limit => return None,
            (Ok(position), false) => {
                next.selected.remove(position);
            }
            (Err(position), true) => next.selected.insert(position, index),
        }
        Some(next)
    }
}

/// Editing is independent of the active projection. Empty and over-budget
/// drafts are allowed while replacing columns, never sent to the reader.
pub struct Draft {
    indices: std::collections::BTreeSet<usize>,
    total: usize,
    pub limit: usize,
}
impl Draft {
    pub fn new(selection: &Selection) -> Self {
        Self {
            indices: selection.selected.iter().copied().collect(),
            total: selection.total,
            limit: selection.limit,
        }
    }
    pub fn contains(&self, index: usize) -> bool {
        self.indices.contains(&index)
    }
    pub fn set(&mut self, index: usize, active: bool) {
        if !active {
            self.indices.remove(&index);
        } else if index < self.total {
            self.indices.insert(index);
        }
    }
    pub fn set_all(&mut self, active: bool) {
        self.indices.clear();
        if active {
            self.indices.extend(0..self.total);
        }
    }
    pub fn count(&self) -> usize {
        self.indices.len()
    }
    pub fn valid(&self) -> bool {
        (1..=self.limit).contains(&self.count())
    }
    pub fn proposal(&self) -> Option<Selection> {
        self.valid().then(|| Selection {
            total: self.total,
            limit: self.limit,
            selected: self.indices.iter().copied().collect(),
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draft_replaces_a_subset_without_changing_the_live_projection() {
        let live = Selection::new(4, vec![0, 1], 2);
        let mut draft = Draft::new(&live);
        draft.set_all(false);
        assert!(draft.proposal().is_none());
        draft.set(2, true);
        draft.set(0, true);
        draft.set(2, true);
        draft.set(4, true);
        assert_eq!(draft.proposal().unwrap().selected(), [0, 2]);
        assert_eq!(live.selected(), [0, 1]);
        draft.set_all(true);
        assert!(draft.proposal().is_none());
        draft.set(0, false);
        draft.set(1, false);
        assert_eq!(draft.proposal().unwrap().selected(), [2, 3]);
    }
    #[test]
    fn invalid_saved_indices_are_normalized_without_reordering_columns() {
        assert_eq!(
            Selection::new(6, vec![5, 2, 2, 99, 0], 3).selected(),
            [0, 2, 5]
        );
        assert_eq!(Selection::new(6, vec![], 3).selected(), [0]);
        assert!(Selection::new(0, vec![0], 0).selected().is_empty());
    }
    #[test]
    fn changes_keep_one_column_and_respect_the_cell_budget() {
        let selection = Selection::new(600, (0..512).collect(), 512);
        assert!(selection.propose(599, true).is_none());
        let next = selection
            .propose(22, false)
            .unwrap()
            .propose(599, true)
            .unwrap();
        assert_eq!(next.selected().len(), 512);
        assert!(!next.selected().contains(&22));
        assert_eq!(next.selected().last(), Some(&599));
        let one = Selection::new(600, vec![599], 512);
        assert!(one.propose(599, false).is_none());
        assert!(one.propose(600, true).is_none());
        assert!(one.propose(599, true).is_none());
        assert!(one.propose(0, false).is_none());
    }
}
