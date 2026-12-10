//! The custom status dialog's draft: what is typed and picked in it, how long it lasts, and what saving it asks of the
//! server.

use crate::place::{PickFor, PickerSection, Picking};
use chat::ReactionEmoji;
use proto::rules::{MAX_STATUS_WORDS_CHARS, Reacted};
use proto::status::Worded;
use words::{Phrase, Sentence};

/// The emoji a picker's cell holds, as a custom status keeps it.
pub fn picked_emoji(emoji: &ReactionEmoji) -> Reacted {
    match emoji {
        ReactionEmoji::Unicode(glyph) => Reacted::Unicode(glyph.clone()),
        ReactionEmoji::Custom(id) => Reacted::Custom(id.as_str().to_owned()),
    }
}

/// How long a custom status lasts before it clears by itself, as the dialog's "Clear after" offers it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ClearAfter {
    /// It stays until it is changed.
    Never,
    /// Fifteen minutes.
    Minutes15,
    /// Thirty minutes.
    Minutes30,
    /// An hour.
    Hour1,
    /// Three hours.
    Hours3,
    /// Four hours.
    Hours4,
    /// Eight hours.
    Hours8,
    /// A day: where a dialog starts.
    #[default]
    Hours24,
    /// Three days, the longest a custom status lasts.
    Days3,
}

impl ClearAfter {
    /// Every choice, in the order the dialog lists them.
    pub const ALL: [ClearAfter; 9] = [
        ClearAfter::Never,
        ClearAfter::Minutes15,
        ClearAfter::Minutes30,
        ClearAfter::Hour1,
        ClearAfter::Hours3,
        ClearAfter::Hours4,
        ClearAfter::Hours8,
        ClearAfter::Hours24,
        ClearAfter::Days3,
    ];

    /// How the choice is named, before the moment it clears is added.
    pub const fn phrase(self) -> Phrase {
        match self {
            ClearAfter::Never => Phrase::DontClear,
            ClearAfter::Minutes15 => Phrase::After15Minutes,
            ClearAfter::Minutes30 => Phrase::After30Minutes,
            ClearAfter::Hour1 => Phrase::After1Hour,
            ClearAfter::Hours3 => Phrase::After3Hours,
            ClearAfter::Hours4 => Phrase::After4Hours,
            ClearAfter::Hours8 => Phrase::After8Hours,
            ClearAfter::Hours24 => Phrase::After24Hours,
            ClearAfter::Days3 => Phrase::After3Days,
        }
    }

    /// How long it lasts, in seconds; none for never.
    const fn seconds(self) -> Option<i64> {
        const MINUTE: i64 = 60;
        const HOUR: i64 = 60 * MINUTE;
        match self {
            ClearAfter::Never => None,
            ClearAfter::Minutes15 => Some(15 * MINUTE),
            ClearAfter::Minutes30 => Some(30 * MINUTE),
            ClearAfter::Hour1 => Some(HOUR),
            ClearAfter::Hours3 => Some(3 * HOUR),
            ClearAfter::Hours4 => Some(4 * HOUR),
            ClearAfter::Hours8 => Some(8 * HOUR),
            ClearAfter::Hours24 => Some(24 * HOUR),
            ClearAfter::Days3 => Some(72 * HOUR),
        }
    }

    /// When a status set at `now` (seconds since the epoch) clears; none for never.
    pub fn until(self, now: i64) -> Option<i64> {
        self.seconds().map(|seconds| now.saturating_add(seconds))
    }

    /// The choice a status that clears at `until` stands for at `now`, as Fluxer reads it: never for none, else the
    /// shortest that lasts at least what is left of it, give or take a minute, and the longest past them all. A status
    /// already gone, or none, starts at the default.
    fn standing_for(until: Option<Option<i64>>, now: i64) -> ClearAfter {
        const TOLERANCE: i64 = 60;
        match until {
            None => ClearAfter::default(),
            Some(None) => ClearAfter::Never,
            Some(Some(until)) if until <= now => ClearAfter::default(),
            Some(Some(until)) => {
                let left = until - now;
                ClearAfter::ALL
                    .into_iter()
                    .find(|after| after.seconds().is_some_and(|lasts| left <= lasts + TOLERANCE))
                    .or(ClearAfter::ALL.last().copied())
                    .unwrap_or_default()
            }
        }
    }
}

/// What is done in the custom status dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomMessage {
    /// The words, as typed: taken only while they hold no more than the most a status says.
    Typed(String),
    /// An emoji picked, which closes the picker; none takes the emoji away. A picker's cell is made one by [`picked_emoji`].
    Emoji(Option<Reacted>),
    /// The emoji button: the picker opens, or closes while it is open.
    PickEmoji,
    /// The picker's search, as typed.
    Query(String),
    /// A tab of the picker pressed: its list scrolls to the section, the search cleared.
    Section(PickerSection),
    /// The picker's list scrolled so that this section is in view.
    InView(PickerSection),
    /// The field's clear button: the words and the emoji go, and the dialog stays.
    Clear,
    /// The "Clear after" field pressed: its menu opens, or closes while it is open.
    ClearAfterMenu,
    /// The "Clear after" menu closed by a press outside it or Escape.
    ClearAfterDismissed,
    /// A "Clear after" choice, which closes its menu.
    ClearAfter(ClearAfter),
    /// "Update my status": the draft is asked of the server, and the dialog closes.
    Save,
}

/// Where a draft stands after a message.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The dialog stays open, as the draft now is.
    Editing,
    /// The draft is to be saved.
    Saving,
}

/// What hangs open from the dialog, one at a time.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Hanging {
    /// The emoji picker: its search and the section in view.
    Picker(Picking),
    /// The menu of "Clear after".
    ClearAfter,
}

/// A custom status being written: its words and emoji, how long it lasts, and its emoji picker or its "Clear after"
/// menu while one is open. The end
/// each choice names is counted from the moment the dialog opened, so it stands still while the dialog is open; the
/// end saved is counted from the moment it is saved, as Fluxer's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomDraft {
    words: String,
    emoji: Option<Reacted>,
    clear: ClearAfter,
    hanging: Option<Hanging>,
    opened: i64,
}

impl CustomDraft {
    /// A draft opened at `opened` (seconds since the epoch) that starts as `current`, the status set now, if one is:
    /// its words, its emoji, and the choice that stands for what is left of it; else empty, lasting the default.
    pub(crate) fn new(current: Option<&Worded>, opened: i64) -> CustomDraft {
        CustomDraft {
            words: current.and_then(Worded::words).unwrap_or_default().to_owned(),
            emoji: current.and_then(Worded::emoji).cloned(),
            clear: ClearAfter::standing_for(current.map(Worded::until), opened),
            hanging: None,
            opened,
        }
    }

    /// When `after` ends, counted from the moment the dialog opened; none for never.
    pub fn ends(&self, after: ClearAfter) -> Option<i64> {
        after.until(self.opened)
    }

    /// The words as typed.
    pub fn words(&self) -> &str {
        &self.words
    }

    /// The emoji picked.
    pub fn emoji(&self) -> Option<&Reacted> {
        self.emoji.as_ref()
    }

    /// How long the status lasts.
    pub fn clear_after(&self) -> ClearAfter {
        self.clear
    }

    /// Whether the emoji picker is open.
    pub fn picking(&self) -> bool {
        self.picker().is_some()
    }

    /// The emoji picker while it is open: its search and the section in view, as the composer's and a message's is.
    pub fn picker(&self) -> Option<&Picking> {
        match &self.hanging {
            Some(Hanging::Picker(picker)) => Some(picker),
            Some(Hanging::ClearAfter) | None => None,
        }
    }

    /// Whether the menu of "Clear after" is open.
    pub fn choosing_clear_after(&self) -> bool {
        self.hanging == Some(Hanging::ClearAfter)
    }

    /// The emoji picker, to act on while it is open.
    fn picker_mut(&mut self) -> Option<&mut Picking> {
        match &mut self.hanging {
            Some(Hanging::Picker(picker)) => Some(picker),
            Some(Hanging::ClearAfter) | None => None,
        }
    }

    /// Whether the draft holds words or an emoji, which the field's clear button then offers to take away.
    pub fn holds_any(&self) -> bool {
        !self.words.trim().is_empty() || self.emoji.is_some()
    }

    /// The field's count: the characters typed of the most it takes.
    pub fn length(&self) -> Sentence {
        let count = u32::try_from(self.words.chars().count()).unwrap_or(u32::MAX);
        Sentence::StatusLength { count, most: u32::try_from(MAX_STATUS_WORDS_CHARS).unwrap_or(u32::MAX) }
    }

    /// Takes what was done; whether the draft is to be saved.
    pub(crate) fn take(&mut self, message: CustomMessage) -> Outcome {
        match message {
            CustomMessage::Typed(typed) => {
                if typed.chars().count() <= MAX_STATUS_WORDS_CHARS {
                    self.words = typed;
                }
            }
            CustomMessage::Emoji(emoji) => {
                self.emoji = emoji;
                self.hanging = None;
            }
            CustomMessage::PickEmoji => {
                self.hanging =
                    if self.picking() { None } else { Some(Hanging::Picker(Picking::opened(PickFor::Status))) };
            }
            CustomMessage::Query(query) => {
                if let Some(picker) = self.picker_mut() {
                    picker.search(query);
                }
            }
            CustomMessage::Section(section) => {
                if let Some(picker) = self.picker_mut() {
                    picker.jump_to(section);
                }
            }
            CustomMessage::InView(section) => {
                if let Some(picker) = self.picker_mut() {
                    picker.in_view(section);
                }
            }
            CustomMessage::Clear => {
                self.words.clear();
                self.emoji = None;
                self.hanging = None;
            }
            CustomMessage::ClearAfterMenu => {
                self.hanging = if self.choosing_clear_after() { None } else { Some(Hanging::ClearAfter) };
            }
            CustomMessage::ClearAfterDismissed => {
                if self.choosing_clear_after() {
                    self.hanging = None;
                }
            }
            CustomMessage::ClearAfter(clear) => {
                self.clear = clear;
                self.hanging = None;
            }
            CustomMessage::Save => return Outcome::Saving,
        }
        Outcome::Editing
    }

    /// The status the draft asks for when saved at `now`: the words trimmed, the emoji, and its end counted from `now`;
    /// none, which clears the status, while it holds neither.
    pub(crate) fn status(&self, now: i64) -> Option<Worded> {
        let words = self.words.trim();
        Worded::kept((!words.is_empty()).then(|| words.to_owned()), self.emoji.clone(), self.clear.until(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{ADA, Clock, WALL, chatting, member, sends, wire};
    use crate::window::{Ask, Message, PersonCardPick, PersonFrom, Window};
    use std::time::Instant;

    const OWLS_WORDS: &str = "Gone fishing";

    fn unicode(emoji: &str) -> Reacted {
        Reacted::Unicode(emoji.into())
    }

    /// Ada's own popover open on the account bar, the dialog opened from its Custom status row.
    fn dialog_open(clock: &Clock) -> (Window, crate::place::PlaceId) {
        let (mut window, owls) = chatting(clock);
        crate::harness::people_listed(&mut window, clock, owls);
        let today = chat::local(WALL, &chat::TimeZone::UTC).map(|at| at.date()).unwrap();
        window.update(Message::Today(today), clock.at());
        window.update(Message::Person(owls, member(ADA), PersonFrom::AccountBar), clock.at());
        window.update(Message::PersonCardPick(PersonCardPick::CustomStatus), clock.at());
        (window, owls)
    }

    fn asked(todo: &[Ask], status: Option<&wire::CustomStatus>) -> bool {
        todo.iter().any(
            |done| matches!(done, Ask::At(_, ask) if sends(ask, wire::SetCustomStatus { status: status.cloned() })),
        )
    }

    #[test]
    fn the_draft_holds_128_characters() {
        let mut draft = CustomDraft::new(None, WALL);
        let full = "x".repeat(MAX_STATUS_WORDS_CHARS);
        assert_eq!(draft.take(CustomMessage::Typed(full.clone())), Outcome::Editing);
        assert_eq!(draft.words(), full);
        assert_eq!(draft.length(), Sentence::StatusLength { count: 128, most: 128 });
        draft.take(CustomMessage::Typed(format!("{full}x")));
        assert_eq!(draft.words(), full, "the field refuses the 129th character and keeps what it held");
        let wide = "é".repeat(MAX_STATUS_WORDS_CHARS);
        draft.take(CustomMessage::Typed(wide.clone()));
        assert_eq!(draft.words(), wide, "characters are counted, not bytes");
    }

    #[test]
    fn clear_after_offers_3_days_and_starts_at_24_hours() {
        assert_eq!(ClearAfter::default(), ClearAfter::Hours24);
        assert_eq!(CustomDraft::new(None, WALL).clear_after(), ClearAfter::Hours24);
        assert_eq!(ClearAfter::ALL.last(), Some(&ClearAfter::Days3));
        assert_eq!(ClearAfter::Days3.until(WALL), Some(WALL + proto::rules::MAX_CUSTOM_STATUS_FOR));
        assert_eq!(ClearAfter::Never.until(WALL), None);
        assert_eq!(ClearAfter::Minutes15.until(WALL), Some(WALL + 900));
        let words = words::Words::english();
        let named: Vec<_> = ClearAfter::ALL.map(|after| words.phrase(after.phrase()).into_owned()).to_vec();
        assert_eq!(
            named,
            [
                "Don't clear",
                "15 minutes",
                "30 minutes",
                "1 hour",
                "3 hours",
                "4 hours",
                "8 hours",
                "24 hours",
                "3 days"
            ]
        );
    }

    #[test]
    fn the_ends_named_stand_still_and_the_saved_end_counts_from_the_save() {
        let clock = Clock(Instant::now());
        let (mut window, _) = dialog_open(&clock);
        let ends = |window: &Window| {
            window.custom_status_dialog().unwrap().options.iter().map(|option| option.ends).collect::<Vec<_>>()
        };
        let before = ends(&window);
        let mut later = clock.at();
        later.wall += 1_800;
        window.update(Message::CustomStatus(CustomMessage::PickEmoji), later);
        assert_eq!(ends(&window), before, "the clock moving does not move a choice's end");
        window.update(Message::CustomStatus(CustomMessage::Typed(OWLS_WORDS.into())), later);
        window.update(Message::CustomStatus(CustomMessage::ClearAfter(ClearAfter::Minutes15)), later);
        let todo = window.update(Message::CustomStatus(CustomMessage::Save), later);
        let status = wire::CustomStatus { words: Some(OWLS_WORDS.into()), emoji: None, until: Some(later.wall + 900) };
        assert!(asked(&todo, Some(&status)), "15 minutes from the save, not from the opening, long past: {todo:?}");
    }

    #[test]
    fn clear_after_starts_where_the_status_set_now_ends() {
        let set = |until: Option<i64>| Worded::kept(Some(OWLS_WORDS.into()), None, until);
        let starts = |until: Option<i64>| CustomDraft::new(set(until).as_ref(), WALL).clear_after();
        assert_eq!(starts(None), ClearAfter::Never, "a status with no end");
        assert_eq!(starts(Some(WALL + 600)), ClearAfter::Minutes15, "10 minutes left");
        assert_eq!(starts(Some(WALL + 960)), ClearAfter::Minutes15, "16 minutes left, within a minute of 15");
        assert_eq!(starts(Some(WALL + 2 * 3_600)), ClearAfter::Hours3);
        assert_eq!(starts(Some(WALL + 10 * 24 * 3_600)), ClearAfter::Days3, "past every choice: the longest");
        assert_eq!(CustomDraft::new(None, WALL).clear_after(), ClearAfter::Hours24, "no status: the default");
        let draft = CustomDraft::new(set(Some(WALL + 600)).as_ref(), WALL);
        assert_eq!((draft.words(), draft.emoji()), (OWLS_WORDS, None), "its words carried");
    }

    #[test]
    fn an_empty_draft_clears() {
        let mut draft = CustomDraft::new(None, WALL);
        draft.take(CustomMessage::Typed("  ".into()));
        assert_eq!(draft.status(WALL), None, "blank words are none");
        draft.take(CustomMessage::Emoji(Some(unicode("🎣"))));
        assert!(draft.status(WALL).is_some_and(|status| status.words().is_none() && status.emoji().is_some()));
        draft.take(CustomMessage::Clear);
        assert_eq!((draft.words(), draft.emoji(), draft.holds_any()), ("", None, false));
        assert_eq!(draft.status(WALL), None);
    }

    #[test]
    fn the_preview_card_shows_the_username_and_no_member_since_roles_or_message() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = dialog_open(&clock);
        let profile = wire::Profile { member_since: Some(WALL), ..Default::default() };
        let told = crate::place::PeopleMessage::Profile { user_id: member(ADA), answer: Ok(profile) };
        window.update(Message::At(owls, crate::place::Message::People(told)), clock.at());
        let card = window.custom_status_dialog().expect("the dialog").card;
        assert_eq!((card.foot, card.roles), (None, None), "no Message and no roles");
        assert!(card.username.is_some() && card.username.as_deref() == window.places()[0].identity());
        assert!(
            matches!(card.profile, crate::CardProfile::Shown { member_since: None, .. }),
            "no Member since: {:?}",
            card.profile
        );
    }

    #[test]
    fn clear_afters_menu_opens_from_its_field_and_a_choice_or_a_press_outside_closes_it() {
        let mut draft = CustomDraft::new(None, WALL);
        draft.take(CustomMessage::ClearAfterMenu);
        assert!(draft.choosing_clear_after(), "the field opens its menu");
        draft.take(CustomMessage::ClearAfter(ClearAfter::Hour1));
        assert_eq!(
            (draft.choosing_clear_after(), draft.clear_after()),
            (false, ClearAfter::Hour1),
            "a choice closes it"
        );
        draft.take(CustomMessage::ClearAfterMenu);
        draft.take(CustomMessage::ClearAfterDismissed);
        assert!(!draft.choosing_clear_after(), "a press outside closes it");
        draft.take(CustomMessage::ClearAfterMenu);
        draft.take(CustomMessage::PickEmoji);
        assert!(draft.picking() && !draft.choosing_clear_after(), "one hangs open at a time");
        draft.take(CustomMessage::ClearAfterDismissed);
        assert!(draft.picking(), "the menu's dismissal leaves the picker open");
    }

    #[test]
    fn the_emoji_picker_opens_closes_and_closes_when_an_emoji_is_picked() {
        let mut draft = CustomDraft::new(None, WALL);
        draft.take(CustomMessage::PickEmoji);
        assert!(draft.picking());
        draft.take(CustomMessage::PickEmoji);
        assert!(!draft.picking());
        draft.take(CustomMessage::PickEmoji);
        draft.take(CustomMessage::Emoji(Some(unicode("🎣"))));
        assert!(!draft.picking() && draft.emoji().is_some());
    }

    #[test]
    fn the_emoji_picker_is_the_discussions_with_its_own_search_and_section() {
        let mut draft = CustomDraft::new(None, WALL);
        draft.take(CustomMessage::Query("dice".into()));
        assert!(draft.picker().is_none(), "nothing to search while it is shut");
        draft.take(CustomMessage::PickEmoji);
        let open = draft.picker().expect("open");
        assert_eq!(
            (&open.target, open.query.as_str(), open.section, open.jump),
            (&PickFor::Status, "", PickerSection::Recent, 0)
        );
        draft.take(CustomMessage::Query("dice".into()));
        draft.take(CustomMessage::Section(PickerSection::Server));
        let open = draft.picker().expect("open");
        assert_eq!(
            (open.query.as_str(), open.section, open.jump),
            ("", PickerSection::Server, 1),
            "a tab clears the search"
        );
        draft.take(CustomMessage::Query("x".repeat(500)));
        assert_eq!(draft.picker().map(|open| open.query.as_str()), Some(""), "no emoji has a name that long");
        draft.take(CustomMessage::InView(PickerSection::Recent));
        assert_eq!(draft.picker().map(|open| open.section), Some(PickerSection::Recent));
    }

    #[test]
    fn a_pickers_cell_becomes_the_statuss_emoji() {
        assert_eq!(picked_emoji(&ReactionEmoji::Unicode("🎣".into())), unicode("🎣"));
        let id = chat::EmojiId::parse("e1").expect("an id");
        assert_eq!(picked_emoji(&ReactionEmoji::Custom(id)), Reacted::Custom("e1".into()));
    }

    #[test]
    fn update_my_status_sends_trimmed_words_until_clear_after() {
        let clock = Clock(Instant::now());
        let (mut window, _) = dialog_open(&clock);
        assert!(matches!(window.dialog().map(crate::Dialog::asking), Some(crate::Asking::CustomStatus(_))));
        window.update(Message::CustomStatus(CustomMessage::Typed(format!("  {OWLS_WORDS} "))), clock.at());
        window.update(Message::CustomStatus(CustomMessage::ClearAfter(ClearAfter::Hours4)), clock.at());
        let todo = window.update(Message::CustomStatus(CustomMessage::Save), clock.at());
        let status = wire::CustomStatus { words: Some(OWLS_WORDS.into()), emoji: None, until: Some(WALL + 4 * 3_600) };
        assert!(asked(&todo, Some(&status)), "{todo:?}");
        assert!(window.dialog().is_none(), "the dialog closes");
    }

    #[test]
    fn saving_an_empty_draft_clears_the_status() {
        let clock = Clock(Instant::now());
        let (mut window, _) = dialog_open(&clock);
        window.update(Message::CustomStatus(CustomMessage::Typed("   ".into())), clock.at());
        let todo = window.update(Message::CustomStatus(CustomMessage::Save), clock.at());
        assert!(asked(&todo, None), "{todo:?}");
        assert!(window.dialog().is_none());
    }
}
