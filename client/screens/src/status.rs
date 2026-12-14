//! A status as the window says it: the word under a name, the dot beside a picture, the account's own status menu in
//! its popover, and how long a status chosen there lasts.

use crate::custom_status::ClearAfter;
use proto::status::{Choice, Chosen, Shown};
use words::{Ends, Phrase, Sentence};

/// A status said in words, with the dot beside the picture it goes with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusWord {
    /// Signed in and about.
    Online,
    /// Idle by choice, or on every device.
    Idle,
    /// Not to be disturbed.
    DoNotDisturb,
    /// Signed in on no device, as others are shown it.
    Offline,
    /// The account's own choice to be shown offline, said only to the account itself.
    Invisible,
    /// The account bar's while the server's key changed: this device is not connected there.
    NotConnected,
    /// The account bar's while the account is not signed in here.
    NotSignedIn,
}

/// The dot beside a picture that says a status.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusDot {
    /// Online.
    Online,
    /// Idle.
    Idle,
    /// Do not disturb.
    DoNotDisturb,
    /// Offline, where a popover still marks it.
    Offline,
    /// A hollow ring: the account's own invisible choice.
    Hollow,
}

impl StatusWord {
    /// How every other member is shown `shown`.
    pub const fn of(shown: Shown) -> StatusWord {
        match shown {
            Shown::Offline => StatusWord::Offline,
            Shown::Online => StatusWord::Online,
            Shown::Away => StatusWord::Idle,
            Shown::DoNotDisturb => StatusWord::DoNotDisturb,
        }
    }

    /// The account's own `choice`, as its bar and its status menu say it.
    pub const fn chosen(choice: Choice) -> StatusWord {
        match choice {
            Choice::Online => StatusWord::Online,
            Choice::Away => StatusWord::Idle,
            Choice::DoNotDisturb => StatusWord::DoNotDisturb,
            Choice::Invisible => StatusWord::Invisible,
        }
    }

    /// The word.
    pub const fn phrase(self) -> Phrase {
        match self {
            StatusWord::Online => Phrase::PresenceOnline,
            StatusWord::Idle => Phrase::StatusIdle,
            StatusWord::DoNotDisturb => Phrase::DoNotDisturb,
            StatusWord::Offline => Phrase::PresenceOffline,
            StatusWord::Invisible => Phrase::StatusInvisible,
            StatusWord::NotConnected => Phrase::NotConnected,
            StatusWord::NotSignedIn => Phrase::NotSignedIn,
        }
    }

    /// Its dot; none where the account is not in.
    pub const fn dot(self) -> Option<StatusDot> {
        match self {
            StatusWord::Online => Some(StatusDot::Online),
            StatusWord::Idle => Some(StatusDot::Idle),
            StatusWord::DoNotDisturb => Some(StatusDot::DoNotDisturb),
            StatusWord::Offline => Some(StatusDot::Offline),
            StatusWord::Invisible => Some(StatusDot::Hollow),
            StatusWord::NotConnected | StatusWord::NotSignedIn => None,
        }
    }
}

/// How long a status other than Online lasts, as the status menu offers it under the one being picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum StatusFor {
    /// Until it is changed.
    UntilChanged,
    /// Fifteen minutes from now.
    Minutes15,
    /// Thirty minutes from now.
    Minutes30,
    /// An hour from now.
    Hour1,
    /// Three hours from now.
    Hours3,
    /// Four hours from now.
    Hours4,
    /// Eight hours from now.
    Hours8,
    /// A day from now.
    Hours24,
}

impl StatusFor {
    /// Every duration, in the order the menu lists them.
    pub const ALL: [StatusFor; 8] = [
        StatusFor::UntilChanged,
        StatusFor::Minutes15,
        StatusFor::Minutes30,
        StatusFor::Hour1,
        StatusFor::Hours3,
        StatusFor::Hours4,
        StatusFor::Hours8,
        StatusFor::Hours24,
    ];

    /// Its label.
    pub const fn phrase(self) -> Phrase {
        match self {
            StatusFor::UntilChanged => Phrase::StatusUntilChanged,
            StatusFor::Minutes15 => Phrase::StatusFor15Minutes,
            StatusFor::Minutes30 => Phrase::StatusFor30Minutes,
            StatusFor::Hour1 => Phrase::StatusForHour,
            StatusFor::Hours3 => Phrase::StatusFor3Hours,
            StatusFor::Hours4 => Phrase::StatusFor4Hours,
            StatusFor::Hours8 => Phrase::StatusForEightHours,
            StatusFor::Hours24 => Phrase::StatusFor24Hours,
        }
    }

    /// The custom status's choice of the same length, whose table of lengths this reads: both are offered from one.
    const fn lasting(self) -> ClearAfter {
        match self {
            StatusFor::UntilChanged => ClearAfter::Never,
            StatusFor::Minutes15 => ClearAfter::Minutes15,
            StatusFor::Minutes30 => ClearAfter::Minutes30,
            StatusFor::Hour1 => ClearAfter::Hour1,
            StatusFor::Hours3 => ClearAfter::Hours3,
            StatusFor::Hours4 => ClearAfter::Hours4,
            StatusFor::Hours8 => ClearAfter::Hours8,
            StatusFor::Hours24 => ClearAfter::Hours24,
        }
    }

    /// When a status picked at `now` (seconds since the epoch) for this long ends; none for until it is changed.
    pub fn until(self, now: i64) -> Option<i64> {
        self.lasting().until(now)
    }
}

/// The choices the status menu offers, in its order.
const CHOICES: [Choice; 4] = [Choice::Online, Choice::Away, Choice::DoNotDisturb, Choice::Invisible];

/// Whether pressing a choice opens its durations: every one but Online, which has no end and is set at once.
pub(crate) const fn opens(choice: Choice) -> bool {
    !matches!(choice, Choice::Online)
}

/// What a choice does, said under it, where it is not plain.
const fn note_of(choice: Choice) -> Option<Phrase> {
    match choice {
        Choice::DoNotDisturb => Some(Phrase::StatusDndNote),
        Choice::Invisible => Some(Phrase::StatusInvisibleNote),
        Choice::Online | Choice::Away => None,
    }
}

/// One row of the account's status menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusRow {
    /// What it picks.
    pub choice: Choice,
    /// Its word and dot.
    pub word: StatusWord,
    /// It is the account's choice now.
    pub chosen: bool,
    /// Under the chosen row while its choice has an end: when it ends.
    pub until: Option<Sentence>,
    /// A line under the word that says what the choice does: for Do not disturb and Invisible.
    pub note: Option<Phrase>,
    /// Pressing it opens the durations to pick from, which a caret at its end says; else it is set at once.
    pub opens: bool,
    /// Its durations are open under it.
    pub picking: bool,
}

/// The status menu of the account's own popover, opened from the account bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StatusMenu {
    /// Online, Idle, Do not disturb, Invisible.
    pub rows: Vec<StatusRow>,
    /// The durations offered under the row being picked, none while no row is: [`StatusFor::ALL`].
    pub durations: Vec<StatusFor>,
}

impl StatusMenu {
    /// The menu for an account whose choice in force is `chosen`, its row `picking` open, its end said by `ends`.
    pub(crate) fn of(chosen: Chosen, picking: Option<Choice>, ends: Option<Ends>) -> StatusMenu {
        let rows = CHOICES
            .into_iter()
            .map(|choice| {
                let is_chosen = chosen.choice == choice;
                StatusRow {
                    choice,
                    word: StatusWord::chosen(choice),
                    chosen: is_chosen,
                    until: ends.filter(|_| is_chosen).map(Sentence::StatusUntil),
                    note: note_of(choice),
                    opens: opens(choice),
                    picking: picking == Some(choice),
                }
            })
            .collect();
        let durations = if picking.is_some() { StatusFor::ALL.to_vec() } else { Vec::new() };
        StatusMenu { rows, durations }
    }
}

/// What is done in the account's status menu, and the pointer to it on Settings › Notifications.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatusMessage {
    /// A row pressed: Online is asked of the server at once; another opens its durations, or closes them while open.
    Pick(Choice),
    /// A duration pressed under the row being picked: that status is asked of the server, ending then.
    For(StatusFor),
    /// Clear custom status: the account's custom status is cleared at once.
    ClearCustom,
    /// Settings › Notifications' "Choose a status": settings close and the account's popover opens on the open server.
    Choose,
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: i64 = 1_763_035_200;

    #[test]
    fn each_duration_ends_when_it_says() {
        let after = [
            (StatusFor::UntilChanged, None),
            (StatusFor::Minutes15, Some(15 * 60)),
            (StatusFor::Minutes30, Some(30 * 60)),
            (StatusFor::Hour1, Some(3_600)),
            (StatusFor::Hours3, Some(3 * 3_600)),
            (StatusFor::Hours4, Some(4 * 3_600)),
            (StatusFor::Hours8, Some(8 * 3_600)),
            (StatusFor::Hours24, Some(86_400)),
        ];
        assert_eq!(after.map(|(duration, _)| duration), StatusFor::ALL, "the table's order");
        for (duration, seconds) in after {
            assert_eq!(duration.until(NOW), seconds.map(|seconds| NOW + seconds), "{duration:?}");
            assert!(
                duration.until(NOW).is_none_or(|until| until > NOW && until <= NOW + proto::rules::MAX_STATUS_FOR),
                "{duration:?}: a server takes it"
            );
        }
    }

    #[test]
    fn only_do_not_disturb_and_invisible_say_what_they_do_under_their_word() {
        let chosen = Chosen { choice: Choice::Online, until: None };
        let menu = StatusMenu::of(chosen, None, None);
        let notes: Vec<_> = menu.rows.iter().map(|row| row.note.map(|note| note.in_english())).collect();
        assert_eq!(
            notes,
            [
                None,
                None,
                Some("You won't receive notifications on desktop".into()),
                Some("You'll appear offline".into())
            ]
        );
    }

    #[test]
    fn every_row_but_online_opens_its_durations() {
        let menu = StatusMenu::of(Chosen { choice: Choice::Online, until: None }, None, None);
        let opening: Vec<_> = menu.rows.iter().map(|row| (row.choice, row.opens)).collect();
        assert_eq!(
            opening,
            [(Choice::Online, false), (Choice::Away, true), (Choice::DoNotDisturb, true), (Choice::Invisible, true)]
        );
    }

    #[test]
    fn every_status_has_its_word_and_only_the_signed_in_have_a_dot() {
        for word in [StatusWord::Online, StatusWord::Idle, StatusWord::DoNotDisturb, StatusWord::Offline] {
            assert!(word.dot().is_some(), "{word:?}");
        }
        assert_eq!(StatusWord::Invisible.dot(), Some(StatusDot::Hollow));
        assert_eq!((StatusWord::NotConnected.dot(), StatusWord::NotSignedIn.dot()), (None, None));
        assert_eq!(StatusWord::chosen(Choice::Invisible).phrase().in_english(), "Invisible");
        assert_eq!(StatusWord::of(Shown::Offline).phrase().in_english(), "Offline", "others see an invisible one so");
    }
}
