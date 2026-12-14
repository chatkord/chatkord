//! What the header's search looks through: the place it is in, or every server this device holds, its conversations,
//! or both.

/// What a server is asked to search among.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchAmong {
    /// The channels and threads alone.
    Channels,
    /// The conversations alone.
    Conversations,
    /// Both.
    Everything,
}

/// What a search looks through. It is the window's, for this run only: a search starts in the place it is in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchScope {
    /// The server open, or the conversation Home shows.
    #[default]
    Current,
    /// The channels and threads of every server signed in.
    AllServers,
    /// Every conversation of every server signed in, open or not.
    AllDms,
    /// The conversations in the open list of every server signed in.
    OpenDms,
    /// [`SearchScope::AllServers`] and [`SearchScope::AllDms`] together.
    AllDmsAndServers,
    /// [`SearchScope::AllServers`] and [`SearchScope::OpenDms`] together.
    OpenDmsAndServers,
}

impl SearchScope {
    /// Every scope, in the order the menu lists them after the current one.
    pub const ALL: [SearchScope; 6] = [
        SearchScope::Current,
        SearchScope::AllServers,
        SearchScope::AllDms,
        SearchScope::OpenDms,
        SearchScope::AllDmsAndServers,
        SearchScope::OpenDmsAndServers,
    ];

    /// Whether this is the place the search is in, so one server's own search answers it.
    pub fn is_current(self) -> bool {
        self == SearchScope::Current
    }

    /// What each server is asked to search among. The conversation a search is made in is a timeline of the ask,
    /// which this leaves alone.
    pub fn among(self) -> SearchAmong {
        match self {
            SearchScope::Current | SearchScope::AllServers => SearchAmong::Channels,
            SearchScope::AllDms | SearchScope::OpenDms => SearchAmong::Conversations,
            SearchScope::AllDmsAndServers | SearchScope::OpenDmsAndServers => SearchAmong::Everything,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_scope_asks_among_what_its_name_says() {
        assert_eq!(SearchScope::Current.among(), SearchAmong::Channels);
        assert_eq!(SearchScope::AllServers.among(), SearchAmong::Channels);
        assert_eq!(SearchScope::AllDms.among(), SearchAmong::Conversations);
        assert_eq!(SearchScope::OpenDms.among(), SearchAmong::Conversations);
        assert_eq!(SearchScope::AllDmsAndServers.among(), SearchAmong::Everything);
        assert_eq!(SearchScope::OpenDmsAndServers.among(), SearchAmong::Everything);
        assert!(SearchScope::default().is_current());
        assert_eq!(SearchScope::ALL.iter().filter(|scope| scope.is_current()).count(), 1);
    }
}
