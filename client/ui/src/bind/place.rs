//! The content: the open server's panel while it is reached or its channels have none open, a discussion and the thread
//! beside it, its list of threads, and the arrival note and state line over them; at Home, the conversation open or
//! the panel that says there is none.

use super::Held;
use super::place_chat::{self, Around};
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use crate::{
    AppWindow, CalloutView, NoticeBarView, OfferView, Place, PlaceShows, PlaceView, RollRowView, RollView, Send,
    SlateMark, SlateReach, SlateView,
};
use screens::{
    Clicked, ConnectionBar, HomeView, LobbyMessage, Mark, NoticeMessage, Offer, OperatorNotice, Panel, Pick,
    Place as ModelPlace, PlaceId, PlaceMessage, Reach, Roll, Rows, SessionMessage, Slate, TalkMessage, Window,
    WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// What the content holds that Slint may not.
pub(super) struct Kept {
    /// The server the content is of.
    place: Option<PlaceId>,
    /// The address the notice's "Learn more" opens, while a notice with a link shows.
    notice_link: Option<String>,
    /// What each offer of the card shown does.
    offers: Vec<Offer>,
    /// The followed thread each row of the list opens.
    rows: Vec<terms::TimelineId>,
    /// Whether the arrival note's action is shown, and the server.
    centre_offers: Rc<VecModel<OfferView>>,
    roll_offers: Rc<VecModel<OfferView>>,
    roll_rows: Rc<VecModel<RollRowView>>,
}

impl Kept {
    /// Nothing shown.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            notice_link: None,
            offers: Vec::new(),
            rows: Vec::new(),
            centre_offers: Rc::new(VecModel::default()),
            roll_offers: Rc::new(VecModel::default()),
            roll_rows: Rc::new(VecModel::default()),
        }
    }
}

/// The mark of a centre card.
fn mark(mark: Mark) -> SlateMark {
    match mark {
        Mark::Waiting => SlateMark::Waiting,
        Mark::Offline => SlateMark::Offline,
        Mark::Channels => SlateMark::Channels,
        Mark::Voice => SlateMark::Voice,
        Mark::Threads => SlateMark::Threads,
        Mark::Conversations => SlateMark::Conversations,
        Mark::Categories => SlateMark::Categories,
        Mark::Favourites => SlateMark::Favourites,
        Mark::Failed => SlateMark::Failed,
        Mark::Invites => SlateMark::Invites,
        Mark::Webhooks => SlateMark::Webhooks,
        Mark::Bans => SlateMark::Bans,
    }
}

/// How much of its area a slate takes, as Slint's.
fn reach(reach: Reach) -> SlateReach {
    match reach {
        Reach::Page => SlateReach::Page,
        Reach::Panel => SlateReach::Panel,
        Reach::Home => SlateReach::Home,
    }
}

/// `panel` as Slint's status slate, its offers in `model`.
pub(super) fn centre(panel: &Slate, window: &Window, model: &Rc<VecModel<OfferView>>) -> (SlateView, Vec<Offer>) {
    let words = window.words();
    super::rows(
        model,
        panel
            .offers
            .iter()
            .enumerate()
            .map(|(at, offer)| OfferView { label: phrase(words, offer.phrase()), primary: at == 0 }),
    );
    let view = SlateView {
        shown: true,
        reach: reach(panel.reach),
        mark: mark(panel.mark),
        title: panel.title.as_ref().map(|title| said(words.say(title))).unwrap_or_default(),
        body: panel.body.as_ref().map(|body| said(words.say(body))).unwrap_or_default(),
        offers: ModelRc::from(model.clone()),
        waiting: phrase(words, Phrase::SearchWaiting),
    };
    (view, panel.offers.clone())
}

/// A box of `screens`' as Slint's callout.
fn callout(shown: &screens::Callout, window: &Window) -> CalloutView {
    super::said::callout(shown, window.words())
}

/// What a screen reader says of a row of the list: the name and what it said, with the unread mark when it has one.
fn roll_said(words: &Words, name: &str, preview: &str, unread: u32) -> SharedString {
    let line = if preview.is_empty() { name.to_owned() } else { format!("{name}, {preview}") };
    said(if unread > 0 { words.say(&Sentence::UnreadCount(line, unread)) } else { line })
}

/// The list of followed threads.
fn roll(window: &Window, place: &ModelPlace, held: &Held, kept: &mut Kept) -> RollView {
    let words = window.words();
    let palette = palette(held);
    let when = |at: i64| {
        screens::chat::local(at, window.zone())
            .map(|at| words.say(&Sentence::When { at, today: window.today() }))
            .unwrap_or_default()
    };
    let said_line = |line: Option<screens::PreviewLine<'_>>| match line {
        Some(screens::PreviewLine { mine: true, text, .. }) => format!("{} {text}", words.phrase(Phrase::YouColon)),
        Some(screens::PreviewLine { text, .. }) => text.to_owned(),
        None => String::new(),
    };
    let (mut rows, mut opens) = (Vec::new(), Vec::new());
    let mut state: Option<Slate> = None;
    match place.thread_rows() {
        Rows::Ready(listed) if listed.is_empty() => state = Some(Slate::without(Roll::Threads)),
        Rows::Ready(listed) => {
            for row in listed {
                let name = row.author.clone().unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
                let author = row.thread.preview.as_ref().and_then(|root| root.from.as_ref());
                let colouring = author.map_or(Colouring::Plain, |user_id| {
                    Colouring::Called(screens::colour_of(
                        user_id,
                        place.directory().person(user_id).and_then(|person| person.colour),
                    ))
                });
                let avatar = person_avatar(
                    &name,
                    colouring,
                    author.and_then(|user_id| place.picture_of(user_id)),
                    false,
                    &palette,
                    &mut held.pictures.borrow_mut(),
                );
                rows.push(RollRowView {
                    face: face(avatar, None),
                    name: said(&name),
                    time: row.preview.map(|line| said(when(line.at))).unwrap_or_default(),
                    preview: said(said_line(row.preview)),
                    note: said(format!("{} · #{}", words.say(&Sentence::Replies(row.thread.replies)), row.channel)),
                    count: if row.standing.unread > 0 {
                        said(row.standing.unread.to_string())
                    } else {
                        SharedString::default()
                    },
                    said: roll_said(words, &name, &said_line(row.preview), row.standing.unread),
                });
                opens.push(row.thread.timeline.clone());
            }
        }
        Rows::Loading => state = Some(Slate::waiting()),
        Rows::Failed(_) => state = Some(Slate::failed(Roll::Threads)),
    }
    let (state_view, offers) = match state.as_ref() {
        Some(panel) => centre(panel, window, &kept.roll_offers),
        None => (SlateView::default(), Vec::new()),
    };
    kept.offers = offers;
    kept.rows = opens;
    super::rows(&kept.roll_rows, rows);
    RollView {
        title: phrase(words, Phrase::Threads),
        channels: SharedString::default(),
        rows: ModelRc::from(kept.roll_rows.clone()),
        state: state_view,
    }
}

/// What the content shows at Home: the conversation open there, or the panel that says there is none.
fn at_home(window: &Window, ui: &AppWindow, held: &Held, home: &HomeView<'_>) {
    let words = window.words();
    let room = super::room(ui.window(), held.zoom.get());
    let frame = window.frame(room);
    let folded = frame.folded();
    let mut kept = held.placed.place.borrow_mut();
    kept.place = None;
    kept.offers.clear();
    kept.rows.clear();
    let mut view = PlaceView {
        side: screens::frame::message_side(screens::Pane::Home, frame.content) * held.zoom.get(),
        ..PlaceView::default()
    };
    view.channels = if folded { phrase(words, Phrase::DirectMessages) } else { SharedString::default() };
    view.header = folded;
    if home.open.is_some() {
        view.shows = PlaceShows::Home;
    } else {
        view.shows = PlaceShows::Centre;
        let panel = if !home.failed.is_empty() {
            Slate::failed_home()
        } else if home.loading && home.rows.is_empty() {
            Slate::waiting()
        } else {
            Slate::without_conversations()
        };
        let (shown, offers) = centre(&panel, window, &kept.centre_offers);
        view.centre = shown;
        kept.offers = offers;
    }
    drop(kept);
    place_chat::show(
        window,
        ui,
        held,
        Around { folded, channel_width: frame.content, composer_pad: frame.composer_pad, ..Around::default() },
    );
    let global = ui.global::<Place<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// What the content shows at Favourites: the favourite open there, or the welcome beside the list.
fn at_favourites(window: &Window, ui: &AppWindow, held: &Held, favourites: &screens::FavouritesView<'_>) {
    let words = window.words();
    let room = super::room(ui.window(), held.zoom.get());
    let frame = window.frame(room);
    let folded = frame.folded();
    let mut kept = held.placed.place.borrow_mut();
    kept.place = None;
    kept.offers.clear();
    kept.rows.clear();
    let mut view = PlaceView {
        side: screens::frame::message_side(screens::Pane::Home, frame.content) * held.zoom.get(),
        ..PlaceView::default()
    };
    view.channels = if folded { phrase(words, Phrase::Favourites) } else { SharedString::default() };
    view.header = folded;
    if favourites.open.is_some() {
        view.shows = PlaceShows::Home;
    } else {
        view.shows = PlaceShows::Centre;
        let (shown, offers) = centre(&Slate::without_favourites(), window, &kept.centre_offers);
        view.centre = shown;
        kept.offers = offers;
    }
    drop(kept);
    place_chat::show(
        window,
        ui,
        held,
        Around { folded, channel_width: frame.content, composer_pad: frame.composer_pad, ..Around::default() },
    );
    let global = ui.global::<Place<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// Sets the content of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let words = window.words();
    let room = super::room(ui.window(), held.zoom.get());
    let frame = window.frame(room);
    let zoom = held.zoom.get();
    let folded = frame.folded();
    let mut kept = held.placed.place.borrow_mut();
    let Some(place) = window.open() else {
        kept.place = None;
        drop(kept);
        if let Some(home) = window.home() {
            at_home(window, ui, held, &home);
            return;
        }
        if let Some(favourites) = window.favourites() {
            at_favourites(window, ui, held, &favourites);
            return;
        }
        place_chat::show(window, ui, held, Around::default());
        let global = ui.global::<Place<'_>>();
        super::update(&global.get_view(), PlaceView::default(), |now| global.set_view(now));
        return;
    };
    let thread = place.thread().filter(|_| place.panel() == Panel::Discussion).map(|_| frame.thread_column());
    let members = frame.members_open(thread);
    let mut view = PlaceView {
        side: screens::frame::message_side(screens::Pane::Content, frame.channel_width(thread)) * zoom,
        ..PlaceView::default()
    };
    kept.place = Some(place.id());
    kept.offers.clear();
    kept.rows.clear();
    view.channels = if folded { phrase(words, Phrase::ShowChannelsButton) } else { SharedString::default() };
    match place.panel() {
        Panel::Connecting | Panel::NotAnswering { .. } | Panel::Lost | Panel::Channels => {
            view.shows = PlaceShows::Centre;
            if let Some(panel) = Slate::of(place, window.now(), folded) {
                let (shown, offers) = centre(&panel, window, &kept.centre_offers);
                view.centre = shown;
                kept.offers = offers;
            }
            if place.panel() != Panel::Channels {
                view.channels = SharedString::default();
            } else {
                (view.header, view.tools) = (true, true);
            }
            if place.panel() == Panel::Channels
                && let Some(note) = window.note(place)
            {
                view.arrival = callout(&note.callout(), window);
            }
            if let Some(bar) = ConnectionBar::of(place) {
                view.bar = said(words.say(&bar.said));
            }
        }
        Panel::Discussion => {
            view.shows = PlaceShows::Discussion;
            if let Some(thread) = thread {
                view.thread = true;
                view.thread_width = thread.width * zoom;
                view.thread_covers = thread.covers;
            }
        }
        Panel::Threads => {
            if place.roll().is_some() {
                view.shows = PlaceShows::Roll;
                let mut shown = roll(window, place, held, &mut kept);
                if folded {
                    shown.channels = phrase(words, Phrase::ShowChannelsButton);
                }
                view.roll = shown;
            }
        }
        Panel::Call
        | Panel::SignedOut
        | Panel::Deleted
        | Panel::KeyChanged
        | Panel::NewPassword
        | Panel::Settings
        | Panel::Account => {}
    }
    // The operator's notice, atop the whole area, under the connection bar when both show. A clock that cannot be
    // read shows the notice as it is kept.
    kept.notice_link = None;
    if let Some(notice) = OperatorNotice::of(place, window.wall().unwrap_or(i64::MIN)) {
        view.notice = NoticeBarView {
            text: said(&notice.message),
            link_label: if notice.link.is_some() { phrase(words, Phrase::LearnMore) } else { SharedString::default() },
            dismiss_label: phrase(words, Phrase::Dismiss),
            close_name: phrase(words, Phrase::Close),
            mobile: window.mobile(),
        };
        kept.notice_link = notice.link;
    }
    drop(kept);
    place_chat::show(
        window,
        ui,
        held,
        Around {
            folded,
            members,
            covers: thread.is_some_and(|thread| thread.covers),
            channel_width: frame.channel_width(thread),
            call_chat_width: match frame.call_chat {
                Some(screens::frame::MembersColumn::Docked(width) | screens::frame::MembersColumn::Over(width)) => {
                    width
                }
                None => 0.0,
            },
            composer_pad: frame.composer_pad,
        },
    );
    let global = ui.global::<Place<'_>>();
    super::update(&global.get_view(), view, |now| global.set_view(now));
}

/// The content's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Place<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_offered(move |index| {
        let (place, offer) = {
            let kept = kept.placed.place.borrow();
            let Some(offer) = usize::try_from(index).ok().and_then(|at| kept.offers.get(at)).cloned() else { return };
            (kept.place, offer)
        };
        sent(match (offer, place) {
            (Offer::TryAgainHome, _) => WindowMessage::HomeTryAgain,
            (Offer::ShowChannels, _) => WindowMessage::ToggleChannels,
            (Offer::TryNow, Some(id)) => WindowMessage::At(id, PlaceMessage::Session(SessionMessage::TryNow)),
            (Offer::TryAgain(roll), Some(id)) => WindowMessage::At(id, PlaceMessage::Talk(TalkMessage::Show(roll))),
            (Offer::TryNow | Offer::TryAgain(_), None) | (Offer::TryAgainList | Offer::CreateWebhook, _) => return,
        });
    });
    let sent = send.clone();
    global.on_channels(move || sent(WindowMessage::ToggleChannels));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_arrival_act(move || {
        if let Some(id) = kept.placed.place.borrow().place {
            sent(WindowMessage::Pick(id, Pick::Invite));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_arrival_dismiss(move || {
        if let Some(id) = kept.placed.place.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Lobby(LobbyMessage::Dismiss)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_roll_open(move |index| {
        let (id, timeline) = {
            let kept = kept.placed.place.borrow();
            let Some(timeline) = usize::try_from(index).ok().and_then(|at| kept.rows.get(at)).cloned() else {
                return;
            };
            let Some(id) = kept.place else { return };
            (id, timeline)
        };
        sent(WindowMessage::At(id, PlaceMessage::Talk(TalkMessage::OpenFollowed(timeline))));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_open(move || {
        let (link, place) = {
            let kept = kept.placed.place.borrow();
            (kept.notice_link.clone(), kept.place)
        };
        if let (Some(link), Some(id)) = (link, place) {
            sent(WindowMessage::Clicked(id, Clicked::Link(link)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_close(move || {
        if let Some(id) = kept.placed.place.borrow().place {
            sent(WindowMessage::At(id, PlaceMessage::Notice(NoticeMessage::Close)));
        }
    });
}
