//! A person's card as Slint draws it, for the popover, the sheet, the profile dialog and Settings' preview: one body
//! for all of them, made from the model's `PersonCard`.

use super::Held;
use super::place_body;
use super::place_held::{Colouring, palette, person_avatar, phrase, rgb, said};
use crate::picture::Painted;
use crate::{HeldRoleView, PersonCardView};
use screens::chat::{Around, Body, EmojiId};
use screens::{CardFoot, CardForm, CardProfile, CustomLine, CustomRow, Passage, PersonCard, Place, Window};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Text};

/// The models a card's lists are kept in, so a show that changes nothing sets nothing.
pub(super) struct Models {
    /// The roles the card lists.
    pub(super) roles: Rc<VecModel<HeldRoleView>>,
}

impl Models {
    /// Nothing listed.
    pub(super) fn new() -> Models {
        Models { roles: Rc::new(VecModel::default()) }
    }
}

/// The key a card's bio is held by the body flow under: one for each surface and member.
pub(super) fn bio_key(surface: &str, card: &PersonCard) -> String {
    format!("bio:{surface}:{}", card.open.user_id.as_str())
}

/// `text` as a body the way a message's is, held under `key`: its key, its revision and what a screen reader says.
/// A `passage` makes it selectable, the key naming it to the window.
pub(super) fn bio(
    window: &Window,
    place: &Place,
    held: &Held,
    key: String,
    text: &str,
    passage: Option<Passage>,
) -> (SharedString, i32, SharedString) {
    if let Some(passage) = passage {
        held.passages.note(&key, passage);
    }
    let words = window.words();
    let opens = |channel: &terms::ChannelId| place.opens_channel(channel);
    let colour = |role: &terms::RoleId| place.role_list().role(role).and_then(|role| role.colour);
    let revealed = |_: screens::chat::SpoilerId| false;
    let pictured = |emoji: &EmojiId| place.emoji_picture(emoji).is_some();
    let hidden = words.phrase(Phrase::SpoilerHidden);
    let said_time = |time| window.time_said(time);
    let around = Around {
        opens: &opens,
        colour: &colour,
        revealed: &revealed,
        pictured: &pictured,
        hidden: &hidden,
        time: &said_time,
    };
    let picture = |emoji: &EmojiId| {
        place.emoji_picture(emoji).map(|file| {
            held.pictures.borrow_mut().slot(&Painted::Picture {
                picture: file,
                radius: design::Radius::None,
                faint: false,
            })
        })
    };
    let made = place_body::made(key, &Body::plain(text), &around, &palette(held), &picture);
    (SharedString::from(made.key), made.revision, said(made.said))
}

/// `card` as drawn: `surface` names where, which keeps the bio's layout apart from another surface's of the same member.
pub(super) fn view(
    window: &Window,
    place: &Place,
    held: &Held,
    card: &PersonCard,
    surface: &str,
    models: &Models,
) -> PersonCardView {
    let words = window.words();
    let user_id = &card.open.user_id;
    let colours = palette(held);
    let avatar = person_avatar(
        &card.name,
        Colouring::Called(card.colour),
        place.picture_of(user_id),
        false,
        &colours,
        &mut held.pictures.borrow_mut(),
    );
    super::rows(
        &models.roles,
        card.roles.iter().flatten().map(|role| HeldRoleView {
            name: said(&role.name),
            colour: role.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default(),
            coloured: role.colour.is_some(),
        }),
    );
    let accent = card
        .accent
        .map(screens::colour::rgb)
        .unwrap_or_else(|| colours.color(design::Role::Accent(design::AccentRole::Fill)).rgb);
    let mut shown = PersonCardView {
        name: said(&card.name),
        face: super::place_held::face(avatar, Some(card.presence)),
        accent: rgb(accent),
        name_size: card.name_size,
        roles: ModelRc::from(models.roles.clone()),
        roles_label: phrase(words, Phrase::Roles),
        roles_shown: card.roles.is_some(),
        no_roles: if card.roles.as_deref() == Some(&[]) {
            said(words.text(Text::NoRoles))
        } else {
            SharedString::default()
        },
        username: said(card.username.as_deref().unwrap_or_default()),
        copy_username_label: phrase(words, Phrase::CopyUsername),
        user_area: card.form == CardForm::UserArea,
        note_tip: match card.note.as_deref() {
            Some(note) if !note.is_empty() => said(note),
            Some(_) | None => phrase(words, Phrase::AddNote),
        },
        copy_id_label: phrase(words, Phrase::CopyUserId),
        view_full: phrase(words, Phrase::ViewFullProfile),
        foot: match card.foot {
            Some(CardFoot::Message | CardFoot::MessageWithheld) => phrase(words, Phrase::Message),
            Some(CardFoot::EditProfile) => phrase(words, Phrase::EditProfile),
            None => SharedString::default(),
        },
        foot_edits: card.foot == Some(CardFoot::EditProfile),
        foot_why: match card.foot {
            Some(CardFoot::MessageWithheld) => phrase(words, Phrase::CantMessageYourself),
            Some(CardFoot::Message | CardFoot::EditProfile) | None => SharedString::default(),
        },
        own: card.own,
        preview: card.form == CardForm::Preview,
        about_label: phrase(words, Phrase::AboutMe),
        note_label: phrase(words, Phrase::NoteLabel),
        note_hint: phrase(words, Phrase::NoteOnlyYou),
        note: said(card.note.as_deref().unwrap_or_default()),
        close_label: phrase(words, Phrase::Close),
        voice_channel: said(card.voice.as_ref().map_or("", |voice| voice.name.as_str())),
        voice_label: phrase(words, Phrase::InVoice),
        voice_open: card
            .voice
            .as_ref()
            .map_or_else(SharedString::default, |voice| said(words.say(&Sentence::OpenChannel(voice.name.clone())))),
        member_since_label: phrase(words, Phrase::MemberSince),
        ..PersonCardView::default()
    };
    match &card.profile {
        CardProfile::Loading => shown.loading = true,
        CardProfile::Failed(sentence) => shown.failed = said(words.say(sentence)),
        CardProfile::Shown { pronouns, bio: written, banner, member_since } => {
            shown.pronouns = said(pronouns.as_deref().unwrap_or_default());
            if let Some(banner) = banner {
                let slot = held.pictures.borrow_mut().slot(&Painted::Picture {
                    picture: *banner,
                    radius: design::Radius::None,
                    faint: false,
                });
                shown.has_banner = slot != crate::picture::WITHHELD;
                shown.banner = slot.max(0);
            }
            let on = card.accent.filter(|_| shown.has_banner).map(screens::colour::rgb);
            shown.notch = crate::theme::rgba(colours.color(design::notch(on)));
            if let Some(text) = written.as_deref().filter(|text| !text.trim().is_empty()) {
                let (key, revision, said_as) = bio(
                    window,
                    place,
                    held,
                    bio_key(surface, card),
                    text,
                    (card.form != CardForm::Preview).then(|| Passage::Bio(card.open.place, card.open.user_id.clone())),
                );
                shown.bio_key = key;
                shown.bio_revision = revision;
                shown.bio_said = said_as;
            }
            shown.member_since = member_since.as_ref().map(|sentence| said(words.say(sentence))).unwrap_or_default();
        }
    }
    let set = match &card.custom_row {
        Some(CustomRow::Set(line)) => Some(line),
        Some(CustomRow::Offer) | None => None,
    };
    if let Some(custom) = card.custom.as_ref().or(set) {
        custom_line(custom, place, held, &mut shown);
    }
    shown
}

/// Their custom status in words and its emoji, set on `shown`.
fn custom_line(custom: &CustomLine, place: &Place, held: &Held, shown: &mut PersonCardView) {
    shown.custom = said(custom.words.as_deref().unwrap_or_default());
    let emoji = super::place_held::status_emoji(custom.emoji.as_ref(), place, held);
    shown.custom_glyph = emoji.glyph;
    shown.custom_pictured = emoji.pictured;
    shown.custom_picture = emoji.picture;
}
