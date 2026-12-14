//! Many servers marked read together, a folder's or every one: each asked on its own, so one that is slow or refuses
//! holds no other up.

use super::*;

/// Of `places`, those with something unread that can read it all at once.
pub(super) fn readable<'a>(places: impl IntoIterator<Item = &'a Place>) -> Vec<PlaceId> {
    places.into_iter().filter(|place| place.marks_server_read() && place.has_unread()).map(Place::id).collect()
}

impl Window {
    /// The asks that mark each of `ids` read, each at its own server.
    pub(super) fn mark_servers_read(&self, ids: Vec<PlaceId>) -> Vec<Ask> {
        ids.into_iter()
            .filter_map(|id| self.place(id).map(|place| (id, place.mark_server_read())))
            .flat_map(|(id, asks)| asks.into_iter().map(move |ask| Ask::At(id, ask)))
            .collect()
    }
}
