//! The quick switcher on Ctrl+K: one box that jumps to a server, a channel, a conversation, a person, a settings page
//! or a pasted link. What it lists is gathered by the window from what every joined server already holds, ranked here.

mod matching;
mod rank;
mod visits;

pub use matching::{Fit, fit, fold, left_over};
pub(crate) use rank::{Candidate, Kind, rank};
pub use visits::Visits;

use crate::place::PlaceId;
use crate::settings_catalogue::PageIcon;
use crate::window::SettingsTarget;
use terms::{ChannelId, ConversationId, Leads, MemberId};
use words::{Phrase, Sentence};

/// How many rows a mixed search lists of each kind, and a search of one kind or under a prefix lists at most.
pub const EACH: usize = 5;
/// The most rows a search of one kind lists.
pub const MOST: usize = 100;
/// How many previous channels the default list holds when it is alone, and when another section follows.
pub const PREVIOUS_ALONE: usize = 7;
/// See [`PREVIOUS_ALONE`].
pub const PREVIOUS_BESIDE: usize = 3;
/// The longest query the field takes, in characters.
pub const MOST_TYPED: usize = 256;

/// What a row opens.
#[derive(Clone, Debug, PartialEq)]
pub enum Subject {
    /// Home: the conversations of every server.
    Home,
    /// A server.
    Server(PlaceId),
    /// A text or voice channel of a server.
    Channel(PlaceId, ChannelId),
    /// A conversation, at Home.
    Conversation(PlaceId, ConversationId),
    /// A member of a server who has no conversation open with this account.
    Person(PlaceId, MemberId),
    /// The Favourites place.
    Favourites,
    /// A page of settings.
    Page(SettingsTarget),
    /// A pasted link to a channel, a conversation or a message.
    Link(PlaceId, Leads, Option<u64>),
}

/// The picture a row starts with.
#[derive(Clone, Debug, PartialEq)]
pub enum Face {
    /// A server's own.
    Server(PlaceId),
    /// A channel's glyph on its server's picture.
    Channel {
        /// The server.
        place: PlaceId,
        /// It is a voice channel.
        voice: bool,
    },
    /// A person's.
    Person {
        /// The server they are at.
        place: PlaceId,
        /// Who; none for one who is gone.
        member: Option<MemberId>,
    },
    /// Home's house.
    Home,
    /// The Favourites star.
    Favourites,
    /// A settings page's own icon.
    Page(PageIcon),
    /// A link's arrow.
    Link,
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    /// What pressing it opens.
    pub subject: Subject,
    /// Its picture.
    pub face: Face,
    /// Its name.
    pub title: String,
    /// What stands under or beside the name: a channel's category, a person's username, a link's text.
    pub second: Option<String>,
    /// The server a channel, a conversation or a person belongs to.
    pub server: Option<String>,
    /// Something in it is unread.
    pub unread: bool,
    /// How many unread messages mention this account, up to the cap.
    pub mentions: u32,
}

/// A run of rows under one heading, or none.
#[derive(Clone, Debug, PartialEq)]
pub struct Section {
    /// What heads it.
    pub heading: Option<Sentence>,
    /// Its rows.
    pub rows: Vec<Row>,
}

/// Why the list has no row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty {
    /// Nothing typed and nothing to list: the box is the field and the footer.
    Nothing,
    /// Something typed and nothing fits.
    NoMatch,
}

/// What the quick switcher shows.
#[derive(Clone, Debug, PartialEq)]
pub struct SwitcherView {
    /// What the field holds.
    pub query: String,
    /// The list's sections.
    pub sections: Vec<Section>,
    /// The selected row, counted through every section.
    pub selected: Option<usize>,
    /// Why the list is empty, when it is.
    pub empty: Option<Empty>,
    /// The servers that could not be searched, named in one line.
    pub unreached: Option<Sentence>,
    /// The window has the mobile shape: the switcher is a sheet, not a box.
    pub mobile: bool,
}

impl SwitcherView {
    /// Every row in the order shown.
    pub fn rows(&self) -> impl Iterator<Item = &Row> {
        self.sections.iter().flat_map(|section| section.rows.iter())
    }

    /// The selected row.
    pub fn selected_row(&self) -> Option<&Row> {
        self.rows().nth(self.selected?)
    }
}

/// The footer's prefixes, each with what it narrows the search to: the word its tooltip says.
pub const PREFIXES: [(char, Phrase); 4] = [
    ('@', Phrase::QuickTipPeople),
    ('#', Phrase::QuickTipText),
    ('!', Phrase::QuickTipVoice),
    ('*', Phrase::QuickTipServers),
];

/// A step along a list that wraps round at either end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// On, from the last to the first.
    Next,
    /// Back, from the first to the last.
    Previous,
}

/// What a person does in the quick switcher.
#[derive(Clone, Debug, PartialEq)]
pub enum QuickMessage {
    /// Ctrl+K: it opens, or closes when it is open.
    Toggle,
    /// The header's button or the mobile magnifier: it opens, with the field empty.
    Open,
    /// A press on the scrim.
    Close,
    /// The field's text changed.
    Type(String),
    /// Escape: a query clears, an empty field closes.
    Escape,
    /// Arrow keys, Ctrl+N and Ctrl+P.
    Move(Step),
    /// The pointer moved onto a row, counted through every section.
    Point(usize),
    /// A row pressed, counted through every section.
    Pick(usize),
    /// A right press on a row, counted through every section: that thing's own menu opens at the pointer.
    Menu(usize),
    /// Enter: the selected row opens.
    Enter,
}

/// What an open switcher holds: the query and the row selected, which stays selected when the list refreshes.
#[derive(Clone, Debug, Default)]
pub struct Opened {
    pub(crate) query: String,
    pub(crate) selected: Option<Subject>,
    /// A row's own menu was opened over it: putting that menu away leaves the switcher open, an item chosen puts both away.
    pub(crate) menued: bool,
}

/// The query as the prefix reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// No prefix: everything, ranked.
    Everything,
    /// `@`: people.
    People,
    /// `@@`: every member of every server.
    Everyone,
    /// `#`: text channels.
    Text,
    /// `!`: voice channels.
    Voice,
    /// `*`: servers and Home.
    Servers,
}

impl Mode {
    /// The mode `typed` starts in, and what follows its prefix, trimmed at the start.
    pub fn of(typed: &str) -> (Mode, &str) {
        let typed = typed.trim_start();
        let (mode, rest) = if let Some(rest) = typed.strip_prefix("@@") {
            (Mode::Everyone, rest)
        } else if let Some(rest) = typed.strip_prefix('@') {
            (Mode::People, rest)
        } else if let Some(rest) = typed.strip_prefix('#') {
            (Mode::Text, rest)
        } else if let Some(rest) = typed.strip_prefix('!') {
            (Mode::Voice, rest)
        } else if let Some(rest) = typed.strip_prefix('*') {
            (Mode::Servers, rest)
        } else {
            (Mode::Everything, typed)
        };
        (mode, rest.trim_start())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_prefix_narrows_the_search_and_the_rest_is_what_is_searched_for() {
        assert_eq!(Mode::of("gen"), (Mode::Everything, "gen"));
        assert_eq!(Mode::of("@ mira"), (Mode::People, "mira"));
        assert_eq!(Mode::of("@@"), (Mode::Everyone, ""));
        assert_eq!(Mode::of("#general"), (Mode::Text, "general"));
        assert_eq!(Mode::of("!lounge"), (Mode::Voice, "lounge"));
        assert_eq!(Mode::of("*owls"), (Mode::Servers, "owls"));
        assert_eq!(Mode::of(" #x"), (Mode::Text, "x"));
        assert_eq!(Mode::of("a@b"), (Mode::Everything, "a@b"), "only a leading one narrows");
    }
}
