//! A list model whose rows are known by key. Set again whole, it tells Slint only what came, went or changed, a run
//! of rows at a time, so a row whose key stays keeps its instance and its place in view however rows come round it.

use slint::{Model, ModelNotify, ModelTracker};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::hash::Hash;

/// Rows, each with the key it is known by; a key may stand more than once, as a rule between groups does.
pub(crate) struct Keyed<K, T> {
    rows: RefCell<Vec<(K, T)>>,
    notify: ModelNotify,
}

impl<K, T> Default for Keyed<K, T> {
    fn default() -> Self {
        Keyed { rows: RefCell::new(Vec::new()), notify: ModelNotify::default() }
    }
}

impl<K: Clone + Eq + Hash, T: Clone + PartialEq> Keyed<K, T> {
    /// The key of row `at`.
    #[cfg(test)]
    fn key(&self, at: usize) -> Option<K> {
        self.rows.borrow().get(at).map(|(key, _)| key.clone())
    }

    /// Where the row known by `key` stands.
    pub(crate) fn position(&self, key: &K) -> Option<usize> {
        self.rows.borrow().iter().position(|(held, _)| held == key)
    }

    /// Row `at` as it is now, told to Slint only if it changed.
    pub(crate) fn set_row(&self, at: usize, row: T) {
        let changed = match self.rows.borrow_mut().get_mut(at) {
            Some((_, held)) if *held != row => {
                *held = row;
                true
            }
            Some(_) | None => false,
        };
        if changed {
            self.notify.row_changed(at);
        }
    }

    /// Makes the rows `rows`. A row whose key stays keeps its place among those that stay, set again only if it
    /// changed; the rest go and come in runs.
    pub(crate) fn set(&self, rows: Vec<(K, T)>) {
        // Where each key stands in what is set, in order.
        let mut wanted: HashMap<K, VecDeque<usize>> = HashMap::new();
        for (at, (key, _)) in rows.iter().enumerate() {
            wanted.entry(key.clone()).or_default().push_back(at);
        }
        self.drop_unwanted(&wanted);
        let mut at = 0;
        let mut coming: Vec<(K, T)> = Vec::new();
        for (index, (key, row)) in rows.into_iter().enumerate() {
            loop {
                let next = self
                    .rows
                    .borrow()
                    .get(at)
                    .map(|(held, _)| (*held == key, wanted.get(held).and_then(|places| places.front().copied())));
                match next {
                    Some((true, _)) => {
                        at = self.come(at, &mut coming);
                        self.set_row(at, row);
                        at += 1;
                    }
                    // What stands here comes later: what is set now comes before it.
                    Some((false, Some(later))) if later > index => coming.push((key.clone(), row)),
                    // What stands here was passed: it moved, and goes from here.
                    Some((false, _)) => {
                        at = self.come(at, &mut coming);
                        self.rows.borrow_mut().remove(at);
                        self.notify.row_removed(at, 1);
                        continue;
                    }
                    None => coming.push((key.clone(), row)),
                }
                break;
            }
            if let Some(places) = wanted.get_mut(&key) {
                places.pop_front();
            }
        }
        let at = self.come(at, &mut coming);
        let len = self.rows.borrow().len();
        if len > at {
            self.rows.borrow_mut().truncate(at);
            self.notify.row_removed(at, len - at);
        }
    }

    /// The rows whose key is no longer wanted, or held more often than wanted, go, a run at a time from the end.
    fn drop_unwanted(&self, wanted: &HashMap<K, VecDeque<usize>>) {
        let mut left: HashMap<&K, usize> = wanted.iter().map(|(key, places)| (key, places.len())).collect();
        let kept: Vec<bool> = self
            .rows
            .borrow()
            .iter()
            .map(|(key, _)| match left.get_mut(key) {
                Some(count) if *count > 0 => {
                    *count -= 1;
                    true
                }
                Some(_) | None => false,
            })
            .collect();
        let mut end = kept.len();
        while end > 0 {
            if kept[end - 1] {
                end -= 1;
                continue;
            }
            let mut start = end - 1;
            while start > 0 && !kept[start - 1] {
                start -= 1;
            }
            self.rows.borrow_mut().drain(start..end);
            self.notify.row_removed(start, end - start);
            end = start;
        }
    }

    /// The rows `coming` put in at `at`, as one run; where the row after them now stands.
    fn come(&self, at: usize, coming: &mut Vec<(K, T)>) -> usize {
        if coming.is_empty() {
            return at;
        }
        let count = coming.len();
        self.rows.borrow_mut().splice(at..at, coming.drain(..));
        self.notify.row_added(at, count);
        at + count
    }
}

impl<K: 'static, T: Clone + 'static> Model for Keyed<K, T> {
    type Data = T;

    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn row_data(&self, row: usize) -> Option<T> {
        self.rows.borrow().get(row).map(|(_, data)| data.clone())
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

#[cfg(test)]
mod tests {
    use super::Keyed;
    use slint::Model;

    #[test]
    fn keyed_rows_end_as_given_however_they_came_and_went() {
        let lists: [&[(u8, &str)]; 9] = [
            &[(1, "a"), (2, "b"), (3, "c")],
            &[(0, "z"), (1, "a"), (2, "b"), (3, "c")],
            &[(0, "z"), (2, "b"), (3, "c")],
            &[(3, "c"), (0, "z"), (2, "b2")],
            &[(9, "rule"), (3, "c"), (9, "rule"), (2, "b2")],
            &[(2, "b2"), (9, "rule"), (4, "d"), (5, "e")],
            &[(7, "g"), (8, "h"), (2, "b2"), (4, "d2"), (5, "e")],
            &[(2, "b2")],
            &[],
        ];
        let model = Keyed::default();
        for list in lists {
            model.set(list.to_vec());
            assert_eq!(model.iter().collect::<Vec<_>>(), list.iter().map(|(_, row)| *row).collect::<Vec<_>>());
            let keys: Vec<_> = (0..model.row_count()).filter_map(|at| model.key(at)).collect();
            assert_eq!(keys, list.iter().map(|(key, _)| *key).collect::<Vec<_>>());
        }
    }
}
