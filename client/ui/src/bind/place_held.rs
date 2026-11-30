//! What the place's screens (the rail, the pane, the bar, the content, the members column and the menus) hold between
//! shows, and what they draw alike: a person's or a server's picture and the words said into Slint's strings.

use super::Held;
use crate::picture::{Painted, Pictures};
use crate::theme::Look;
use crate::{AvatarView, FaceView, StatusMark};
use design::{Palette, PersonColour};
use proto::files::FileId;
use screens::{StatusDot, StatusWord};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Words};

/// What every screen of the place keeps, in one field of `Held`.
pub(super) struct Placed {
    /// The palette of the look, which a person's colours are made from.
    looks: RefCell<Option<(Look, Rc<Palette>)>>,
    /// The rail.
    pub(super) rail: RefCell<super::rail::Kept>,
    /// The pane.
    pub(super) pane: RefCell<super::pane::Kept>,
    /// The top bar.
    pub(super) bar: RefCell<super::bar::Kept>,
    /// The content: the centre panel and the lists.
    pub(super) place: RefCell<super::place::Kept>,
    /// The discussions: the content's, the thread's and a call's chat.
    pub(super) chat: RefCell<super::place_chat::Kept>,
    /// The members column.
    pub(super) members: RefCell<super::members::Kept>,
    /// The menus.
    pub(super) menus: RefCell<super::menus::Kept>,
}

impl Placed {
    /// Nothing shown yet.
    pub(super) fn new() -> Placed {
        Placed {
            looks: RefCell::new(None),
            rail: RefCell::new(super::rail::Kept::new()),
            pane: RefCell::new(super::pane::Kept::new()),
            bar: RefCell::new(super::bar::Kept::new()),
            place: RefCell::new(super::place::Kept::new()),
            chat: RefCell::new(super::place_chat::Kept::new()),
            members: RefCell::new(super::members::Kept::new()),
            menus: RefCell::new(super::menus::Kept::new()),
        }
    }
}

/// The palette of the look the window has now, made once for each look.
pub(super) fn palette(held: &Held) -> Rc<Palette> {
    let look = held.look.get().unwrap_or(Look {
        scheme: design::Scheme::Dark,
        accent: design::Accent::DEFAULT,
        contrast: design::Contrast::Standard,
        zoom: design::Zoom::DEFAULT,
        motion: design::MotionPreference::Full,
    });
    let mut kept = held.placed.looks.borrow_mut();
    match kept.as_ref() {
        Some((made, palette)) if *made == look => palette.clone(),
        _ => {
            let palette = Rc::new(Palette::with_contrast(look.scheme, look.accent, look.contrast));
            *kept = Some((look, palette.clone()));
            palette
        }
    }
}

pub(super) use super::said::{phrase, rgb, said};

/// How a picture without a file is coloured: the person's own colour, or the plain look of an app or a former member.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Colouring {
    /// A person's colour, picked or given by their id.
    Called(PersonColour),
    /// No colour known.
    Plain,
}

/// A person's picture: their file where they have one, else their initials on their colour. An offline person is faint.
pub(super) fn person_avatar(
    name: &str,
    colouring: Colouring,
    picture: Option<FileId>,
    offline: bool,
    palette: &Palette,
    pictures: &mut Pictures,
) -> AvatarView {
    let (fill, ink) = match colouring {
        Colouring::Called(colour) => {
            let look = palette.person(colour);
            (look.fill, look.on_fill)
        }
        Colouring::Plain => {
            let plain = design::plain_avatar();
            (palette.color(plain.fill), palette.color(plain.text))
        }
    };
    let slot = picture
        .map(|picture| pictures.slot(&Painted::Picture { picture, radius: design::Radius::Full, faint: false }))
        .filter(|slot| *slot != crate::picture::WITHHELD);
    AvatarView {
        name: said(name),
        letters: said(screens::initials(name)),
        fill: rgb(fill),
        ink: rgb(ink),
        square: false,
        faint: if offline { design::OFFLINE_DIM } else { 1.0 },
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    }
}

/// A server's picture: its file where it has one, else its first letter on its colour, as a rounded square.
pub(super) fn server_avatar(place: &screens::Place, faint: bool, pictures: &mut Pictures) -> AvatarView {
    let name = place.server().shown();
    let colour = place.server().colour();
    let slot =
        place.picture().map(|picture| pictures.slot(&Painted::Picture { picture, radius: design::RAIL_RADIUS, faint }));
    AvatarView {
        name: said(name),
        letters: said(screens::initials(name).chars().take(1).collect::<String>()),
        fill: rgb(colour),
        ink: rgb(design::readable_on(colour)),
        square: true,
        faint: if faint { design::RAIL_DIM } else { 1.0 },
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    }
}

/// The mark of a status dot.
pub(super) fn mark(dot: StatusDot) -> StatusMark {
    match dot {
        StatusDot::Online => StatusMark::Online,
        StatusDot::Away => StatusMark::Away,
        StatusDot::DoNotDisturb => StatusMark::DoNotDisturb,
        StatusDot::Offline => StatusMark::Offline,
        StatusDot::Hollow => StatusMark::Hollow,
    }
}

/// A picture with the dot of `status` beside it, where its status has one.
pub(super) fn face(avatar: AvatarView, status: Option<StatusWord>) -> FaceView {
    let dot = status.and_then(StatusWord::dot);
    FaceView { avatar, dot: dot.is_some(), mark: dot.map_or(StatusMark::Online, mark) }
}

/// The name a message's author is shown by, while the person is still known; else the words for a former member.
pub(super) fn author_name(place: &screens::Place, author: &screens::chat::Author, words: &Words) -> String {
    match author {
        screens::chat::Author::Member(user_id) => place.directory().person(user_id).map(|person| person.name.clone()),
        screens::chat::Author::App { name, .. } => Some(name.clone()),
        screens::chat::Author::Former(_) => None,
    }
    .unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned())
}

/// How an author's picture is coloured.
pub(super) fn author_colouring(place: &screens::Place, author: &screens::chat::Author) -> Colouring {
    match author {
        screens::chat::Author::Member(user_id) => Colouring::Called(screens::colour_of(
            user_id,
            place.directory().person(user_id).and_then(|person| person.colour),
        )),
        screens::chat::Author::App { .. } | screens::chat::Author::Former(_) => Colouring::Plain,
    }
}

/// The file of an author's own picture, where they have one.
pub(super) fn author_picture(place: &screens::Place, author: &screens::chat::Author) -> Option<FileId> {
    match author {
        screens::chat::Author::Member(user_id) => place.picture_of(user_id),
        screens::chat::Author::App { .. } | screens::chat::Author::Former(_) => None,
    }
}

/// A body's words with the markers and the spoilers left out, on one line or as written.
pub(super) fn unmarked(body: &screens::chat::Body, one_line: bool) -> String {
    let said: String = body.runs().filter(|run| run.style.spoiler.is_none()).map(|run| run.text).collect();
    if one_line { said.split_whitespace().collect::<Vec<_>>().join(" ") } else { said }
}
