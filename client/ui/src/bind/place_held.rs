//! What the place's screens (the rail, the pane, the bar, the content, the members column and the menus) hold between
//! shows, and what they draw alike: a person's or a server's picture and the words said into Slint's strings.

use super::Held;
use crate::picture::{Painted, Pictures, WITHHELD};
use crate::theme::Look;
use crate::{AvatarView, EmojiView, FaceView, StatusMark};
use design::{Palette, PersonColour};
use proto::files::FileId;
use proto::rules::Reacted;
use screens::chat::EmojiId;
use screens::{AuthorShown, Place, Stand, StatusDot, StatusWord};
use slint::SharedString;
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
    /// The server's search.
    pub(super) search: RefCell<super::search::Kept>,
    /// The controls that end a header.
    pub(super) controls: RefCell<super::header_end::Kept>,
    /// The content: the centre panel and the lists.
    pub(super) place: RefCell<super::place::Kept>,
    /// The discussions: the content's, the thread's and a call's chat.
    pub(super) chat: RefCell<super::place_chat::Kept>,
    /// The members column.
    pub(super) members: RefCell<super::members::Kept>,
    /// The menus.
    pub(super) menus: RefCell<super::menus::Kept>,
    /// A phone's channel or conversation sheet.
    pub(super) details: RefCell<super::details::Kept>,
}

impl Placed {
    /// Nothing shown yet.
    pub(super) fn new() -> Placed {
        Placed {
            looks: RefCell::new(None),
            rail: RefCell::new(super::rail::Kept::new()),
            pane: RefCell::new(super::pane::Kept::new()),
            search: RefCell::new(super::search::Kept::new()),
            controls: RefCell::new(super::header_end::Kept::new()),
            place: RefCell::new(super::place::Kept::new()),
            chat: RefCell::new(super::place_chat::Kept::new()),
            members: RefCell::new(super::members::Kept::new()),
            menus: RefCell::new(super::menus::Kept::new()),
            details: RefCell::new(super::details::Kept::new()),
        }
    }
}

/// The palette of the look the window has now, made once for each look.
pub(super) fn palette(held: &Held) -> Rc<Palette> {
    let look = held.look.get().unwrap_or(Look {
        scheme: design::Scheme::Dark,
        zoom: design::Zoom::DEFAULT,
        motion: design::MotionPreference::Full,
    });
    let mut kept = held.placed.looks.borrow_mut();
    match kept.as_ref() {
        Some((made, palette)) if *made == look => palette.clone(),
        _ => {
            let palette = Rc::new(Palette::new(look.scheme));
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

/// What a picture without a file shows, as its view says it: whether the user glyph, the letters otherwise, and the
/// share of the picture's side they are set at.
pub(super) fn standing(stand: Stand) -> (bool, SharedString, f32) {
    let share = stand.letters_share();
    match stand {
        Stand::Glyph => (true, SharedString::default(), share),
        Stand::Letter(letter) => (false, said(letter), share),
    }
}

/// A person's picture: their file where they have one, else the user glyph on their colour. An offline person is
/// faint.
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
            (palette.color(plain.fill).rgb, palette.color(plain.text).rgb)
        }
    };
    let slot = picture
        .map(|picture| pictures.slot(&Painted::Picture { picture, radius: design::Radius::Full, faint: false }))
        .filter(|slot| *slot != crate::picture::WITHHELD);
    let (glyph, letters, letters_share) = standing(Stand::person());
    AvatarView {
        name: said(name),
        letters,
        letters_share,
        glyph,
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
    let (glyph, letters, letters_share) = standing(Stand::server(name));
    AvatarView {
        name: said(name),
        letters,
        letters_share,
        glyph,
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
        StatusDot::Idle => StatusMark::Idle,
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

/// The name an author is shown by: their own, an app's, the one a conversation knew its other member by, else the
/// words for a former member.
pub(super) fn shown_name(shown: &AuthorShown, words: &Words) -> String {
    shown.name.clone().unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned())
}

/// How an author's picture is coloured: their colour where they have one, else the plain look.
pub(super) fn shown_colouring(shown: &AuthorShown) -> Colouring {
    shown.colour.map_or(Colouring::Plain, Colouring::Called)
}

/// The colour an author's name is set in where a role colours it, made readable on `palette`'s ground; none where no
/// role does, which the name is then drawn plain.
pub(super) fn shown_ink(shown: &AuthorShown, palette: &Palette) -> Option<slint::Color> {
    shown.role_colour.map(|colour| rgb(palette.mark(screens::colour::rgb(colour)).text))
}

/// A body's words with the markers and the spoilers left out, on one line or as lines.
pub(super) fn unmarked(body: &screens::chat::Body, one_line: bool) -> String {
    if one_line { body.shown() } else { body.flat_text() }
}

/// The emoji of a custom status as Slint draws it: its glyph, or the slot of the server's own picture.
pub(super) fn status_emoji(shown: Option<&Reacted>, place: &Place, held: &Held) -> EmojiView {
    let mut view = EmojiView::default();
    match shown {
        Some(Reacted::Unicode(glyph)) => view.glyph = said(glyph),
        Some(Reacted::Custom(id)) => {
            let file = EmojiId::parse(id).and_then(|id| place.emoji_picture(&id));
            if let Some(file) = file {
                let slot = held.pictures.borrow_mut().slot(&Painted::Picture {
                    picture: file,
                    radius: design::Radius::None,
                    faint: false,
                });
                view.pictured = slot != WITHHELD;
                view.picture = slot.max(0);
            }
        }
        None => {}
    }
    view
}
