//! The open server's content: the panel it says while it is reached or the channels have none open, a discussion and
//! the thread beside it, the lists of conversations and threads, and the arrival note and state line over them.

use super::Held;
use super::place_chat::{self, Around};
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said};
use super::said::tone;
use crate::{
    AppWindow, CalloutView, CentreMark, CentreView, OfferView, Place, PlaceShows, PlaceView, RollRowView, RollView,
    Send,
};
use screens::{
    CentrePanel, LobbyMessage, Mark, Offer, Panel, Pick, Place as ModelPlace, PlaceId, PlaceMessage, Roll, Rows,
    SessionMessage, StateLine, StatusWord, TalkMessage, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// What a row of a list opens.
#[derive(Clone, Debug)]
enum Opens {
    /// A conversation.
    Conversation(terms::ConversationId),
    /// A followed thread.
    Thread(terms::TimelineId),
}

/// What the content holds that Slint may not.
pub(super) struct Kept {
    /// The server the content is of.
    place: Option<PlaceId>,
    /// What each offer of the card shown does.
    offers: Vec<Offer>,
    /// What each row of the list opens.
    rows: Vec<Opens>,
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
            offers: Vec::new(),
            rows: Vec::new(),
            centre_offers: Rc::new(VecModel::default()),
            roll_offers: Rc::new(VecModel::default()),
            roll_rows: Rc::new(VecModel::default()),
        }
    }
}

/// The mark of a centre card.
fn mark(mark: Mark) -> CentreMark {
    match mark {
        Mark::Waiting => CentreMark::Waiting,
        Mark::Offline => CentreMark::Offline,
        Mark::Channels => CentreMark::Channels,
        Mark::Voice => CentreMark::Voice,
        Mark::Threads => CentreMark::Threads,
        Mark::Conversations => CentreMark::Conversations,
        Mark::Categories => CentreMark::Categories,
        Mark::Failed => CentreMark::Failed,
    }
}

/// `panel` as Slint's centre card, its offers in `model`.
fn centre(panel: &CentrePanel, window: &Window, model: &Rc<VecModel<OfferView>>) -> (CentreView, Vec<Offer>) {
    let words = window.words();
    super::rows(
        model,
        panel
            .offers
            .iter()
            .enumerate()
            .map(|(at, offer)| OfferView { label: phrase(words, offer.phrase()), primary: at == 0 }),
    );
    let view = CentreView {
        shown: true,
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

/// The list of conversations or of threads.
fn roll(window: &Window, place: &ModelPlace, roll: Roll, held: &Held, kept: &mut Kept) -> RollView {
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
    let mut state: Option<CentrePanel> = None;
    match roll {
        Roll::Conversations => match place.conversation_rows() {
            Rows::Ready(listed) if listed.is_empty() => state = Some(CentrePanel::without(roll)),
            Rows::Ready(listed) => {
                for row in listed {
                    let name = row.name.clone().unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
                    let (colouring, picture, status) = match &row.conversation.with {
                        screens::With::Member(user_id) => (
                            Colouring::Called(screens::colour_of(user_id, row.colour)),
                            place.picture_of(user_id),
                            row.presence.map(StatusWord::of).filter(|status| *status != StatusWord::Offline),
                        ),
                        screens::With::Gone { .. } => (Colouring::Plain, None, None),
                    };
                    let avatar = person_avatar(
                        &name,
                        colouring,
                        picture,
                        status.is_none() && matches!(row.conversation.with, screens::With::Member(_)),
                        &palette,
                        &mut held.pictures.borrow_mut(),
                    );
                    rows.push(RollRowView {
                        face: face(avatar, status),
                        name: said(&name),
                        time: row.preview.map(|line| said(when(line.at))).unwrap_or_default(),
                        preview: said(said_line(row.preview)),
                        note: SharedString::default(),
                        count: if row.standing.unread > 0 {
                            said(row.standing.unread.to_string())
                        } else {
                            SharedString::default()
                        },
                        said: roll_said(words, &name, &said_line(row.preview), row.standing.unread),
                    });
                    opens.push(Opens::Conversation(row.conversation.id.clone()));
                }
            }
            Rows::Loading => state = Some(CentrePanel::waiting()),
            Rows::Failed(_) => state = Some(CentrePanel::failed(roll)),
        },
        Roll::Threads => match place.thread_rows() {
            Rows::Ready(listed) if listed.is_empty() => state = Some(CentrePanel::without(roll)),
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
                    opens.push(Opens::Thread(row.thread.timeline.clone()));
                }
            }
            Rows::Loading => state = Some(CentrePanel::waiting()),
            Rows::Failed(_) => state = Some(CentrePanel::failed(roll)),
        },
    }
    let (state_view, offers) = match state.as_ref() {
        Some(panel) => centre(panel, window, &kept.roll_offers),
        None => (CentreView::default(), Vec::new()),
    };
    kept.offers = offers;
    kept.rows = opens;
    super::rows(&kept.roll_rows, rows);
    let (threads, title) = match roll {
        Roll::Threads => (true, Phrase::Threads),
        Roll::Conversations => (false, Phrase::DirectMessages),
    };
    RollView {
        threads,
        title: phrase(words, title),
        channels: SharedString::default(),
        rows: ModelRc::from(kept.roll_rows.clone()),
        state: state_view,
    }
}

/// How wide the channel is drawn: beside a thread it keeps what the thread leaves, else the whole content.
fn channel_width(frame: &screens::frame::Frame, thread: Option<screens::frame::ThreadColumn>) -> f32 {
    thread.filter(|thread| !thread.covers).map_or(frame.content, |thread| thread.channel)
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
        place_chat::show(window, ui, held, Around::default());
        let global = ui.global::<Place<'_>>();
        super::update(&global.get_view(), PlaceView::default(), |now| global.set_view(now));
        return;
    };
    let thread = place.thread().filter(|_| place.panel() == Panel::Discussion).map(|_| frame.thread_column());
    let members = frame.members.is_some() && frame.members_shown(thread);
    let mut view = PlaceView {
        side: screens::frame::message_side(screens::Pane::Content, channel_width(&frame, thread)) * zoom,
        ..PlaceView::default()
    };
    kept.place = Some(place.id());
    kept.offers.clear();
    kept.rows.clear();
    view.channels = if folded { phrase(words, Phrase::ShowChannelsButton) } else { SharedString::default() };
    match place.panel() {
        Panel::Connecting | Panel::NotAnswering { .. } | Panel::Lost | Panel::Channels => {
            view.shows = PlaceShows::Centre;
            if let Some(panel) = CentrePanel::of(place, window.now(), folded) {
                let (shown, offers) = centre(&panel, window, &kept.centre_offers);
                view.centre = shown;
                kept.offers = offers;
            }
            if place.panel() != Panel::Channels {
                view.channels = SharedString::default();
            }
            if place.panel() == Panel::Channels
                && let Some(note) = window.note(place)
            {
                view.arrival = callout(&note.callout(), window);
            }
            if let Some(line) = StateLine::of(place) {
                view.line = said(words.say(&line.said));
                view.line_tone = tone(Some(line.kind));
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
        Panel::Threads | Panel::Conversations => {
            if let Some(listed) = place.roll() {
                view.shows = PlaceShows::Roll;
                let mut shown = roll(window, place, listed, held, &mut kept);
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
    drop(kept);
    place_chat::show(
        window,
        ui,
        held,
        Around {
            folded,
            members,
            covers: thread.is_some_and(|thread| thread.covers),
            channel_width: channel_width(&frame, thread),
            call_chat_width: match frame.call_chat {
                Some(screens::frame::MembersColumn::Docked(width) | screens::frame::MembersColumn::Over(width)) => {
                    width
                }
                None => 0.0,
            },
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
        let (id, offer) = {
            let kept = kept.placed.place.borrow();
            let Some(offer) = usize::try_from(index).ok().and_then(|at| kept.offers.get(at)).cloned() else { return };
            let Some(id) = kept.place else { return };
            (id, offer)
        };
        sent(match offer {
            Offer::TryNow => WindowMessage::At(id, PlaceMessage::Session(SessionMessage::TryNow)),
            Offer::ShowChannels => WindowMessage::ToggleChannels,
            Offer::TryAgain(roll) => WindowMessage::At(id, PlaceMessage::Talk(TalkMessage::Show(roll))),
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
        let (id, opens) = {
            let kept = kept.placed.place.borrow();
            let Some(opens) = usize::try_from(index).ok().and_then(|at| kept.rows.get(at)).cloned() else { return };
            let Some(id) = kept.place else { return };
            (id, opens)
        };
        sent(WindowMessage::At(
            id,
            PlaceMessage::Talk(match opens {
                Opens::Conversation(conversation) => TalkMessage::OpenConversation(conversation),
                Opens::Thread(timeline) => TalkMessage::OpenFollowed(timeline),
            }),
        ));
    });
}
