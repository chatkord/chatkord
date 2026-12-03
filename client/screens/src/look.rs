//! The words of how the window looks, and the messages Appearance previews a message's size and spacing on.

use design::Preference;
use words::Phrase;

/// A theme's name on the page.
pub fn theme_phrase(theme: Preference) -> Phrase {
    match theme {
        Preference::System => Phrase::ThemeSystem,
        Preference::Light => Phrase::ThemeLight,
        Preference::Dark => Phrase::ThemeDark,
    }
}

/// One message of Appearance's preview.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreviewMessage {
    /// Its words.
    pub said: Phrase,
    /// When it was sent.
    pub at: chat::DateTime,
    /// Whether it starts a run, its author's name and picture shown.
    pub starts_run: bool,
}

/// What Appearance's preview says and how many minutes after its first message each was sent, as Fluxer's.
const PREVIEW_SENT: [(Phrase, i8); 5] = [
    (Phrase::PreviewHowMessagesAppear, 0),
    (Phrase::PreviewDisplayModes, 1),
    (Phrase::PreviewSpacingAndSize, 2),
    (Phrase::PreviewWaitingForYou, 10),
    (Phrase::PreviewDenseMode, 11),
];

/// Appearance's preview: five messages by the person, as Fluxer's, grouped into runs by the timeline's own rule. Its
/// times are fixed, as the window knows the day and not the minute.
pub fn preview() -> impl Iterator<Item = PreviewMessage> {
    PREVIEW_SENT.iter().enumerate().map(|(index, &(said, after))| {
        let before = index.checked_sub(1).map(|earlier| PREVIEW_SENT[earlier].1);
        PreviewMessage {
            said,
            at: chat::Date::constant(2026, 1, 1).at(21, after, 0, 0),
            starts_run: before.is_none_or(|earlier| i64::from(after - earlier) * 60 > chat::RUN_SECONDS),
        }
    })
}

#[cfg(test)]
mod tests {
    /// Fluxer's preview is two groups: three messages a minute apart, then two sent ten minutes later.
    #[test]
    fn the_preview_starts_a_run_where_the_timeline_would() {
        let starts: Vec<bool> = super::preview().map(|message| message.starts_run).collect();
        assert_eq!(starts, [true, false, false, true, false]);
    }
}
