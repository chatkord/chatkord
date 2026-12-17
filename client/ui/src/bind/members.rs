//! The members column: everyone on the open server, those online first, of which Slint builds the rows in view.

use super::Held;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, rgb, said};
use crate::picture::Painted;
use crate::{AppWindow, MemberLineView, Members, MembersView, Send};
use design::Palette;
use proto::files::FileId;
use proto::rules::Colour;
use proto::status::Shown;
use screens::{
    PersonFrom, PlaceId, PlaceMessage, ROSTER_BOTTOM, ROSTER_BUTTON, ROSTER_HEADING, ROSTER_HEADING_ABOVE,
    ROSTER_HEADING_BELOW, ROSTER_ROW, ROSTER_SIDE, ROSTER_SPACING, ROSTER_TOP, RosterGroup, RosterLine, RosterMessage,
    StatusWord, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// What the column holds that Slint may not.
pub(super) struct Kept {
    /// The server the column is of.
    place: Option<PlaceId>,
    /// Whose line each is; none for a heading.
    ids: Vec<Option<MemberId>>,
    /// The lines the view reads.
    model: Rc<VecModel<MemberLineView>>,
    /// What every line was last built in; another rebuilds them all.
    context: Option<(words::Language, Option<crate::theme::Look>)>,
    /// Each line's view as last built, with what it was built from and the pictures it named.
    built: Vec<Built>,
    /// Lines built since the column was made, for a test to count.
    pub(super) made: u64,
}

/// A line's view, kept while what it shows stays.
struct Built {
    facts: Facts,
    view: MemberLineView,
    painted: Vec<Painted>,
}

/// What a line shows, owned.
#[derive(PartialEq)]
enum Facts {
    Heading(RosterGroup, usize),
    Member {
        user_id: MemberId,
        name: String,
        colour: design::PersonColour,
        presence: Shown,
        picture: Option<FileId>,
        role_colour: Option<Colour>,
        owner: bool,
        faint: bool,
    },
}

impl Facts {
    fn is(&self, line: &RosterLine<'_>) -> bool {
        match (self, line) {
            (Facts::Heading(group, members), RosterLine::Heading(now, count)) => group == now && members == count,
            (
                Facts::Member { user_id, name, colour, presence, picture, role_colour, owner, faint },
                RosterLine::Member(row),
            ) => {
                user_id == row.user_id
                    && name == row.name
                    && *colour == row.colour
                    && *presence == row.presence
                    && *picture == row.picture
                    && *role_colour == row.role_colour
                    && *owner == row.owner
                    && *faint == row.faint
            }
            _ => false,
        }
    }

    fn of(line: &RosterLine<'_>) -> Facts {
        match line {
            RosterLine::Heading(group, members) => Facts::Heading(*group, *members),
            RosterLine::Member(row) => Facts::Member {
                user_id: row.user_id.clone(),
                name: row.name.to_owned(),
                colour: row.colour,
                presence: row.presence,
                picture: row.picture,
                role_colour: row.role_colour,
                owner: row.owner,
                faint: row.faint,
            },
        }
    }
}

impl Kept {
    /// An empty column.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            ids: Vec::new(),
            model: Rc::new(VecModel::default()),
            context: None,
            built: Vec::new(),
            made: 0,
        }
    }
}

/// `line`'s view, with the pictures it named.
pub(super) fn build(
    line: &RosterLine<'_>,
    words: &words::Words,
    palette: &Palette,
    held: &Held,
) -> (MemberLineView, Vec<Painted>) {
    match line {
        RosterLine::Heading(group, members) => {
            let members = u32::try_from(*members).unwrap_or(u32::MAX);
            let heading = match group {
                RosterGroup::Online => Sentence::MembersOnline(members),
                RosterGroup::Offline => Sentence::MembersOffline(members),
            };
            let view = MemberLineView {
                heading: true,
                text: said(words.say(&heading)),
                face: crate::FaceView::default(),
                faint: false,
                label: said(words.say(&heading)),
                who: SharedString::default(),
                name_colour: slint::Color::default(),
                coloured: false,
                owner: false,
                crown_tip: SharedString::default(),
            };
            (view, Vec::new())
        }
        RosterLine::Member(member) => {
            let status = StatusWord::of(member.presence);
            let offline = status == StatusWord::Offline;
            let mut pictures = held.pictures.borrow_mut();
            let mark = pictures.mark();
            // The row is dimmed as a whole where it is faint, so the picture never dims itself as well.
            let avatar = person_avatar(
                member.name,
                Colouring::Called(member.colour),
                member.picture,
                false,
                palette,
                &mut pictures,
            );
            // A role's colour, made readable, on the name only: never on the picture or anywhere else.
            let ink = member.role_colour.map(|colour| rgb(palette.mark(screens::colour::rgb(colour)).text));
            let view = MemberLineView {
                heading: false,
                text: said(member.name),
                face: face(avatar, (!offline).then_some(status)),
                faint: member.faint,
                label: said(member.name),
                who: said(member.user_id.as_str()),
                name_colour: ink.unwrap_or_default(),
                coloured: ink.is_some(),
                owner: member.owner,
                crown_tip: if member.owner { phrase(words, Phrase::ServerOwner) } else { SharedString::default() },
            };
            (view, pictures.named_since(mark))
        }
    }
}

/// Sets the members column of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let words = window.words();
    let zoom = held.zoom.get();
    let mut kept = held.placed.members.borrow_mut();
    let view = match window.open() {
        None => {
            kept.place = None;
            kept.ids.clear();
            kept.built.clear();
            super::rows(&kept.model, std::iter::empty());
            MembersView { lines: ModelRc::from(kept.model.clone()), ..MembersView::default() }
        }
        Some(place) => {
            let roster = place.roster();
            let context = (words.language(), held.look.get());
            if kept.context != Some(context) {
                kept.built.clear();
                kept.context = Some(context);
            }
            let palette = palette(held);
            let mut old = std::mem::take(&mut kept.built).into_iter();
            let mut ids = Vec::with_capacity(roster.lines.len());
            for line in &roster.lines {
                let built = match old.next() {
                    Some(built) if built.facts.is(line) => {
                        held.pictures.borrow_mut().name_again(&built.painted);
                        built
                    }
                    _ => {
                        kept.made += 1;
                        let (view, painted) = build(line, words, &palette, held);
                        Built { facts: Facts::of(line), view, painted }
                    }
                };
                ids.push(match line {
                    RosterLine::Heading(..) => None,
                    RosterLine::Member(member) => Some(member.user_id.clone()),
                });
                kept.built.push(built);
            }
            let lines: Vec<MemberLineView> = kept.built.iter().map(|built| built.view.clone()).collect();
            kept.place = Some(place.id());
            kept.ids = ids;
            super::rows(&kept.model, lines);
            MembersView {
                label: phrase(words, Phrase::Members),
                hide: phrase(words, Phrase::CloseMembers),
                lines: ModelRc::from(kept.model.clone()),
                row: ROSTER_ROW * zoom,
                button: ROSTER_BUTTON * zoom,
                heading: ROSTER_HEADING * zoom,
                heading_above: ROSTER_HEADING_ABOVE * zoom,
                heading_below: ROSTER_HEADING_BELOW * zoom,
                top: ROSTER_TOP * zoom,
                bottom: ROSTER_BOTTOM * zoom,
                side: ROSTER_SIDE * zoom,
                gap: ROSTER_SPACING * zoom,
            }
        }
    };
    let global = ui.global::<Members<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The column's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Members<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_scrolled(move |offset, viewport| {
        let Some(id) = kept.placed.members.borrow().place else { return };
        let zoom = kept.zoom.get();
        let scrolled = RosterMessage::Scrolled {
            offset: super::unzoomed(offset, zoom),
            viewport: super::unzoomed(viewport, zoom),
        };
        sent(WindowMessage::At(id, PlaceMessage::Roster(scrolled)));
    });
    let sent = send.clone();
    global.on_close(move || sent(WindowMessage::ToggleMembers));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_opened(move |index| {
        let members = kept.placed.members.borrow();
        let Some(id) = members.place else { return };
        let Some(Some(user_id)) = usize::try_from(index).ok().and_then(|at| members.ids.get(at)) else { return };
        sent(WindowMessage::Person(id, user_id.clone(), PersonFrom::Members));
    });
}
