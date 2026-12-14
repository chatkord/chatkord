//! A channel named on a line with its kind's glyph: an invite's landing, a channel offered to Favourites.

use crate::ChannelGlyph;
use screens::{FavouriteKind, ListEntry, Lobby, Place};
use terms::ChannelId;

/// The channel `id` names in `place`, and its kind's glyph; none where it is not listed.
pub(crate) fn channel_named(place: &Place, id: &ChannelId) -> Option<(String, ChannelGlyph)> {
    let Some(Lobby::Ready(listed)) = place.lobby() else { return None };
    match listed.find(id)? {
        ListEntry::Text(channel) => Some((channel.name.clone(), ChannelGlyph::Text)),
        ListEntry::Voice(channel) => Some((channel.name.clone(), ChannelGlyph::Voice)),
        ListEntry::Link(channel) => Some((channel.name.clone(), ChannelGlyph::Link)),
        ListEntry::Category(_) => None,
    }
}

/// The glyph of a channel of `kind`; a conversation's is a text channel's.
pub(crate) const fn of_favourite(kind: FavouriteKind) -> ChannelGlyph {
    match kind {
        FavouriteKind::Text | FavouriteKind::Conversation => ChannelGlyph::Text,
        FavouriteKind::Voice => ChannelGlyph::Voice,
        FavouriteKind::Link => ChannelGlyph::Link,
    }
}
