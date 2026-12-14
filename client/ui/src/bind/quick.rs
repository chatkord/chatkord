//! The quick switcher: the box over the window and the button on Home's header. `screens` gathers, ranks and says
//! every row; this maps those values onto the view and its callbacks onto the window's messages.

use super::Held;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use super::rail::server_face;
use super::settings::nav_icon;
use crate::{AppWindow, FaceView, NavIcon, Quick, QuickCapView, QuickIcon, QuickItemView, QuickView, Send};
use screens::quick::{Empty, Face, PREFIXES, QuickMessage, Row, Step, SwitcherView};
use screens::{StatusWord, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::Phrase;

/// What the quick switcher holds that Slint may not.
pub(super) struct Kept {
    /// The rows Slint shows.
    items: Rc<VecModel<QuickItemView>>,
    /// The prefixes' caps Slint shows.
    caps: Rc<VecModel<QuickCapView>>,
    /// The keys of the button.
    keys: Rc<VecModel<SharedString>>,
}

impl Kept {
    /// Nothing shown.
    pub(super) fn new() -> Kept {
        Kept {
            items: Rc::new(VecModel::default()),
            caps: Rc::new(VecModel::default()),
            keys: Rc::new(VecModel::default()),
        }
    }
}

/// The picture of `row`, which one of the places the window holds gives.
fn picture(window: &Window, row: &Row, held: &Held) -> (FaceView, QuickIcon, NavIcon) {
    let palette = palette(held);
    let mut pictures = held.pictures.borrow_mut();
    let place_of = |id| window.places().iter().find(|place| place.id() == id);
    let server = |id, pictures: &mut crate::picture::Pictures| {
        let mut avatar = place_of(id).map(|place| server_face(place, false, pictures)).unwrap_or_default();
        avatar.square = false;
        face(avatar, None)
    };
    match &row.face {
        Face::Server(id) => (server(*id, &mut pictures), QuickIcon::Server, NavIcon::User),
        Face::Channel { place, voice } => {
            (server(*place, &mut pictures), if *voice { QuickIcon::Voice } else { QuickIcon::Text }, NavIcon::User)
        }
        Face::Person { place, member } => {
            let held_place = place_of(*place);
            let known = member.as_ref().zip(held_place);
            let (colouring, file, status) = match known {
                Some((member, place)) => (
                    Colouring::Called(screens::colour_of(
                        member,
                        place.directory().person(member).and_then(|person| person.colour),
                    )),
                    place.picture_of(member),
                    Some(StatusWord::of(place.directory().presence(member)))
                        .filter(|word| *word != StatusWord::Offline),
                ),
                None => (Colouring::Plain, None, None),
            };
            let avatar = person_avatar(&row.title, colouring, file, status.is_none(), &palette, &mut pictures);
            (face(avatar, status), QuickIcon::Person, NavIcon::User)
        }
        Face::Home => (FaceView::default(), QuickIcon::Home, NavIcon::User),
        Face::Favourites => (FaceView::default(), QuickIcon::Favourites, NavIcon::User),
        Face::Page(icon) => (FaceView::default(), QuickIcon::Page, nav_icon(*icon)),
        Face::Link => (FaceView::default(), QuickIcon::Link, NavIcon::User),
    }
}

/// A row as the view holds it, its place among the rows named `at`.
fn item(window: &Window, row: &Row, at: usize, selected: bool, held: &Held) -> QuickItemView {
    let (face, icon, page_icon) = picture(window, row, held);
    let line = match &row.server {
        Some(server) => format!("{}, {server}", row.title),
        None => row.title.clone(),
    };
    QuickItemView {
        heading: false,
        title: said(&row.title),
        second: said(row.second.as_deref().unwrap_or_default()),
        server: said(row.server.as_deref().unwrap_or_default()),
        face,
        icon,
        page_icon,
        unread: row.unread,
        mentions: if row.mentions > 0 { said(row.mentions.to_string()) } else { SharedString::default() },
        selected,
        said: said(if row.unread {
            window.words().say(&words::Sentence::UnreadCount(line, row.mentions.max(1)))
        } else {
            line
        }),
        row: i32::try_from(at).unwrap_or(i32::MAX),
    }
}

/// The headings and rows of `view`, in order.
fn items(window: &Window, view: &SwitcherView, held: &Held) -> Vec<QuickItemView> {
    let mut at = 0;
    let mut shown = Vec::new();
    for section in &view.sections {
        if let Some(heading) = &section.heading {
            shown.push(QuickItemView {
                heading: true,
                title: said(window.words().say(heading)),
                second: SharedString::default(),
                server: SharedString::default(),
                face: FaceView::default(),
                icon: QuickIcon::Server,
                page_icon: NavIcon::User,
                unread: false,
                mentions: SharedString::default(),
                selected: false,
                said: SharedString::default(),
                row: 0,
            });
        }
        for row in &section.rows {
            shown.push(item(window, row, at, view.selected == Some(at), held));
            at += 1;
        }
    }
    shown
}

/// Sets the quick switcher of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let global = ui.global::<Quick<'_>>();
    let words = window.words();
    let view = window.quick();
    let kept = held.quick.borrow();
    let shown = view.as_ref().map(|view| items(window, view, held)).unwrap_or_default();
    super::rows(&kept.items, shown);
    super::rows(
        &kept.caps,
        PREFIXES
            .iter()
            .map(|(letter, tip)| QuickCapView { letter: said(letter.to_string()), tip: phrase(words, *tip) }),
    );
    super::rows(&kept.keys, [phrase(words, Phrase::KeyCtrl), said("K")]);
    let open = view.is_some();
    let empty = view.as_ref().and_then(|view| view.empty);
    let listed = view.as_ref().is_some_and(|view| view.rows().next().is_some());
    let active = view.as_ref().and_then(SwitcherView::selected_row).map(|row| said(&row.title)).unwrap_or_default();
    let now = QuickView {
        open,
        name: phrase(words, Phrase::QuickSwitcher),
        field_label: phrase(words, Phrase::QuickSwitcherSearch),
        placeholder: phrase(words, Phrase::QuickSwitcherPlaceholder),
        results_label: phrase(words, Phrase::QuickSwitcher),
        query: said(view.as_ref().map(|view| view.query.as_str()).unwrap_or_default()),
        items: ModelRc::from(kept.items.clone()),
        show_list: listed || empty == Some(Empty::NoMatch),
        nothing: empty == Some(Empty::NoMatch),
        nothing_title: phrase(words, Phrase::QuickNoMatches),
        nothing_hint: phrase(words, Phrase::QuickNoMatchesHint),
        unreached: view
            .as_ref()
            .and_then(|view| view.unreached.as_ref())
            .map(|line| said(words.say(line)))
            .unwrap_or_default(),
        footer_lead: phrase(words, Phrase::QuickStartWith),
        footer_trail: phrase(words, Phrase::QuickNarrowDown),
        caps: ModelRc::from(kept.caps.clone()),
        button: phrase(words, Phrase::QuickSwitcher),
        button_name: phrase(words, Phrase::QuickSwitcherOpen),
        button_keys: ModelRc::from(kept.keys.clone()),
        active,
        mobile: view.as_ref().is_some_and(|view| view.mobile),
        clear: phrase(words, Phrase::QuickClearInput),
    };
    super::update(&global.get_view(), now, |now| global.set_view(now));
}

/// The quick switcher's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send) {
    let global = ui.global::<Quick<'_>>();
    let tell = |send: &Send, message| send(WindowMessage::Quick(message));
    let sent = send.clone();
    global.on_toggle(move || tell(&sent, QuickMessage::Toggle));
    let sent = send.clone();
    global.on_open(move || tell(&sent, QuickMessage::Open));
    let sent = send.clone();
    global.on_close(move || tell(&sent, QuickMessage::Close));
    let sent = send.clone();
    global.on_typed(move |text| tell(&sent, QuickMessage::Type(text.to_string())));
    let sent = send.clone();
    global.on_escape(move || tell(&sent, QuickMessage::Escape));
    let sent = send.clone();
    global.on_step(move |next| tell(&sent, QuickMessage::Move(if next { Step::Next } else { Step::Previous })));
    let sent = send.clone();
    global.on_point(move |row| {
        if let Ok(row) = usize::try_from(row) {
            tell(&sent, QuickMessage::Point(row));
        }
    });
    let sent = send.clone();
    global.on_pick(move |row| {
        if let Ok(row) = usize::try_from(row) {
            tell(&sent, QuickMessage::Pick(row));
        }
    });
    let sent = send.clone();
    global.on_menu(move |row| {
        if let Ok(row) = usize::try_from(row) {
            tell(&sent, QuickMessage::Menu(row));
        }
    });
    let sent = send.clone();
    global.on_enter(move || tell(&sent, QuickMessage::Enter));
}
