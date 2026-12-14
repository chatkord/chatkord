//! Duplicating a channel in a dialog: a name asked, then the channel's overwrites read, one like it made in the same
//! category (its address kept), and its overwrites and user limit set on the copy, each failure said in the dialog.

use crate::Asked;
use crate::channel_settings::Mark;
use crate::channel_window::access::overwrite_edit;
use crate::channels::{ChannelProblem, Made, refusal, shape_problem};
use crate::place::ops;
use crate::place::{self, Access, Whom};
use crate::window::{Confirming, DialogMessage, Next};
use proto::chatkord_v1::{EditChannel, LimitChange};
use proto::rules::{ChannelUrl, Grant, Kind, MAX_NAME_CHARS, Overwrite, VoiceLimit, text_shape};
use terms::{CategoryId, ChannelId, LinkError};
use words::{Phrase, Sentence};

/// Where the dialog stands.
#[derive(Debug)]
enum Stage {
    /// A name typed, nothing asked.
    Typing,
    /// The source's overwrites asked.
    Reading,
    /// The copy asked, with the overwrites it takes.
    Making(Vec<Mark>),
}

/// A channel being duplicated: the name of the copy, typed and asked.
#[derive(Debug)]
pub struct Duplicating {
    source: ChannelId,
    kind: Kind,
    source_name: String,
    name: String,
    category: CategoryId,
    url: Option<ChannelUrl>,
    limit: Option<VoiceLimit>,
    private: bool,
    stage: Stage,
    asked: Asked<ChannelProblem>,
}

/// What a channel to duplicate is, as the list holds it.
#[derive(Clone, Debug)]
pub(crate) struct Source {
    pub(crate) id: ChannelId,
    pub(crate) kind: Kind,
    pub(crate) name: String,
    pub(crate) category: CategoryId,
    pub(crate) url: Option<ChannelUrl>,
    pub(crate) limit: Option<VoiceLimit>,
    pub(crate) private: bool,
}

impl Duplicating {
    /// The dialog for `source`, its name filled with the source's.
    pub(crate) fn new(source: Source) -> Duplicating {
        Duplicating {
            name: source.name.clone(),
            source: source.id,
            kind: source.kind,
            source_name: source.name,
            category: source.category,
            url: source.url,
            limit: source.limit,
            private: source.private,
            stage: Stage::Typing,
            asked: Asked::Idle,
        }
    }

    /// The dialog's title.
    pub fn title(&self) -> Phrase {
        Phrase::DuplicateChannel
    }

    /// The label of the name field.
    pub fn label(&self) -> Phrase {
        Phrase::ChannelName
    }

    /// What the empty field shows.
    pub fn placeholder(&self) -> Phrase {
        Phrase::TextChannelExample
    }

    /// The main button's words.
    pub fn action(&self) -> Phrase {
        Phrase::CreateChannel
    }

    /// What the copy takes from its source, said under the field.
    pub fn note(&self) -> Sentence {
        match self.kind {
            Kind::Voice => Sentence::DuplicateVoiceNote(self.source_name.clone()),
            Kind::Text | Kind::Link => Sentence::DuplicateNote(self.source_name.clone()),
        }
    }

    /// The name as it is typed, untrimmed.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the server is being asked.
    pub fn asking(&self) -> bool {
        self.asked.asking()
    }

    /// What is wrong, said under the field: the name as it is typed, else the server's answer.
    pub fn problem(&self) -> Option<ChannelProblem> {
        shape_problem(&self.name).or_else(|| self.asked.refused())
    }

    /// Whether the main button does something now: a name in its bounds, and no answer awaited.
    pub fn ready(&self) -> bool {
        !self.asking() && text_shape(&self.name, MAX_NAME_CHARS).is_ok()
    }

    /// Something typed or asked, which a press outside the dialog must not throw away.
    fn kept(&self) -> bool {
        self.asking() || self.name != self.source_name
    }

    fn typed(&mut self, name: String) {
        if !self.asking() {
            self.name = name;
            self.asked.forget();
        }
    }

    /// The source's overwrites are asked, or nothing when it cannot be now.
    fn ask(&mut self) -> Option<place::Ask> {
        if !self.ready() {
            return None;
        }
        self.stage = Stage::Reading;
        self.asked.ask();
        Some(ops::list_overwrites(self.source.clone()))
    }

    /// The server's word on the overwrites of `channel`: the copy is asked once they are read, born private where its
    /// source is so it is never more open than it, or the dialog says why not. Another channel's is not this one's.
    pub(crate) fn read(
        &mut self,
        channel: &ChannelId,
        answer: Result<&[proto::chatkord_v1::ChannelOverwrite], &LinkError>,
    ) -> Option<place::Ask> {
        if *channel != self.source || !matches!(self.stage, Stage::Reading) {
            return None;
        }
        match answer {
            Ok(told) => {
                let marks = told.iter().filter_map(Mark::read).collect();
                self.stage = Stage::Making(marks);
                let access = self.private.then_some(Access::Private);
                let name = text_shape(&self.name, MAX_NAME_CHARS).ok()?.to_string();
                Some(ops::create_channel(self.kind.wire(), name, &self.category, access, None, self.url.as_ref()))
            }
            Err(refused) => {
                self.stage = Stage::Typing;
                self.asked.answered(Some(refusal(refused, Made::Channel)));
                None
            }
        }
    }

    /// Whether the copy is what is being asked now.
    pub(crate) fn making(&self) -> bool {
        matches!(self.stage, Stage::Making(_)) && self.asking()
    }

    /// Whether the copy is a channel that holds messages, which the window then opens.
    pub(crate) fn opens(&self) -> bool {
        self.kind == Kind::Text
    }

    /// The asks that set the copy `made` as its source is: one `EditChannelAccess` with each target's whole state, and
    /// its user limit.
    pub(crate) fn after_made(&self, made: &ChannelId) -> Vec<place::Ask> {
        let Stage::Making(marks) = &self.stage else { return Vec::new() };
        let mut targets: Vec<(Whom, Vec<(Grant, Overwrite)>)> = Vec::new();
        for mark in marks {
            match targets.iter_mut().find(|(whom, _)| *whom == mark.whom) {
                Some((_, words)) => words.push((mark.word, mark.state)),
                None => targets.push((mark.whom.clone(), vec![(mark.word, mark.state)])),
            }
        }
        let access = (!targets.is_empty()).then(|| {
            let edits = targets.iter().map(|(whom, words)| overwrite_edit(whom, words)).collect();
            ops::edit_channel_access(made.clone(), edits)
        });
        let limit = self.limit.map(|limit| {
            let edit = EditChannel { limit: Some(LimitChange { limit: Some(limit.get()) }), ..Default::default() };
            ops::edit_channel(place::ListKey::Channel(made.clone()), edit)
        });
        access.into_iter().chain(limit).collect()
    }

    /// The server's answer to making the copy: the dialog closes, or says why not.
    pub(crate) fn answered(&mut self, answer: Result<(), &LinkError>) -> Next {
        match answer {
            Ok(()) => Next::Closes,
            Err(refused) => {
                self.stage = Stage::Typing;
                self.asked.answered(Some(refusal(refused, Made::Channel)));
                Next::Stays
            }
        }
    }
}

impl Confirming for Duplicating {
    fn holds_outside(&self) -> bool {
        self.kept()
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Named(typed) => {
                self.typed(typed);
                Next::Stays
            }
            DialogMessage::Confirm => self.ask().map_or(Next::Stays, Next::Asks),
            DialogMessage::Password(_)
            | DialogMessage::Reveal
            | DialogMessage::AlsoDelete
            | DialogMessage::Cancel
            | DialogMessage::Outside
            | DialogMessage::Invite(_)
            | DialogMessage::CopyTemporary
            | DialogMessage::SetUp(_)
            | DialogMessage::Making(_)
            | DialogMessage::Profile(_)
            | DialogMessage::Attachment(_)
            | DialogMessage::Colour(_)
            | DialogMessage::Remove => Next::Stays,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, channel_id, holding, refused, tell, wire};
    use crate::place::{Lobby, PlaceId};
    use crate::window::{Asking, Dialog, Window};
    use crate::{Ask, DialogMessage, WindowMessage as Message};
    use proto::chatkord_v1::{
        CategorySummary, ChannelKind, ChannelOverwrite, ChannelSummary, ChannelsSummary, ErrorCode, OverwriteState,
        channel_overwrite,
    };
    use proto::rules::Grants;
    use std::time::Instant;

    fn manager(clock: &Clock) -> (Window, PlaceId) {
        holding(clock, [Grant::ManageChannel, Grant::ManageRoles].into_iter().collect::<Grants>())
    }

    fn duplicating(window: &Window) -> &Duplicating {
        match window.dialog().map(Dialog::asking) {
            Some(Asking::Duplicate(duplicating)) => duplicating,
            other => panic!("not duplicating: {other:?}"),
        }
    }

    fn open_for(window: &mut Window, clock: &Clock, id: PlaceId, channel: &str) {
        let key = place::ListKey::Channel(channel_id(channel));
        window.update(Message::ListMenu(id, key.clone()), clock.at());
        window.update(Message::ListPick(id, key, crate::ListPick::Duplicate), clock.at());
    }

    fn source(kind: Kind) -> Source {
        Source {
            id: channel_id("lounge"),
            kind,
            name: "Lounge".into(),
            category: terms::CategoryId::parse("chat").unwrap(),
            url: None,
            limit: VoiceLimit::of(8),
            private: false,
        }
    }

    fn mods_may_speak() -> ChannelOverwrite {
        ChannelOverwrite {
            whom: Some(channel_overwrite::Whom::RoleId("mods".into())),
            word: Grant::Speak.word().into(),
            state: OverwriteState::Allow.into(),
        }
    }

    #[test]
    fn a_channels_menu_offers_duplicate_after_edit_channel_to_whoever_manages_channels_alone() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        let key = place::ListKey::Channel(channel_id("lounge"));
        window.update(Message::ListMenu(owls, key), clock.at());
        let picks: Vec<_> = window.list_menu().expect("the menu").items.iter().map(|item| item.pick).collect();
        let edit = picks.iter().position(|pick| *pick == crate::ListPick::EditChannel).expect("edit");
        assert_eq!(picks[edit + 1], crate::ListPick::Duplicate);
        let (mut member, owls) = holding(&clock, Grants::default());
        member.update(Message::ListMenu(owls, place::ListKey::Channel(channel_id("lounge"))), clock.at());
        let picks: Vec<_> = member.list_menu().expect("the menu").items.iter().map(|item| item.pick).collect();
        assert!(!picks.contains(&crate::ListPick::Duplicate));
    }

    #[test]
    fn the_dialog_starts_from_the_name_it_copies_and_says_what_the_copy_keeps_by_kind() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open_for(&mut window, &clock, owls, "general");
        let text = duplicating(&window);
        assert_eq!(
            (text.name(), text.title(), text.action()),
            ("general", Phrase::DuplicateChannel, Phrase::CreateChannel)
        );
        assert_eq!(text.note().in_english(), "The new channel will reuse the permissions from #general.");
        window.update(Message::Dialog(DialogMessage::Cancel), clock.at());
        open_for(&mut window, &clock, owls, "lounge");
        assert_eq!(
            duplicating(&window).note().in_english(),
            "The new voice channel will reuse the permissions and user limit from #Lounge."
        );
    }

    #[test]
    fn a_name_is_asked_then_the_overwrites_read_then_the_copy_made_in_the_same_category_then_set_like_its_source() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open_for(&mut window, &clock, owls, "lounge");
        window.update(Message::Dialog(DialogMessage::Named("Movie night".into())), clock.at());
        let todo = window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(_, ask)]
                if matches!(ask.op(), Some(crate::harness::Body::ListChannelOverwrites(read)) if read.channel_id == "lounge")),
            "{todo:?}"
        );
        assert!(duplicating(&window).asking(), "the button waits");
        let told =
            place::ServerMessage::Overwrites { channel: channel_id("lounge"), listed: Ok(vec![mods_may_speak()]) };
        let todo = tell(&mut window, &clock, owls, place::Message::Server(told));
        assert!(
            matches!(&todo[..], [Ask::At(_, ask)]
                if matches!(ask.op(), Some(crate::harness::Body::ChannelCreate(made))
                    if made.name == "Movie night" && made.category_id == "chat" && made.access.is_none()
                        && made.kind == i32::from(ChannelKind::Voice))),
            "{todo:?}"
        );
        let voice = |id: &str, name: &str| ChannelSummary {
            channel_id: id.into(),
            name: name.into(),
            kind: ChannelKind::Voice.into(),
            timeline_id: format!("t-{id}"),
            category_id: Some("chat".into()),
            ..Default::default()
        };
        let text = ChannelSummary { kind: ChannelKind::Text.into(), ..voice("general", "general") };
        let made = ChannelsSummary {
            channels: vec![text, voice("lounge", "Lounge"), voice("movie", "Movie night")],
            version: 1,
            categories: vec![CategorySummary { category_id: "chat".into(), name: "Chat".into(), position: 0 }],
            ..Default::default()
        };
        let todo = tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::ChannelCreated(Ok(made))));
        assert!(window.dialog().is_none(), "the dialog closes");
        assert!(
            matches!(&todo[..], [Ask::At(_, ask)]
                if matches!(ask.op(), Some(crate::harness::Body::EditChannelAccess(set))
                    if set.channel_id == "movie"
                        && matches!(&set.edits[..], [edit] if edit.whom == Some(wire::overwrite_edit::Whom::RoleId("mods".into()))
                            && edit.words.iter().any(|word| word.word == Grant::Speak.word()
                                && word.state == i32::from(OverwriteState::Allow))))),
            "{todo:?}"
        );
        let Some(Lobby::Ready(listed)) = window.open().unwrap().lobby() else { panic!("listed") };
        assert!(listed.find(&channel_id("movie")).is_some(), "the list shows it");
    }

    #[test]
    fn a_text_copy_is_opened_once_it_is_made() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open_for(&mut window, &clock, owls, "general");
        window.update(Message::Dialog(DialogMessage::Named("notes".into())), clock.at());
        window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        let told = place::ServerMessage::Overwrites { channel: channel_id("general"), listed: Ok(Vec::new()) };
        let todo = tell(&mut window, &clock, owls, place::Message::Server(told));
        assert!(
            matches!(&todo[..], [Ask::At(_, ask)] if matches!(ask.op(), Some(crate::harness::Body::ChannelCreate(_)))),
            "{todo:?}"
        );
        let text = |id: &str| ChannelSummary {
            channel_id: id.into(),
            name: id.into(),
            kind: ChannelKind::Text.into(),
            timeline_id: format!("t-{id}"),
            category_id: Some("chat".into()),
            ..Default::default()
        };
        let made = ChannelsSummary {
            channels: vec![text("general"), text("notes")],
            version: 1,
            categories: vec![CategorySummary { category_id: "chat".into(), name: "Chat".into(), position: 0 }],
            ..Default::default()
        };
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::ChannelCreated(Ok(made))));
        let open = window.open().and_then(|place| place.discussion()).and_then(|open| open.owner.channel().cloned());
        assert_eq!(open, Some(channel_id("notes")), "the copy is opened");
    }

    #[test]
    fn a_refusal_to_read_the_overwrites_stays_in_the_dialog_and_nothing_is_made() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = manager(&clock);
        open_for(&mut window, &clock, owls, "lounge");
        window.update(Message::Dialog(DialogMessage::Confirm), clock.at());
        let told = place::ServerMessage::Overwrites {
            channel: channel_id("lounge"),
            listed: Err(refused(ErrorCode::NotAuthorized)),
        };
        let todo = tell(&mut window, &clock, owls, place::Message::Server(told));
        assert!(todo.is_empty(), "{todo:?}");
        let open = duplicating(&window);
        assert_eq!((open.asking(), open.problem()), (false, Some(ChannelProblem::NotAllowed)));
        assert!(open.ready(), "it may be asked again");
    }

    #[test]
    fn another_channels_overwrites_are_not_the_copys() {
        let mut open = Duplicating::new(source(Kind::Voice));
        assert!(open.ask().is_some());
        assert!(open.read(&channel_id("general"), Ok(&[])).is_none());
        assert!(open.asking(), "still waiting for its own");
    }

    #[test]
    fn a_private_source_is_copied_born_private_so_a_failure_leaves_it_never_more_open() {
        let mut open = Duplicating::new(Source { private: true, ..source(Kind::Voice) });
        open.ask();
        let made = open.read(&channel_id("lounge"), Ok(&[mods_may_speak()]));
        assert!(
            matches!(&made, Some(ask) if matches!(ask.op(), Some(crate::harness::Body::ChannelCreate(made))
                if made.access == Some(i32::from(wire::ChannelAccess::Private)))),
            "{made:?}"
        );
    }

    #[test]
    fn a_voice_copy_takes_its_sources_user_limit_and_a_link_copy_its_address() {
        let mut voice = Duplicating::new(source(Kind::Voice));
        voice.ask();
        voice.read(&channel_id("lounge"), Ok(&[]));
        let after = voice.after_made(&channel_id("movie"));
        assert!(matches!(&after[..], [ask] if sends_limit(ask)), "{after:?}");
        let url = ChannelUrl::parse("https://example.invalid/docs").unwrap();
        let mut link = Duplicating::new(Source { kind: Kind::Link, limit: None, url: Some(url), ..source(Kind::Link) });
        link.ask();
        let made = link.read(&channel_id("lounge"), Ok(&[]));
        assert!(
            matches!(&made, Some(ask) if matches!(ask.op(), Some(crate::harness::Body::ChannelCreate(made))
                if made.url.as_deref() == Some("https://example.invalid/docs"))),
            "{made:?}"
        );
        assert!(link.after_made(&channel_id("movie")).is_empty(), "no limit, no overwrites: nothing to set");
    }

    fn sends_limit(ask: &place::Ask) -> bool {
        matches!(ask.op(), Some(crate::harness::Body::EditChannel(edit))
            if edit.which == Some(wire::edit_channel::Which::ChannelId("movie".into()))
                && edit.limit == Some(LimitChange { limit: Some(8) }))
    }
}
