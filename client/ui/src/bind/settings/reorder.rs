//! A list reordered by a drag of a row's grip: what the drag carries, which the row it is dropped beside reads.

use slint::DataTransfer;
use std::rc::Rc;

/// What a drag of the row `key` names carries: that key, so the row a drop lands beside knows which came; nothing for
/// a row that has none.
pub(in crate::bind) fn drag_data<K: 'static>(key: Option<K>) -> DataTransfer {
    let mut data = DataTransfer::default();
    if let Some(key) = key {
        data.set_user_data(Rc::new(key));
    }
    data
}

#[cfg(test)]
mod tests {
    use super::drag_data;

    #[test]
    fn a_drag_carries_the_key_of_its_row_and_a_drag_of_no_row_none() {
        let carried = drag_data(Some("ada")).user_data().and_then(|data| data.downcast::<&str>().ok());
        assert_eq!(carried.as_deref(), Some(&"ada"));
        assert!(drag_data::<&str>(None).user_data().is_none(), "a drag of no row carries none");
    }
}
