//! A person's popover, one model whatever opened it (a row of the members column, a seat in the side pane, a card in
//! a call, a message's author, the account bar): their name and colour, their status, every role they hold but the
//! default, an administrator's part on someone below it in a call, in that call or not, and on the account's own
//! opened from its bar, the status menu.

use super::*;
use crate::place::Moderation;
use crate::place::ProfileState;
use crate::place::ops;
use crate::status::{StatusMenu, StatusMessage, StatusWord, opens};
use proto::rules::Colour;
use proto::status::{Choice, Chosen};

/// Where a person's popover was opened, which is where it is drawn beside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PersonFrom {
    /// A row of the members column: to its left.
    Members,
    /// A seat under a voice channel in the side pane: to its right.
    Seat,
    /// A card in a call.
    Card,
    /// The author's name or picture at the head of this message: under the name.
    Author(chat::MessageId),
    /// A mention of them, or their name in a role's list: at the press.
    Press,
    /// The account bar at the pane's foot, where the account's own picture and name are: above it.
    AccountBar,
}

/// A person's popover, open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PersonOpen {
    /// The server they are a member of.
    pub place: PlaceId,
    /// Who they are.
    pub user_id: MemberId,
    /// Where it was opened.
    pub from: PersonFrom,
    /// The status menu's row whose durations are open; none while none is.
    pub picking: Option<Choice>,
    /// The note being written on the mobile sheet, which the sheet's closing puts away; none while none is.
    pub noting: Option<super::dialog::Profiling>,
}

/// A role a person holds, as their popover shows it: a badge.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoleBadge {
    /// The role's name.
    pub name: String,
    /// Its colour's dot; none for a role with no colour, whose badge has no dot.
    pub colour: Option<Colour>,
}

/// What an administrator may do to the person, as their popover offers it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AdminPart {
    /// Server mute (`Mute(true)`), or its undo (`Mute(false)`) while they are muted so.
    pub mute: Moderation,
    /// Server deafen (`Deafen(true)`), or its undo while they are deafened so; none of a server that does not offer it.
    pub deafen: Option<Moderation>,
    /// Take out of voice.
    pub take_out: Moderation,
}

/// How wide a name may be before its size shrinks, in the card's own pixels: a name of `n` characters is drawn
/// `NAME_SIZE_SPAN / n` high, between the least and the most.
const NAME_SIZE_SPAN: f32 = 480.0;
/// The smallest a card's name is drawn.
const NAME_SIZE_LEAST: f32 = 17.0;
/// The largest a card's name is drawn.
const NAME_SIZE_MOST: f32 = 20.0;

/// The card's form: beside what opened it, the account's own over its bar, as a sheet from the bottom of a narrow
/// window, or the account's own as Settings previews it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardForm {
    /// Hung at what opened it.
    Popout,
    /// The account's own, hung over its bar: its username with Copy username, no Member
    /// since and no roles, and its name presses nothing.
    UserArea,
    /// A sheet from the bottom, in the mobile shape.
    Sheet,
    /// The account's own beside its profile form, as the form would save it: no shadow, nothing in it to press.
    Preview,
}

/// The button at a card's foot, and what pressing it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardFoot {
    /// "Message": a conversation with them opens.
    Message,
    /// "Edit profile", on the account's own card: Settings › Profile opens.
    EditProfile,
    /// "Message", shown and not to be pressed: the account's own card previewed, which no one messages.
    MessageWithheld,
}

/// What a part of the open card does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonCardPick {
    /// Their name, their picture, the Note action or "View full profile": their profile opens.
    Profile,
    /// Copy user ID: their id goes on the clipboard.
    CopyUserId,
    /// Copy username, on the account's own over its bar: its username goes on the clipboard.
    CopyUsername,
    /// The button at its foot.
    Foot,
    /// The custom status row of the account's own card: the custom status dialog opens.
    CustomStatus,
    /// The picture atop the You page's card: the "Set status" sheet opens.
    StatusSheet,
    /// The voice channel they are in: it opens, and the popover goes.
    Voice,
    /// The note card of the mobile sheet: the note is written in a sheet of its own.
    Note,
}

/// The voice channel a person is in, as their card says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceActivity {
    /// The channel, which a press opens.
    pub channel: terms::ChannelId,
    /// Its name.
    pub name: String,
}

/// What a card shows of the profile, as far as it was read.
#[derive(Clone, Debug, PartialEq)]
pub enum CardProfile {
    /// Asked, not answered.
    Loading,
    /// Why it could not be had.
    Failed(words::Sentence),
    /// Read.
    Shown {
        /// Their pronouns.
        pronouns: Option<String>,
        /// What they wrote about themselves.
        bio: Option<String>,
        /// Their banner's file, to fetch and draw.
        banner: Option<proto::files::FileId>,
        /// The day they joined, said where the person is; none where the server does not say.
        member_since: Option<words::Sentence>,
    },
}

/// A custom status as the card shows it: words, an emoji, or both.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CustomLine {
    /// What they said.
    pub words: Option<String>,
    /// Their emoji.
    pub emoji: Option<proto::rules::Reacted>,
}

/// The custom status row of the account's own card.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CustomRow {
    /// A status is set: the row shows it, and pressing it opens the dialog on it.
    Set(CustomLine),
    /// None is set: the row offers to set one.
    Offer,
}

/// A person's popover, as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct PersonCard {
    /// Where it is open, and on whom.
    pub open: PersonOpen,
    /// The name others see.
    pub name: String,
    /// The colour they are shown in.
    pub colour: design::PersonColour,
    /// Their status as others are shown it; the account's own invisible choice says so on its own popover.
    pub presence: StatusWord,
    /// The account's status menu, on its own popover opened from its bar.
    pub status: Option<StatusMenu>,
    /// Every role they hold but the default, highest first, each in its colour; none where the card lists no roles:
    /// [`CardForm::UserArea`], the You page and the custom status dialog's preview.
    pub roles: Option<Vec<RoleBadge>>,
    /// The account's username under its name, which [`CardForm::UserArea`], the You page and the custom status
    /// dialog's preview show.
    pub username: Option<String>,
    /// What an administrator may do to them, while this account may; none otherwise.
    pub admin: Option<AdminPart>,
    /// The button at its foot; none where the server has no conversations to open with them.
    pub foot: Option<CardFoot>,
    /// The profile, as far as it was read.
    pub profile: CardProfile,
    /// Their custom status, until it ends; none for none, or before the time is known, and none on the account's own
    /// card, whose row is [`PersonCard::custom_row`].
    pub custom: Option<CustomLine>,
    /// The custom status row of the account's own card: what it shows and offers; none on anyone else's, and on the
    /// card previewed beside a form, which shows the status as `custom`.
    pub custom_row: Option<CustomRow>,
    /// The voice channel they are in now, as the server last said; none where they are in none, and on the card
    /// previewed beside a form.
    pub voice: Option<VoiceActivity>,
    /// This account's private note on them.
    pub note: Option<String>,
    /// The popover is the account's own: its button edits the profile.
    pub own: bool,
    /// The colour they picked, which the header takes; none for one who picked none, whose header is the accent.
    pub accent: Option<Colour>,
    /// How tall their name is drawn, by its length.
    pub name_size: f32,
    /// Where it is drawn.
    pub form: CardForm,
}

/// What the profile form holds that is not saved yet, which the card shown beside it takes in place of what the server
/// last said.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edited {
    /// The display name as typed; empty for the username.
    pub display_name: String,
    /// The pronouns as typed; empty for none.
    pub pronouns: String,
    /// About me as typed; empty for none.
    pub bio: String,
    /// The banner; none for none.
    pub banner: Option<proto::files::FileId>,
    /// The colour picked; none for the id's swatch.
    pub accent: Option<Colour>,
}

impl Edited {
    /// The name the card shows: the typed one, else the username.
    fn name(&self, username: Option<&str>) -> Option<String> {
        let typed = self.display_name.trim();
        if typed.is_empty() { username.map(str::to_owned) } else { Some(typed.to_owned()) }
    }

    /// The pronouns the card shows.
    fn pronouns(&self) -> Option<String> {
        let typed = self.pronouns.trim();
        (!typed.is_empty()).then(|| typed.to_owned())
    }

    /// About me as the card shows it.
    fn bio(&self) -> Option<String> {
        let typed = self.bio.trim();
        (!typed.is_empty()).then(|| typed.to_owned())
    }
}

/// What is done in the sheet the mobile card's note is written in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoteSheetMessage {
    /// The note, as typed.
    Typed(String),
    /// Save: a changed note is kept by the server, and the sheet closes once it is.
    Save,
    /// Back: the sheet closes, and what was typed goes.
    Back,
}

/// The sheet the mobile card's note is written in, as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct NoteSheetView {
    /// Whose note it is.
    pub name: String,
    /// The note as it is written now.
    pub note: String,
    /// Why the server did not keep it.
    pub refused: Option<words::Sentence>,
    /// Save was pressed and the server has not answered.
    pub saving: bool,
}

/// A member's menu, open: their profile, how loud they play here while heard, and their id.
#[derive(Clone, Debug, PartialEq)]
pub struct PersonMenu {
    /// Where it is open, and on whom.
    pub open: PersonOpen,
    /// The name others see.
    pub name: String,
    /// How loud this device plays them, while this account hears them.
    pub volume: Option<choices::Volume>,
    /// This device plays them at no volume, which Mute for me set or the slider reached.
    pub muted: bool,
}

/// What an item of a member's menu does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PersonMenuPick {
    /// Their profile opens.
    Profile,
    /// This device plays them at no volume, or at the volume it was before.
    MuteForMe,
    /// Their id goes on the clipboard.
    CopyUserId,
}

impl Window {
    /// The person's popover open, as drawn; none where it is not, or its person is no longer known.
    pub fn person(&self) -> Option<PersonCard> {
        let Some(menu::Opened::Person(open)) = self.desk.menu.as_ref() else { return None };
        self.card_of(open)
    }

    /// The note sheet over the person's mobile sheet, as drawn; none while none is open.
    pub fn note_sheet(&self) -> Option<NoteSheetView> {
        let Some(menu::Opened::Person(open)) = self.desk.menu.as_ref() else { return None };
        let noting = open.noting.as_ref()?;
        let card = self.card_of(open)?;
        Some(NoteSheetView {
            name: card.name,
            note: noting.note().to_owned(),
            refused: noting.refused().map(words::failure::said),
            saving: noting.saving(),
        })
    }

    /// What is done in the note sheet. One for a sheet no longer open does nothing.
    pub(super) fn on_note_sheet(&mut self, message: NoteSheetMessage) -> Vec<Ask> {
        let Some(menu::Opened::Person(open)) = self.desk.menu.as_mut() else { return Vec::new() };
        let id = open.place;
        let Some(noting) = open.noting.as_mut() else { return Vec::new() };
        match message {
            NoteSheetMessage::Typed(text) => noting.typed(text),
            NoteSheetMessage::Back => open.noting = None,
            NoteSheetMessage::Save => match noting.blurred() {
                Next::Asks(asked) => return vec![Ask::At(id, asked)],
                Next::Stays => open.noting = None,
                Next::Closes
                | Next::Closing(_)
                | Next::Telling(_)
                | Next::Copies(..)
                | Next::Becomes(_)
                | Next::Favourites(_)
                | Next::Done(_) => {}
            },
        }
        Vec::new()
    }

    /// The card a press acts on: the popover or sheet open, else the account's own card the You page shows.
    pub fn shown_card(&self) -> Option<PersonCard> {
        self.person().or_else(|| self.you())
    }

    /// Whose popover is open and from where, without drawing it; none where none is.
    pub fn person_open(&self) -> Option<&PersonOpen> {
        let Some(menu::Opened::Person(open)) = self.desk.menu.as_ref() else { return None };
        Some(open)
    }

    /// The card `open` names, as drawn: one body for the popover and the profile dialog.
    pub(super) fn card_of(&self, open: &PersonOpen) -> Option<PersonCard> {
        self.card_with(open, None)
    }

    /// The account's own card as the open profile form would save it, shown in Settings beside the form; none while no
    /// profile form is open.
    pub fn profile_preview(&self) -> Option<PersonCard> {
        let place = self.account()?;
        let edited = place.account()?.edited();
        let open = PersonOpen {
            place: place.id(),
            user_id: place.me()?.clone(),
            from: PersonFrom::Card,
            picking: None,
            noting: None,
        };
        self.card_with(&open, Some(&edited))
    }

    /// The card `open` names, with what `edited` holds in place of what the server last said of the person.
    fn card_with(&self, open: &PersonOpen, edited: Option<&Edited>) -> Option<PersonCard> {
        let place = self.place(open.place)?;
        let user_id = &open.user_id;
        let named = place.directory().person(user_id);
        let seat = place.lobby().and_then(|lobby| match lobby {
            Lobby::Ready(listed) => listed.voice.iter().find_map(|channel| {
                channel.people.iter().find(|one| one.user_id == *user_id).map(|one| (channel, one))
            }),
            Lobby::Loading | Lobby::Failed(_) => None,
        });
        let seated = seat.map(|(_, one)| one);
        let voice = seat.map(|(channel, _)| VoiceActivity { channel: channel.id.clone(), name: channel.name.clone() });
        // The account's own card stands on what it was told at sign-in, before or without any list naming it.
        let standing = place.standing().filter(|standing| standing.user_id == *user_id);
        let own = standing.is_some();
        let listed = named
            .map(|named| named.name.clone())
            .or_else(|| seated.map(|seat| seat.name.clone()))
            .or_else(|| standing.and(place.shown()).map(str::to_owned));
        let name = edited.and_then(|edited| edited.name(place.identity())).or(listed)?;
        let colour = match edited {
            Some(edited) => edited.accent,
            None => named
                .and_then(|named| named.colour)
                .or_else(|| seated.and_then(|seat| seat.colour))
                .or_else(|| standing.and_then(|standing| standing.colour)),
        };
        let chosen = own.then(|| self.times.wall.and_then(|wall| place.chosen(wall))).flatten();
        let presence = match chosen {
            Some(Chosen { choice: Choice::Invisible, .. }) => StatusWord::Invisible,
            Some(_) | None => StatusWord::of(place.directory().presence(user_id)),
        };
        let status = chosen
            .filter(|_| open.from == PersonFrom::AccountBar)
            .map(|chosen| StatusMenu::of(chosen, open.picking, self.status_ends(chosen)));
        let form = match (edited, self.layout.shape) {
            (Some(_), _) => CardForm::Preview,
            (None, crate::viewport::Shape::Mobile) => CardForm::Sheet,
            (None, crate::viewport::Shape::Desktop) if own && open.from == PersonFrom::AccountBar => CardForm::UserArea,
            (None, crate::viewport::Shape::Desktop) => CardForm::Popout,
        };
        let area = form == CardForm::UserArea;
        let roles = (!area).then(|| {
            place
                .roles_of(user_id)
                .into_iter()
                .map(|role| RoleBadge { name: role.name.clone(), colour: role.colour })
                .collect()
        });
        let admin = place.may_moderate(user_id).then(|| {
            let held = place.held(user_id);
            AdminPart {
                mute: Moderation::Mute(!held.is_some_and(|held| held.muted)),
                deafen: place.deafens_members().then_some(Moderation::Deafen(!held.is_some_and(|held| held.deafened))),
                take_out: Moderation::TakeOut,
            }
        });
        let read = match place.profile(user_id) {
            Some(ProfileState::Shown(read)) => Some(read),
            Some(ProfileState::Failed(_) | ProfileState::Loading) | None => None,
        };
        let profile = match (place.profile(user_id), edited) {
            (_, Some(edited)) => CardProfile::Shown {
                pronouns: edited.pronouns(),
                bio: edited.bio(),
                banner: edited.banner,
                member_since: read.and_then(|read| self.member_since(read)),
            },
            (Some(ProfileState::Shown(read)), None) => CardProfile::Shown {
                pronouns: read.pronouns.clone(),
                bio: read.bio.clone(),
                banner: read.banner.map(|banner| banner.file),
                member_since: self.member_since(read).filter(|_| !area),
            },
            (Some(ProfileState::Failed(failed)), None) => CardProfile::Failed(words::failure::said(failed)),
            (Some(ProfileState::Loading) | None, None) => CardProfile::Loading,
        };
        let custom = self
            .times
            .wall
            .and_then(|wall| place.directory().custom(user_id, wall))
            .map(|worded| CustomLine { words: worded.words().map(str::to_owned), emoji: worded.emoji().cloned() });
        let (custom, custom_row) = match (own && form != CardForm::Preview, custom) {
            (true, Some(line)) => (None, Some(CustomRow::Set(line))),
            (true, None) => (None, Some(CustomRow::Offer)),
            (false, custom) => (custom, None),
        };
        let name_size = (NAME_SIZE_SPAN / name.chars().count() as f32).clamp(NAME_SIZE_LEAST, NAME_SIZE_MOST);
        let foot = match (form, own) {
            (CardForm::Preview, _) => Some(CardFoot::MessageWithheld),
            (CardForm::Popout | CardForm::Sheet | CardForm::UserArea, true) => Some(CardFoot::EditProfile),
            (CardForm::Popout | CardForm::Sheet | CardForm::UserArea, false) => {
                place.offers_conversations().then_some(CardFoot::Message)
            }
        };
        Some(PersonCard {
            open: open.clone(),
            name,
            colour: crate::people::colour_of(user_id, colour),
            presence,
            status,
            roles,
            username: place.identity().filter(|_| area).map(str::to_owned),
            admin,
            foot,
            profile,
            custom,
            custom_row,
            voice: voice.filter(|_| edited.is_none()),
            note: place.note_on(user_id).map(str::to_owned),
            own,
            accent: colour,
            name_size,
            form,
        })
    }

    /// The day `read` says they joined, said where the person is.
    fn member_since(&self, read: &crate::place::MemberProfile) -> Option<words::Sentence> {
        read.member_since
            .and_then(|at| chat::local(at, &self.times.zone))
            .map(|at| words::Sentence::SinceDay(at.date()))
    }

    /// The member's menu open, as drawn; none where it is not, or its person is no longer known.
    pub fn person_menu(&self) -> Option<PersonMenu> {
        let Some(menu::Opened::PersonMenu(open)) = self.desk.menu.as_ref() else { return None };
        let place = self.place(open.place)?;
        let name = place.name_of(&open.user_id)?;
        let volume = place.hears(&open.user_id).then(|| place.volumes().of(&open.user_id, choices::Audio::Voice));
        Some(PersonMenu { open: open.clone(), name, volume, muted: volume.is_some_and(choices::Volume::silent) })
    }

    /// A member's menu pressed where it opens: it opens, or closes when it is open on them already.
    pub(super) fn open_person_menu(&mut self, id: PlaceId, user_id: MemberId) -> Vec<Ask> {
        let same = matches!(&self.desk.menu, Some(menu::Opened::PersonMenu(open)) if open.place == id && open.user_id == user_id);
        let known = self.place(id).is_some_and(|place| place.signed_in() && place.name_of(&user_id).is_some());
        self.desk.role_open = None;
        self.desk.menu = match (same, known) {
            (false, true) => Some(menu::Opened::PersonMenu(PersonOpen {
                place: id,
                user_id,
                from: PersonFrom::Card,
                picking: None,
                noting: None,
            })),
            (true, _) | (false, false) => None,
        };
        self.desk.toast = None;
        Vec::new()
    }

    /// An item of the member's menu: Profile opens their profile, Mute for me goes to the call, Copy user ID goes on
    /// the clipboard. One for a menu no longer open does nothing.
    pub(super) fn person_menu_pick(&mut self, pick: PersonMenuPick, at: Moment) -> Vec<Ask> {
        let Some(menu::Opened::PersonMenu(open)) = self.desk.menu.clone() else { return Vec::new() };
        let (id, user_id) = (open.place, open.user_id);
        match pick {
            PersonMenuPick::Profile => self.open_profile(id, user_id, ProfileFocus::Dialog),
            PersonMenuPick::MuteForMe => {
                let mute = place::CallMessage::MuteForMe(user_id, choices::Audio::Voice);
                self.at(id, place::Message::Call(mute), at)
            }
            PersonMenuPick::CopyUserId => {
                self.desk.menu = None;
                self.copy_user_id(id, &user_id);
                Vec::new()
            }
        }
    }

    /// A part of the open card pressed: Profile opens their profile, Copy user ID copies their id, Copy username the
    /// username it shows, and the foot's button does what [`CardFoot`] says. One for a card no longer shown does
    /// nothing.
    pub(super) fn person_card_pick(&mut self, pick: PersonCardPick, at: Moment) -> Vec<Ask> {
        let Some(card) = self.shown_card() else { return Vec::new() };
        let (id, user_id) = (card.open.place, card.open.user_id);
        match (pick, card.foot) {
            (PersonCardPick::Profile, _) => self.open_profile(id, user_id, ProfileFocus::Dialog),
            (PersonCardPick::CopyUserId, _) => {
                self.copy_user_id(id, &user_id);
                Vec::new()
            }
            (PersonCardPick::CopyUsername, _) => {
                if let Some(username) = card.username {
                    self.desk.copying =
                        Some(Copying { place: Some(id), text: Secret::new(username), what: Copied::Username });
                }
                Vec::new()
            }
            (PersonCardPick::Foot, Some(foot)) => {
                self.desk.menu = None;
                self.foot_pressed(id, user_id, foot, at)
            }
            (PersonCardPick::Foot, None) => Vec::new(),
            (PersonCardPick::CustomStatus, _) => {
                if card.custom_row.is_some() {
                    self.open_custom_status(at)
                } else {
                    Vec::new()
                }
            }
            (PersonCardPick::Voice, _) => match card.voice {
                Some(voice) => {
                    self.desk.menu = None;
                    self.clicked(id, Clicked::Channel(voice.channel), at)
                }
                None => Vec::new(),
            },
            (PersonCardPick::Note, _) => {
                let kept = self.place(id).and_then(|place| place.note_on(&user_id)).map(str::to_owned);
                if let Some(menu::Opened::Person(open)) = self.desk.menu.as_mut()
                    && card.form == CardForm::Sheet
                {
                    open.noting = Some(super::dialog::Profiling::new(user_id, kept, ProfileFocus::Dialog));
                }
                Vec::new()
            }
            (PersonCardPick::StatusSheet, _) => {
                if self.desk.menu.is_none() && self.you().is_some() {
                    self.open_account_menu();
                }
                Vec::new()
            }
        }
    }

    /// The button at the foot of `user_id`'s card or profile pressed.
    pub(super) fn foot_pressed(&mut self, id: PlaceId, user_id: MemberId, foot: CardFoot, at: Moment) -> Vec<Ask> {
        let told = match foot {
            CardFoot::Message => place::Message::Talk(place::TalkMessage::Message(user_id)),
            CardFoot::EditProfile => place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Profile)),
            CardFoot::MessageWithheld => return Vec::new(),
        };
        self.update(Message::At(id, told), at)
    }

    /// `user_id` goes on the clipboard, and a toast says it went.
    pub(super) fn copy_user_id(&mut self, id: PlaceId, user_id: &MemberId) {
        let text = Secret::new(user_id.as_str().to_owned());
        self.desk.copying = Some(Copying { place: Some(id), text, what: Copied::UserId });
    }

    /// A person pressed where they show: their popover opens, or closes when it is open on them already.
    pub(super) fn open_person(&mut self, id: PlaceId, user_id: MemberId, from: PersonFrom) -> Vec<Ask> {
        let same =
            matches!(&self.desk.menu, Some(menu::Opened::Person(open)) if open.place == id && open.user_id == user_id);
        let known = self
            .place(id)
            .filter(|place| place.signed_in())
            .is_some_and(|place| place.directory().person(&user_id).is_some() || place.held(&user_id).is_some());
        self.desk.role_open = None;
        let opened = (!same && known).then_some(PersonOpen { place: id, user_id, from, picking: None, noting: None });
        self.desk.toast = None;
        let ask = opened.as_ref().and_then(|open| self.ask_profile(id, &open.user_id));
        self.desk.menu = opened.map(menu::Opened::Person);
        ask.into_iter().collect()
    }

    /// The profile of `user_id` at `id` asked for unless it is read.
    pub(super) fn ask_profile(&mut self, id: PlaceId, user_id: &MemberId) -> Option<Ask> {
        let place = self.places.iter_mut().find(|place| place.id() == id)?;
        place.ask_profile(user_id).map(|ask| Ask::At(id, ask))
    }

    /// When `chosen` ends, said where the person is; none for a choice with no end, or before the day is known.
    fn status_ends(&self, chosen: Chosen) -> Option<words::Ends> {
        self.ends_at(chosen.until?)
    }

    /// The moment `until` (seconds since the epoch) said where the person is, against the day it is now there; none
    /// before the day is known.
    pub(super) fn ends_at(&self, until: i64) -> Option<words::Ends> {
        Some(words::Ends { at: chat::local(until, &self.times.zone)?, today: self.times.today? })
    }

    /// What the account bar says under the account's name at the server `id`, with its dot.
    pub fn account_line(&self, id: PlaceId) -> Option<StatusWord> {
        self.place(id).map(|place| place.account_line(self.times.wall))
    }

    /// The account's Do not disturb holds on some server now: no chime plays.
    pub(super) fn quiet_anywhere(&self) -> bool {
        self.times.wall.is_some_and(|wall| self.places.iter().any(|place| place.quiet(wall)))
    }

    /// What is done in the account's status menu, or Settings' pointer to it.
    pub(super) fn on_status(&mut self, message: StatusMessage) -> Vec<Ask> {
        match message {
            StatusMessage::Choose => self.choose_status(),
            StatusMessage::Pick(choice) if !opens(choice) => self.set_status(Chosen { choice, until: None }),
            StatusMessage::Pick(choice) => {
                if let Some(menu::Opened::Person(open)) = self.desk.menu.as_mut()
                    && open.from == PersonFrom::AccountBar
                {
                    open.picking = if open.picking == Some(choice) { None } else { Some(choice) };
                }
                Vec::new()
            }
            StatusMessage::For(duration) => {
                let picking = match self.desk.menu.as_ref() {
                    Some(menu::Opened::Person(open)) if open.from == PersonFrom::AccountBar => open.picking,
                    _ => None,
                };
                let (Some(choice), Some(wall)) = (picking, self.times.wall) else { return Vec::new() };
                self.set_status(Chosen { choice, until: duration.until(wall) })
            }
            StatusMessage::ClearCustom => self.clear_custom_status(),
        }
    }

    /// `chosen` asked of the server whose account popover is open, which closes; nothing where none is, or its account
    /// is not signed in.
    fn set_status(&mut self, chosen: Chosen) -> Vec<Ask> {
        let Some(menu::Opened::Person(open)) = self.desk.menu.as_ref() else { return Vec::new() };
        if open.from != PersonFrom::AccountBar {
            return Vec::new();
        }
        let id = open.place;
        if !self.place(id).is_some_and(|place| place.signed_in()) {
            return Vec::new();
        }
        self.desk.menu = None;
        vec![Ask::At(id, ops::set_status(chosen))]
    }

    /// Settings › Notifications' "Choose a status": this device's settings close and the account's own popover opens
    /// on the server the user panel speaks for, from its bar.
    fn choose_status(&mut self) -> Vec<Ask> {
        if self.open_account_menu() {
            self.hardware.device = None;
        }
        Vec::new()
    }

    /// The account's own popover, with its status menu, opened on the server the user panel speaks for; whether it
    /// opened, which it does not where no account is signed in.
    fn open_account_menu(&mut self) -> bool {
        let Some(place) = self.account().filter(|place| place.signed_in()) else { return false };
        let (id, Some(me)) = (place.id(), place.me().cloned()) else { return false };
        self.desk.menu = Some(menu::Opened::Person(PersonOpen {
            place: id,
            user_id: me,
            from: PersonFrom::AccountBar,
            picking: None,
            noting: None,
        }));
        true
    }

    /// The server's answer to a status asked: a refusal is said in a toast.
    pub(super) fn status_set(&mut self, id: PlaceId, answer: &Result<(), LinkError>) -> Vec<Ask> {
        let Err(refused) = answer else { return Vec::new() };
        self.tell(id, Telling::of(design::Status::Danger, words::failure::said(refused)))
    }

    /// An administrator's entry of the open popover: asked of the server, and the popover closes. One the popover no
    /// longer offers (the person or the account's standing changed under it) does nothing.
    pub(super) fn moderate(&mut self, act: Moderation) -> Vec<Ask> {
        let Some(card) = self.person() else { return Vec::new() };
        if !card.admin.is_some_and(|admin| admin.mute == act || admin.deafen == Some(act) || admin.take_out == act) {
            return Vec::new();
        }
        self.desk.menu = None;
        vec![Ask::At(card.open.place, ops::moderate(card.open.user_id, act))]
    }

    /// The server's answer to a moderation: a refusal is said in a toast, where the person cannot see it.
    pub(super) fn moderated(
        &mut self,
        id: PlaceId,
        user_id: &MemberId,
        act: Moderation,
        answer: &Result<(), LinkError>,
    ) -> Vec<Ask> {
        let Err(refused) = answer else { return Vec::new() };
        let name =
            self.place(id).and_then(|place| place.name_of(user_id)).unwrap_or_else(|| user_id.as_str().to_owned());
        let left = matches!(
            refused,
            LinkError::Refused(proto::chatkord_v1::ErrorCode::InvalidRequest | proto::chatkord_v1::ErrorCode::NotFound)
        );
        let said = match (left, act) {
            (true, Moderation::Mute(_)) => Sentence::NotMutedLeft(name),
            (true, Moderation::Deafen(_)) => Sentence::NotDeafenedLeft(name),
            (true, Moderation::TakeOut) => Sentence::NotTakenOutLeft(name),
            (false, _) => words::failure::said(refused),
        };
        self.tell(id, Telling::of(design::Status::Danger, said))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::ADA;
    use crate::harness::{
        ADMIN_PLACE, Clock, default_role_entry, member, placed_holding, refused, role_entry, role_id, tell,
    };
    use crate::harness::{sends, wire};
    use proto::chatkord_v1::{ErrorCode, RoleEntry};
    use proto::rules::{Grants, Place as RolePlace};

    /// Someone in Lounge, which this account is not in, as the server's occupancy says.
    fn seat(user_id: &str, name: &str, at: RolePlace, held: bool) -> place::Occupant {
        place::Occupant {
            user_id: member(user_id),
            name: name.into(),
            colour: None,
            state: State::default(),
            sharing: false,
            camera: false,
            held: choices::Held { muted: held, deafened: false },
            listener: false,
            place: at,
        }
    }

    /// Ada at `at` holding `grants`, in no call, with Bo (a member), Cy (an admin) and Di (the owner) in Lounge.
    fn beside_a_call(clock: &Clock, at: RolePlace, grants: Grants, bo_held: bool) -> (Window, PlaceId) {
        let (mut window, owls) = placed_holding(clock, at, grants);
        let people = vec![
            seat("bo", "Bo", RolePlace::BOTTOM, bo_held),
            seat("cy", "Cy", ADMIN_PLACE, false),
            seat("di", "Di", RolePlace::OWNER, false),
        ];
        let occupancy = place::LobbyMessage::Occupancy { channel_id: crate::harness::channel_id("lounge"), people };
        tell(&mut window, clock, owls, place::Message::Lobby(occupancy));
        (window, owls)
    }

    fn moderates() -> Grants {
        Grants::from_words(&["MODERATE_VOICE"])
    }

    fn open(window: &mut Window, clock: &Clock, owls: PlaceId, who: &str) {
        window.update(Message::Person(owls, member(who), PersonFrom::Seat), clock.at());
    }

    #[test]
    fn a_seat_in_the_pane_outside_the_call_is_moderated_through_the_place_s_ask() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), false);
        assert!(window.open().unwrap().call().is_none(), "this account is in no call");
        open(&mut window, &clock, owls, "bo");
        let card = window.person().expect("Bo's popover");
        // In a call but told no presence: a seat in voice is no presence of its own.
        assert_eq!((card.name.as_str(), card.presence), ("Bo", StatusWord::Offline));
        assert_eq!(
            card.admin,
            Some(AdminPart { mute: Moderation::Mute(true), deafen: None, take_out: Moderation::TakeOut })
        );
        let todo = window.update(Message::Moderate(Moderation::Mute(true)), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(at, ask)]
                if *at == owls && sends(ask, wire::VoiceMuteMember { user_id: "bo".into(), muted: true })),
            "{todo:?}"
        );
        assert!(window.person().is_none(), "the popover closed");
        assert!(window.update(Message::Moderate(Moderation::TakeOut), clock.at()).is_empty(), "nothing is open");

        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), true);
        open(&mut window, &clock, owls, "bo");
        assert_eq!(window.person().and_then(|card| card.admin).map(|admin| admin.mute), Some(Moderation::Mute(false)));
        assert!(window.update(Message::Moderate(Moderation::Mute(true)), clock.at()).is_empty(), "not offered now");
        let todo = window.update(Message::Moderate(Moderation::TakeOut), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(_, ask)] if crate::harness::is(ask, crate::harness::Op::VoiceTakeOut)),
            "{todo:?}"
        );

        for (who, at) in [("cy", ADMIN_PLACE), ("di", ADMIN_PLACE), ("cy", RolePlace::OWNER)] {
            let (mut window, owls) = beside_a_call(&clock, at, moderates(), false);
            open(&mut window, &clock, owls, who);
            let offered = window.person().and_then(|card| card.admin).is_some();
            assert_eq!(offered, at.is_owner() && who == "cy", "{who} for an admin at {at:?}: only below the asker");
        }
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, Grants::default(), false);
        open(&mut window, &clock, owls, "bo");
        assert_eq!(window.person().map(|card| card.admin), Some(None), "no word to act on them");
        open(&mut window, &clock, owls, "bo");
        assert!(window.person().is_none(), "a second press closes it");
    }

    #[test]
    fn the_card_names_the_voice_channel_they_are_in_and_pressing_it_goes_there() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, Grants::default(), false);
        let lounge = crate::harness::channel_id("lounge");
        open(&mut window, &clock, owls, "bo");
        let card = window.person().expect("Bo's popover");
        let voice = card.voice.expect("Bo is in Lounge");
        assert_eq!(voice, VoiceActivity { channel: lounge.clone(), name: "Lounge".into() });
        assert!(window.update(Message::PersonCardPick(PersonCardPick::Voice), clock.at()).len() <= 1);
        assert!(window.person().is_none(), "the popover went");
        assert_eq!(
            window.open().and_then(|place| place.discussion()).map(|open| open.owner.clone()),
            Some(crate::Owner::Channel(lounge))
        );

        assert!(
            window.update(Message::PersonCardPick(PersonCardPick::Voice), clock.at()).is_empty(),
            "no card is open"
        );
    }

    #[test]
    fn the_popover_offers_an_administrator_a_deafen_only_where_the_server_offers_it() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), false);
        open(&mut window, &clock, owls, "bo");
        assert_eq!(window.person().and_then(|card| card.admin).map(|admin| admin.deafen), Some(None), "not offered");
        let offered = place::Message::Server(place::ServerMessage::Serves(
            place::Served::read(&[]).offering(&[wire::Feature::ModeratorDeafen]),
        ));
        tell(&mut window, &clock, owls, offered);
        let deafen = Moderation::Deafen(true);
        assert_eq!(window.person().and_then(|card| card.admin).and_then(|admin| admin.deafen), Some(deafen));
        let todo = window.update(Message::Moderate(deafen), clock.at());
        assert!(
            matches!(&todo[..], [Ask::At(at, ask)] if *at == owls && sends(ask, wire::VoiceDeafenMember {
                user_id: "bo".into(), deafened: true })),
            "{todo:?}"
        );
    }

    #[test]
    fn a_refused_moderation_is_said_in_a_toast() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), false);
        let answered = |act, code| {
            let told = place::ServerMessage::Moderated { user_id: member("bo"), act, answer: Err(refused(code)) };
            Message::At(owls, place::Message::Server(told))
        };
        let toast = |window: &Window| window.toast().map(|toast| toast.said().in_english());
        window.update(answered(Moderation::Mute(true), ErrorCode::NotFound), clock.at());
        assert_eq!(toast(&window).as_deref(), Some("Bo couldn't be muted for everyone: they left the call."));
        window.update(answered(Moderation::TakeOut, ErrorCode::InvalidRequest), clock.at());
        assert_eq!(toast(&window).as_deref(), Some("Bo couldn't be taken out of voice: they left the call."));
        window.update(answered(Moderation::TakeOut, ErrorCode::NotAuthorized), clock.at());
        assert_eq!(toast(&window).as_deref(), Some("Your account may not do that."));
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), false);
        let done = place::ServerMessage::Moderated { user_id: member("bo"), act: Moderation::TakeOut, answer: Ok(()) };
        window.update(Message::At(owls, place::Message::Server(done)), clock.at());
        assert_eq!(toast(&window), None, "the pane shows what went through");
    }

    #[test]
    fn the_popover_names_every_held_known_role_highest_first_the_default_only_alone_and_follows_a_change() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), false);
        let roles = vec![
            RoleEntry { colour: Some("#FF8A5B".into()), ..role_entry("1", "Owner", RolePlace::OWNER, &[]) },
            RoleEntry { colour: Some("#7CB7FF".into()), ..role_entry("2", "Admin", RolePlace::at(10), &[]) },
            RoleEntry { colour: Some("#F2C14E".into()), ..role_entry("3", "Game hosts", RolePlace::at(11), &[]) },
            role_entry("4", "Helpers", RolePlace::at(12), &[]),
            default_role_entry("5", "Member", RolePlace::at(13), &[]),
        ];
        tell(&mut window, &clock, owls, place::Message::Server(place::ServerMessage::RolesListed(Ok(roles))));
        let grace = place::Named {
            name: "grace".into(),
            colour: None,
            roles: ["5", "4", "gone", "3"].into_iter().map(role_id).collect(),
            picture: None,
        };
        let page = place::PeoplePage {
            entries: vec![(member("grace"), grace, proto::status::Shown::Offline.into())],
            next: None,
            presence: 3,
        };
        tell(&mut window, &clock, owls, place::Message::People(place::PeopleMessage::Page(Ok(page))));
        window.update(Message::Person(owls, member("grace"), PersonFrom::Members), clock.at());
        let card = window.person().expect("grace's popover");
        let badges: Vec<(&str, Option<String>)> = card
            .roles
            .iter()
            .flatten()
            .map(|badge| (badge.name.as_str(), badge.colour.map(|colour| colour.to_string())))
            .collect();
        assert_eq!(
            badges,
            [("Game hosts", Some("#F2C14E".to_string())), ("Helpers", None)],
            "the roles' order, not the member's; the default and a role the list does not hold left out"
        );
        assert_eq!((card.presence, card.admin), (StatusWord::Offline, None));
        let raised = place::PeopleMessage::Roles { user_id: member("grace"), roles: vec![role_id("2"), role_id("5")] };
        tell(&mut window, &clock, owls, place::Message::People(raised));
        let online = place::PeopleMessage::Presence {
            generation: 4,
            shown: vec![(member("grace"), proto::status::Shown::Online.into())],
        };
        tell(&mut window, &clock, owls, place::Message::People(online));
        let card = window.person().expect("still open");
        assert_eq!(card.roles.iter().flatten().map(|badge| badge.name.as_str()).collect::<Vec<_>>(), ["Admin"]);
        assert_eq!(card.presence, StatusWord::Online);
        let lowered = place::PeopleMessage::Roles { user_id: member("grace"), roles: vec![role_id("5")] };
        tell(&mut window, &clock, owls, place::Message::People(lowered));
        let card = window.person().expect("still open");
        assert_eq!(card.roles, Some(Vec::new()), "a member holding only the default role holds none on their card");
    }

    #[test]
    fn a_member_pressed_in_the_role_card_opens_their_popover_and_puts_the_card_away() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = beside_a_call(&clock, ADMIN_PLACE, moderates(), false);
        let roles =
            vec![RoleEntry { colour: Some("#F2C14E".into()), ..role_entry("3", "Game hosts", RolePlace::at(11), &[]) }];
        tell(&mut window, &clock, owls, place::Message::Server(place::ServerMessage::RolesListed(Ok(roles))));
        let grace = place::Named { name: "grace".into(), colour: None, roles: vec![role_id("3")], picture: None };
        let page = place::PeoplePage {
            entries: vec![(member("grace"), grace, proto::status::Shown::Offline.into())],
            next: None,
            presence: 3,
        };
        tell(&mut window, &clock, owls, place::Message::People(place::PeopleMessage::Page(Ok(page))));
        window.update(Message::Clicked(owls, Clicked::Role(role_id("3"))), clock.at());
        let shown = window.role_shown().expect("the role card");
        assert_eq!(shown.members, [(member("grace"), "grace".to_string())]);
        window.update(Message::Person(owls, member("grace"), PersonFrom::Press), clock.at());
        assert!(window.role_shown().is_none(), "the card is put away");
        assert!(window.person().is_some(), "the member's popover is open");
    }

    #[test]
    fn the_volume_is_in_the_person_menu_while_heard() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::moderator_in_call(&clock, ADMIN_PLACE, moderates());
        window.update(Message::PersonMenu(owls, member("bo")), clock.at());
        let menu = window.person_menu().expect("Bo's menu");
        assert_eq!((menu.name.as_str(), menu.volume, menu.muted), ("Bo", Some(choices::Volume::FULL), false));
        assert!(window.person().is_none(), "the menu is not the popover");
        window.update(Message::PersonMenu(owls, member("bo")), clock.at());
        assert!(window.person_menu().is_none(), "a second press closes it");
        window.update(Message::PersonMenu(owls, member(ADA)), clock.at());
        assert_eq!(window.person_menu().map(|menu| menu.volume), Some(None), "one's own volume is not offered");
        let todo = window.update(Message::PersonMenuPick(PersonMenuPick::CopyUserId), clock.at());
        assert!(todo.is_empty() && window.person_menu().is_none(), "Copy user ID closes the menu");
        assert_eq!(window.copying(), Some(ADA));
        window.update(Message::PersonMenu(owls, member("bo")), clock.at());
        window.update(Message::PersonMenuPick(PersonMenuPick::Profile), clock.at());
        assert!(window.person_menu().is_none() && window.profile_dialog().is_some(), "Profile opens the dialog");
    }

    /// The profile `bio` told for Bo, with `banner` and `since` as given.
    fn bo_profile(banner: Option<crate::place::Banner>, since: Option<i64>) -> place::PeopleMessage {
        let profile = wire::Profile {
            bio: Some("Plays at night".into()),
            pronouns: Some("they/them".into()),
            banner: banner.map(|banner| banner.file.to_string()),
            banner_width: banner.map_or(0, |banner| banner.width),
            banner_height: banner.map_or(0, |banner| banner.height),
            member_since: since,
            ..Default::default()
        };
        place::PeopleMessage::Profile { user_id: member("bo"), answer: Ok(profile) }
    }

    /// Ada in a server that lists its people.
    fn listed(clock: &Clock) -> (Window, PlaceId) {
        let (mut window, owls) = crate::harness::chatting(clock);
        crate::harness::people_listed(&mut window, clock, owls);
        (window, owls)
    }

    fn asks_profile(todo: &[Ask], owls: PlaceId) -> bool {
        matches!(todo, [Ask::At(at, ask)] if *at == owls && sends(ask, wire::GetProfile { user_id: "bo".into() }))
    }

    #[test]
    fn opening_a_card_asks_the_profile_once() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        let opened = window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert!(asks_profile(&opened, owls), "{opened:?}");
        assert_eq!(window.person().map(|card| card.profile), Some(CardProfile::Loading));
        assert!(window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at()).is_empty());
        tell(&mut window, &clock, owls, place::Message::People(bo_profile(None, None)));
        let again = window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert!(again.is_empty(), "a profile read is not asked again: {again:?}");
        let shown = window.person().map(|card| card.profile);
        assert!(
            matches!(&shown, Some(CardProfile::Shown { bio: Some(bio), pronouns: Some(_), .. }) if bio == "Plays at night"),
            "{shown:?}"
        );
    }

    #[test]
    fn a_failed_profile_says_so_and_is_asked_again() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        let failed =
            place::PeopleMessage::Profile { user_id: member("bo"), answer: Err(refused(ErrorCode::NotAuthorized)) };
        tell(&mut window, &clock, owls, place::Message::People(failed));
        let said = match window.person().map(|card| card.profile) {
            Some(CardProfile::Failed(said)) => said.in_english(),
            other => panic!("{other:?}"),
        };
        assert_eq!(said, "Your account may not do that.");
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        let again = window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert!(asks_profile(&again, owls), "a failed one is asked again: {again:?}");
    }

    #[test]
    fn a_note_changed_is_kept_and_cleared() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert_eq!(window.person().and_then(|card| card.note), None);
        let note = |text: Option<&str>| {
            place::Message::People(place::PeopleMessage::Note { user_id: member("bo"), note: text.map(str::to_owned) })
        };
        tell(&mut window, &clock, owls, note(Some("  met at the game night ")));
        assert_eq!(window.person().and_then(|card| card.note).as_deref(), Some("met at the game night"));
        tell(&mut window, &clock, owls, note(None));
        assert_eq!(window.person().and_then(|card| card.note), None);
    }

    #[test]
    fn member_since_shows_only_when_said() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        let since = |window: &Window| match window.person().map(|card| card.profile) {
            Some(CardProfile::Shown { member_since, .. }) => member_since.map(|said| said.in_english()),
            other => panic!("{other:?}"),
        };
        tell(&mut window, &clock, owls, place::Message::People(bo_profile(None, None)));
        assert_eq!(since(&window), None, "a server that does not say");
        tell(&mut window, &clock, owls, place::Message::People(bo_profile(None, Some(crate::harness::WALL))));
        assert_eq!(since(&window).as_deref(), Some("13 Nov 2025"));
    }

    #[test]
    fn the_banner_is_fetched_as_a_profile_banner() {
        const BANNER: proto::files::FileId = proto::files::FileId::from_bytes([5; proto::files::FileId::LEN]);
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        let banner = crate::place::Banner { file: BANNER, width: 680, height: 240 };
        tell(&mut window, &clock, owls, place::Message::People(bo_profile(Some(banner), None)));
        let shown = window.person().map(|card| card.profile);
        assert!(matches!(&shown, Some(CardProfile::Shown { banner: Some(held), .. }) if *held == BANNER), "{shown:?}");
        let drawn = place::Message::Server(place::ServerMessage::Missing(vec![BANNER]));
        let todo = tell(&mut window, &clock, owls, drawn);
        assert!(
            matches!(&todo[..], [Ask::At(_, place::Ask::FetchFile { file, kind: proto::files::FileKind::ProfileBanner })]
                if *file == BANNER),
            "{todo:?}"
        );
    }

    #[test]
    fn the_mobile_sheets_note_card_opens_a_sheet_that_keeps_the_note_the_dialog_does() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.set_room(crate::frame::Room { width: 390.0, height: 844.0 });
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert_eq!(window.note_sheet(), None, "none until the note card is pressed");
        window.update(Message::PersonCardPick(PersonCardPick::Note), clock.at());
        let typed = |window: &mut Window, text: &str| {
            window.update(Message::NoteSheet(NoteSheetMessage::Typed(text.into())), clock.at())
        };
        assert!(typed(&mut window, "  met at game night ").is_empty());
        assert_eq!(window.note_sheet().map(|sheet| sheet.note).as_deref(), Some("  met at game night "));
        let most = proto::rules::MAX_NOTE_CHARS;
        typed(&mut window, &"x".repeat(most + 1));
        assert_eq!(
            window.note_sheet().map(|sheet| sheet.note).as_deref(),
            Some("  met at game night "),
            "refused, not cut"
        );
        let todo = window.update(Message::NoteSheet(NoteSheetMessage::Save), clock.at());
        let set = crate::harness::wire::SetNote { user_id: "bo".into(), note: Some("met at game night".into()) };
        assert!(matches!(&todo[..], [Ask::At(at, ask)] if *at == owls && crate::harness::sends(ask, set)), "{todo:?}");
        assert!(window.note_sheet().is_some_and(|sheet| sheet.saving), "open until the server answers");
        let refused = place::PeopleMessage::NoteSet {
            user_id: member("bo"),
            answer: Err(refused(proto::chatkord_v1::ErrorCode::NotAuthorized)),
        };
        tell(&mut window, &clock, owls, place::Message::People(refused));
        assert!(window.note_sheet().is_some_and(|sheet| sheet.refused.is_some()), "it says why not");
        window.update(Message::NoteSheet(NoteSheetMessage::Save), clock.at());
        let kept = place::PeopleMessage::NoteSet { user_id: member("bo"), answer: Ok(()) };
        tell(&mut window, &clock, owls, place::Message::People(kept));
        assert_eq!(window.note_sheet(), None, "kept: the sheet closes");
        window.update(Message::PersonCardPick(PersonCardPick::Note), clock.at());
        window.update(Message::NoteSheet(NoteSheetMessage::Back), clock.at());
        assert_eq!(window.note_sheet(), None, "Back leaves what was typed");
        window.update(Message::PersonCardPick(PersonCardPick::Note), clock.at());
        window.update(Message::CloseMenu, clock.at());
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert_eq!(window.note_sheet(), None, "the sheet's closing puts it away");
    }

    #[test]
    fn the_card_is_a_sheet_below_640() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        window.set_room(crate::frame::Room { width: 1280.0, height: 800.0 });
        assert_eq!(window.person().map(|card| card.form), Some(CardForm::Popout));
        window.set_room(crate::frame::Room { width: 390.0, height: 844.0 });
        assert_eq!(window.person().map(|card| card.form), Some(CardForm::Sheet));
    }

    #[test]
    fn a_name_is_drawn_between_17_and_20_by_its_length() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert_eq!(window.person().map(|card| card.name_size), Some(20.0));
    }

    #[test]
    fn the_card_copies_the_id_itself_and_one_s_own_foot_opens_the_profile_page() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert!(window.update(Message::PersonCardPick(PersonCardPick::CopyUserId), clock.at()).is_empty());
        assert_eq!(window.copying(), Some("bo"));
        assert!(window.person().is_some() && window.person_menu().is_none(), "no menu is opened on the way");
        let me = window.places()[0].me().cloned().expect("signed in");
        window.update(Message::Person(owls, me, PersonFrom::AccountBar), clock.at());
        assert_eq!(window.person().and_then(|card| card.foot), Some(CardFoot::EditProfile));
        window.update(Message::PersonCardPick(PersonCardPick::Foot), clock.at());
        assert!(window.person().is_none(), "the card is done with");
        assert!(window.places()[0].account().is_some(), "Settings › Profile is open");
    }

    #[test]
    fn the_account_bar_opens_one_s_own_popover_with_no_message() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::moderator_in_call(&clock, ADMIN_PLACE, moderates());
        crate::harness::people_listed(&mut window, &clock, owls);
        window.update(Message::Person(owls, member(ADA), PersonFrom::AccountBar), clock.at());
        let card = window.person().expect("one's own popover");
        assert_eq!((card.open.from, card.name.as_str()), (PersonFrom::AccountBar, "Ada"));
        assert_eq!(
            card.foot,
            Some(CardFoot::EditProfile),
            "one does not message oneself: one's button edits the profile"
        );
        assert_eq!(card.admin, None);
        assert!(card.own);
        assert_eq!(card.form, CardForm::UserArea);
        assert_eq!(card.roles, None, "the user-area popover lists no roles");
        assert!(
            card.username.is_some() && card.username.as_deref() == window.places()[0].identity(),
            "it says the account's username: {:?}",
            card.username
        );
        assert!(matches!(card.profile, CardProfile::Shown { member_since: None, .. } | CardProfile::Loading));
        assert_eq!(card.presence, StatusWord::Online);
        window.update(Message::Person(owls, member(ADA), PersonFrom::AccountBar), clock.at());
        assert!(window.person().is_none(), "a second press closes it");
    }

    #[test]
    fn copy_username_copies_the_account_s_username_and_a_toast_says_it_went() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = listed(&clock);
        window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
        assert_eq!(window.person().map(|card| (card.form, card.username)), Some((CardForm::Popout, None)));
        assert!(window.update(Message::PersonCardPick(PersonCardPick::CopyUsername), clock.at()).is_empty());
        assert_eq!(window.copying(), None, "another's card has no username to copy");
        let me = window.places()[0].me().cloned().expect("signed in");
        window.update(Message::Person(owls, me, PersonFrom::AccountBar), clock.at());
        let username = window.places()[0].identity().map(str::to_owned);
        assert!(username.is_some(), "signed in under a username");
        assert_eq!(window.person().and_then(|card| card.username), username);
        assert!(window.update(Message::PersonCardPick(PersonCardPick::CopyUsername), clock.at()).is_empty());
        assert_eq!(window.copying().map(str::to_owned), username);
        window.update(Message::Copied(Ok(())), clock.at());
        assert_eq!(window.copying(), None);
        let toast = window.toast().map(|toast| toast.said().in_english());
        assert_eq!(toast.as_deref(), Some("Copied to clipboard"));
        assert!(window.person().is_some(), "the popover stays open");
    }

    mod status {
        use super::*;
        use crate::harness::{ADA, WALL, chatting};
        use crate::status::{StatusFor, StatusMessage, StatusWord};
        use proto::rules::Reacted;
        use proto::status::{Choice, Chosen};

        /// Ada signed in, the day known, her account's popover open from its bar.
        fn own_popover(clock: &Clock) -> (Window, PlaceId) {
            let (mut window, owls) = chatting(clock);
            crate::harness::people_listed(&mut window, clock, owls);
            let today = chat::local(WALL, &chat::TimeZone::UTC).map(|at| at.date()).expect("a day");
            window.update(Message::Today(today), clock.at());
            open(&mut window, clock, owls);
            (window, owls)
        }

        fn open(window: &mut Window, clock: &Clock, owls: PlaceId) {
            window.update(Message::Person(owls, member(ADA), PersonFrom::AccountBar), clock.at());
        }

        fn chosen(window: &mut Window, clock: &Clock, owls: PlaceId, chosen: Chosen) {
            tell(window, clock, owls, place::Message::Talk(place::TalkMessage::StatusChosen(chosen)));
        }

        fn asked(todo: &[Ask]) -> Vec<Chosen> {
            todo.iter()
                .filter_map(|done| match done {
                    Ask::At(_, ask) => match ask.op() {
                        Some(crate::harness::Body::SetStatus(set)) => Some(Chosen {
                            choice: proto::status::Choice::from_wire(
                                wire::StatusChoice::try_from(set.choice).expect("a choice"),
                            )
                            .expect("a choice"),
                            until: set.until,
                        }),
                        _ => None,
                    },
                    _ => None,
                })
                .collect()
        }

        #[test]
        fn the_accounts_own_popover_lists_four_statuses_the_chosen_one_marked_with_its_end() {
            let clock = Clock(Instant::now());
            let (mut window, owls) = own_popover(&clock);
            let menu = window.person().and_then(|card| card.status).expect("the status menu");
            let rows: Vec<_> = menu.rows.iter().map(|row| (row.choice, row.chosen)).collect();
            assert_eq!(
                rows,
                [
                    (Choice::Online, true),
                    (Choice::Away, false),
                    (Choice::DoNotDisturb, false),
                    (Choice::Invisible, false)
                ]
            );
            assert!(menu.rows.iter().all(|row| row.until.is_none()) && menu.durations.is_empty());
            chosen(&mut window, &clock, owls, Chosen { choice: Choice::DoNotDisturb, until: Some(WALL + 3_600) });
            let menu = window.person().and_then(|card| card.status).expect("still open");
            let marked = menu.rows.iter().find(|row| row.chosen).expect("one marked");
            assert_eq!(marked.choice, Choice::DoNotDisturb);
            let until = marked.until.as_ref().map(|said| words::Words::english().said(said));
            assert_eq!(until.as_deref(), Some("Until 1:00 PM"), "an hour after the wall clock, where the person is");
            window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
            assert_eq!(window.person().and_then(|card| card.status), None, "no one else's popover has it");
        }

        #[test]
        fn online_is_asked_at_once_with_no_end_and_each_duration_asks_its_end() {
            let clock = Clock(Instant::now());
            let (mut window, owls) = own_popover(&clock);
            let todo = window.update(Message::Status(StatusMessage::Pick(Choice::Online)), clock.at());
            assert_eq!(asked(&todo), [Chosen::ONLINE], "no end with Online");
            assert!(window.person().is_none(), "the popover closes");
            for (choice, duration, until) in [
                (Choice::Away, StatusFor::Minutes15, Some(WALL + 900)),
                (Choice::Away, StatusFor::Hour1, Some(WALL + 3_600)),
                (Choice::DoNotDisturb, StatusFor::Hours4, Some(WALL + 4 * 3_600)),
                (Choice::DoNotDisturb, StatusFor::Hours8, Some(WALL + 8 * 3_600)),
                (Choice::DoNotDisturb, StatusFor::Hours24, Some(WALL + 86_400)),
                (Choice::Invisible, StatusFor::UntilChanged, None),
            ] {
                open(&mut window, &clock, owls);
                let todo = window.update(Message::Status(StatusMessage::Pick(choice)), clock.at());
                assert!(asked(&todo).is_empty(), "{choice:?}: its durations open, nothing is asked yet");
                let menu = window.person().and_then(|card| card.status).expect("open");
                assert_eq!(menu.durations, StatusFor::ALL);
                assert!(menu.rows.iter().any(|row| row.choice == choice && row.picking));
                let todo = window.update(Message::Status(StatusMessage::For(duration)), clock.at());
                assert_eq!(asked(&todo), [Chosen { choice, until }], "{duration:?}");
            }
        }

        #[test]
        fn the_accounts_own_card_offers_the_custom_status_and_shows_it_in_its_row() {
            let clock = Clock(Instant::now());
            let (mut window, owls) = own_popover(&clock);
            let card = window.person().expect("open");
            assert_eq!((card.custom, card.custom_row), (None, Some(CustomRow::Offer)));
            let worded = proto::status::Worded::kept(
                Some("Gone fishing".into()),
                Some(Reacted::Unicode("🎣".into())),
                Some(WALL + 3_600),
            );
            tell(
                &mut window,
                &clock,
                owls,
                place::Message::People(place::PeopleMessage::Presence {
                    generation: 2,
                    shown: vec![(member(ADA), place::Seen { shown: proto::status::Shown::Online, custom: worded })],
                }),
            );
            let card = window.person().expect("open");
            let line = CustomLine { words: Some("Gone fishing".into()), emoji: Some(Reacted::Unicode("🎣".into())) };
            assert_eq!((card.custom, card.custom_row), (None, Some(CustomRow::Set(line))));
            window.update(Message::Person(owls, member("bo"), PersonFrom::Members), clock.at());
            assert_eq!(window.person().map(|card| card.custom_row), Some(None), "no one else's card has the row");
        }

        #[test]
        fn the_custom_row_opens_the_dialog_and_clear_custom_status_asks_at_once() {
            let clock = Clock(Instant::now());
            let (mut window, owls) = own_popover(&clock);
            window.update(Message::PersonCardPick(PersonCardPick::CustomStatus), clock.at());
            assert!(matches!(window.dialog().map(crate::Dialog::asking), Some(crate::Asking::CustomStatus(_))));
            assert!(window.person().is_none(), "the popover goes");
            window.update(Message::Dialog(crate::DialogMessage::Cancel), clock.at());
            assert!(window.dialog().is_none());
            open(&mut window, &clock, owls);
            let todo = window.update(Message::Status(StatusMessage::ClearCustom), clock.at());
            assert!(
                todo.iter().any(|done| matches!(done, Ask::At(_, ask)
                    if crate::harness::sends(ask, wire::SetCustomStatus { status: None }))),
                "{todo:?}"
            );
        }

        #[test]
        fn the_you_page_acts_on_the_own_card_and_its_picture_opens_the_status_sheet() {
            let clock = Clock(Instant::now());
            let (mut window, _) = chatting(&clock);
            window.set_room(crate::frame::Room { width: 390.0, height: 844.0 });
            assert!(window.shown_card().is_none(), "no card before the You tab");
            window.update(Message::Tab(crate::Tab::You), clock.at());
            assert_eq!(window.shown_card().map(|card| card.own), Some(true));
            let page = window.you().expect("the You page's card");
            assert_eq!(page.roles, None, "the You page lists no roles");
            assert!(page.username.is_some() && page.username.as_deref() == window.places()[0].identity());
            assert!(window.person().is_none(), "no popover is open: the page's own card is acted on");
            window.update(Message::PersonCardPick(PersonCardPick::StatusSheet), clock.at());
            let sheet = window.person().expect("the Set status sheet");
            assert_eq!((sheet.form, sheet.open.from), (CardForm::Sheet, PersonFrom::AccountBar));
            assert!(sheet.status.is_some());
            window.update(Message::PersonCardPick(PersonCardPick::CustomStatus), clock.at());
            assert!(matches!(window.dialog().map(crate::Dialog::asking), Some(crate::Asking::CustomStatus(_))));
            window.update(Message::Dialog(crate::DialogMessage::Cancel), clock.at());
            window.update(Message::PersonCardPick(PersonCardPick::Foot), clock.at());
            assert!(window.places()[0].account().is_some(), "Settings › Profile opens from the You page");
        }

        #[test]
        fn the_account_bar_says_the_status_chosen_and_online_once_it_ends() {
            let clock = Clock(Instant::now());
            let (mut window, owls) = chatting(&clock);
            assert_eq!(window.account_line(owls), Some(StatusWord::Online), "until a choice is told");
            for (choice, word) in [
                (Choice::Online, StatusWord::Online),
                (Choice::Away, StatusWord::Idle),
                (Choice::DoNotDisturb, StatusWord::DoNotDisturb),
                (Choice::Invisible, StatusWord::Invisible),
            ] {
                chosen(&mut window, &clock, owls, Chosen { choice, until: None });
                assert_eq!(window.account_line(owls), Some(word));
            }
            chosen(&mut window, &clock, owls, Chosen { choice: Choice::Away, until: Some(WALL) });
            assert_eq!(window.account_line(owls), Some(StatusWord::Online), "an end that passed is Online");
        }

        #[test]
        fn do_not_disturb_stops_the_windows_chimes_and_choosing_a_status_closes_settings() {
            let clock = Clock(Instant::now());
            let (mut window, owls) = own_popover(&clock);
            let chimes = |todo: &[Ask]| todo.iter().filter(|done| matches!(done, Ask::Chime(_))).count();
            assert_eq!(
                chimes(&window.update(Message::Shortcut(crate::shortcut::Shortcut::Mute), clock.at())),
                1,
                "a press sounds"
            );
            chosen(&mut window, &clock, owls, Chosen { choice: Choice::DoNotDisturb, until: None });
            assert_eq!(
                chimes(&window.update(Message::Shortcut(crate::shortcut::Shortcut::Mute), clock.at())),
                0,
                "not while not to be disturbed"
            );
            window.update(Message::OpenDevice(DevicePage::Notifications), clock.at());
            window.update(Message::Status(StatusMessage::Choose), clock.at());
            assert_eq!(window.device(), None, "settings close");
            let card = window.person().expect("the account's popover opens");
            assert_eq!(card.open.from, PersonFrom::AccountBar);
            assert!(card.status.is_some());
        }
    }
}
