//! A settings list reordered by a drag of a row's grip: what the drag carries, and the move a drop asks for.

use screens::Moved;
use slint::DataTransfer;
use std::rc::Rc;

/// What a drag of the row at `index` of `keys` carries: its key, so the row a drop lands beside knows which came.
pub(super) fn drag_data<K: Clone + 'static>(keys: &[K], index: i32) -> DataTransfer {
    let mut data = DataTransfer::default();
    if let Some(key) = usize::try_from(index).ok().and_then(|at| keys.get(at)) {
        data.set_user_data(Rc::new(key.clone()));
    }
    data
}

/// The move of the row `data` carries into the gap above the row at `index` of `keys`, or below it where `below`;
/// none for what is not a row of `keys`, or for a drop where the row already stands.
pub(super) fn dropped<K: Clone + PartialEq + 'static>(
    keys: &[K],
    data: &DataTransfer,
    index: i32,
    below: bool,
) -> Option<Moved<K>> {
    let key = data.user_data()?.downcast::<K>().ok()?;
    let from = keys.iter().position(|own| *own == *key)?;
    let gap = usize::try_from(index).ok().filter(|at| *at < keys.len())? + usize::from(below);
    if gap == from || gap == from + 1 {
        return None;
    }
    Some(Moved { key: (*key).clone(), before: keys.get(gap).cloned() })
}

#[cfg(test)]
mod tests {
    use super::{drag_data, dropped};

    const KEYS: [&str; 3] = ["ada", "bo", "grace"];

    #[test]
    fn a_drop_moves_the_row_carried_before_the_one_under_the_gap_and_never_onto_itself() {
        let ada = drag_data(&KEYS, 0);
        let moved = dropped(&KEYS, &ada, 2, true).expect("below the last row");
        assert_eq!((moved.key, moved.before), ("ada", None), "last");
        let moved = dropped(&KEYS, &ada, 2, false).expect("above the last row");
        assert_eq!((moved.key, moved.before), ("ada", Some("grace")));
        assert!(dropped(&KEYS, &ada, 0, true).is_none(), "below itself is where it stands");
        assert!(dropped(&KEYS, &ada, 1, false).is_none(), "above the next row too");
        let grace = drag_data(&KEYS, 2);
        let moved = dropped(&KEYS, &grace, 0, false).expect("above the first row");
        assert_eq!((moved.key, moved.before), ("grace", Some("ada")));
        assert!(dropped(&KEYS, &drag_data(&KEYS, 3), 0, false).is_none(), "a drag of no row carries none");
        assert!(dropped(&KEYS, &ada, 3, false).is_none(), "nor lands past the list");
    }
}
