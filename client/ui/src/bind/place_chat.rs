//! A text channel, a conversation or a thread as the window draws it: its header, the rows of its list, who is
//! typing, the composer with its reply, files and chooser, the emoji picker, the pins and the viewer. The content,
//! a thread beside it and a call's chat are each one pane of the same view.

use super::Held;
use super::picker::{self, PickerHold};
use super::place_body;
use super::place_held::{
    Colouring, face, palette, person_avatar, phrase, said, shown_colouring, shown_ink, shown_name, unmarked,
};
use super::place_rows::{ListKey, Nested, RowHold, Rows};
use crate::flow;
use crate::picture::Painted;
use crate::{
    AppWindow, AttachmentView, BodyFlows, BodyLaid, Chat, ChooserMark, ChooserRowView, ComposerView, CountMove,
    DiscussionSlot, DiscussionView, HeaderKind, HeaderView, LinkCardView, ListPlace, ListState, MarkupKind,
    MessageRowView, PendingKind, PendingView, PinCardView, PinsView, PreviewBarView, ReactionView, ReplyView, Send,
    TimelineRow, ToolKind, ViewerView,
};
use proto::files::{AttachmentName, FileId};
use screens::chat::emoji::{self, SkinTone, TONES};
use screens::chat::{Author, MessageId, Press, ReactionEmoji, Scroll};
use screens::quick::Step;
use screens::{
    AttachState, Choice, Clicked, CodeIn, Discussion, DiscussionMessage, LinkPreviewShown, Opened, Owner, Pane,
    PersonFrom, PickFor, PickerMessage, Place, PlaceId, PlaceMessage, Quoted, Roll, Root, Slot, TalkMessage,
    TimelineLine, Title, Typers, Upload, Window, WindowMessage,
};
use slint::Model as _;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence, Words};

/// What the pane's header is drawn around: what the frame decides, which the discussion does not know.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Around {
    /// The window is folded: the pane's header has the button that opens the channels.
    pub(super) folded: bool,
    /// The members column shows.
    pub(super) members: bool,
    /// The thread covers the channel rather than stands beside it.
    pub(super) covers: bool,
    /// How wide the channel is drawn, which sets the room either side of its messages.
    pub(super) channel_width: f32,
    /// How wide a call's chat column is drawn.
    pub(super) call_chat_width: f32,
    /// The room above and under the composer's field inside its box, which the frame's shape decides.
    pub(super) composer_pad: f32,
}

/// What one pane holds that Slint may not.
struct Hold {
    /// The server the pane is of.
    place: Option<PlaceId>,
    /// Which discussion the pane shows, so another starts at its end: its owner, and how many it has shown.
    which: (Option<Owner>, i32),
    /// The rows of its list.
    timeline: Rows,
    /// The files about to be sent.
    uploads: Vec<Upload>,
    /// What the composer's lists show.
    files: Rc<VecModel<PendingView>>,
    choices: Rc<VecModel<ChooserRowView>>,
    problems: Rc<VecModel<SharedString>>,
    /// The emoji picker's lists.
    picker: PickerHold,
    /// The pins.
    pins: Rc<VecModel<PinCardView>>,
    pinned: Vec<(MessageId, u64)>,
    /// What the back arrow does: close the thread that covers.
    back_closes_thread: bool,
    /// The thread's timeline and whether following it is what the button does next.
    follow: Option<(terms::TimelineId, bool)>,
    /// The file open in the viewer.
    viewing: Option<(FileId, AttachmentName)>,
}

impl Hold {
    fn new() -> Hold {
        Hold {
            place: None,
            which: (None, 0),
            timeline: Rows::new(),
            uploads: Vec::new(),
            files: Rc::new(VecModel::default()),
            choices: Rc::new(VecModel::default()),
            problems: Rc::new(VecModel::default()),
            picker: PickerHold::new(),
            pins: Rc::new(VecModel::default()),
            pinned: Vec::new(),
            back_closes_thread: false,
            follow: None,
            viewing: None,
        }
    }

    /// Nothing of the pane is held: it shows no discussion.
    fn clear(&mut self) {
        self.place = None;
        self.which.0 = None;
        self.timeline.clear();
        self.uploads.clear();
        self.picker.clear();
        self.pinned.clear();
        self.follow = None;
        self.viewing = None;
        super::rows(&self.files, std::iter::empty());
        super::rows(&self.choices, std::iter::empty());
        super::rows(&self.problems, std::iter::empty());
        super::rows(&self.pins, std::iter::empty());
    }
}

/// What the panes hold.
pub(super) struct Kept {
    content: Hold,
    thread: Hold,
    call_chat: Hold,
    /// The conversation Home shows.
    home: Hold,
    /// The tone the skin-tone button changes to next.
    next_tone: SkinTone,
}

impl Kept {
    /// No pane shows a discussion.
    pub(super) fn new() -> Kept {
        Kept {
            content: Hold::new(),
            thread: Hold::new(),
            call_chat: Hold::new(),
            home: Hold::new(),
            next_tone: SkinTone::Default,
        }
    }

    fn hold(&self, slot: DiscussionSlot) -> &Hold {
        match slot {
            DiscussionSlot::Content => &self.content,
            DiscussionSlot::Thread => &self.thread,
            DiscussionSlot::CallChat => &self.call_chat,
            DiscussionSlot::Home => &self.home,
        }
    }

    fn hold_mut(&mut self, slot: DiscussionSlot) -> &mut Hold {
        match slot {
            DiscussionSlot::Content => &mut self.content,
            DiscussionSlot::Thread => &mut self.thread,
            DiscussionSlot::CallChat => &mut self.call_chat,
            DiscussionSlot::Home => &mut self.home,
        }
    }
}

/// How many rows of the panes' lists were built.
#[cfg(feature = "testing")]
pub(super) fn rows_made(held: &Held) -> u64 {
    let kept = held.placed.chat.borrow();
    let timelines: u64 =
        [&kept.content, &kept.thread, &kept.call_chat, &kept.home].iter().map(|hold| hold.timeline.made).sum();
    timelines + held.placed.members.borrow().made
}

/// The pane `slot` is.
fn pane_of(slot: DiscussionSlot) -> Pane {
    match slot {
        DiscussionSlot::Content => Pane::Content,
        DiscussionSlot::Thread => Pane::Thread,
        DiscussionSlot::CallChat => Pane::CallChat,
        DiscussionSlot::Home => Pane::Home,
    }
}

/// The name a discussion is called by.
fn called(title: &Title, words: &Words) -> String {
    match title {
        Title::Channel(name) => name.clone(),
        Title::Person(name) => name.clone().unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned()),
        Title::Thread { channel } => channel.clone().unwrap_or_default(),
    }
}

/// A counter as the small integer Slint compares.
fn counter(count: u64) -> i32 {
    i32::try_from(count % u64::from(u16::MAX)).unwrap_or(0)
}

/// The byte offset of the `chars`th character of `text`.
fn bytes_of(text: &str, chars: usize) -> i32 {
    let at = text.char_indices().nth(chars).map_or(text.len(), |(at, _)| at);
    i32::try_from(at).unwrap_or(i32::MAX)
}

/// The pane's header.
fn header(
    window: &Window,
    place: &Place,
    open: &Discussion,
    pane: Pane,
    around: Around,
    hold: &mut Hold,
    held: &Held,
) -> HeaderView {
    let words = window.words();
    let text = |phrase_of: Phrase| phrase(words, phrase_of);
    let folded = around.folded && matches!(pane, Pane::Content | Pane::Home);
    // The button that opens the folded pane: the server's channels, or at Home the conversations; a phone's goes Back.
    let channels = match (folded, pane) {
        (false, _) => SharedString::default(),
        (true, _) if window.mobile() => text(Phrase::Back),
        (true, Pane::Home) => text(Phrase::DirectMessages),
        (true, _) => text(Phrase::ShowChannelsButton),
    };
    let list_back = open
        .from
        .map(|roll| {
            let list = words.phrase(match roll {
                Roll::Threads => Phrase::Threads,
            });
            said(words.say(&Sentence::BackTo(list.into_owned())))
        })
        .unwrap_or_default();
    let bar = place.toolbar(open, pane, window.wall());
    let hidden = window.hidden_tools(place.id(), pane);
    let stands = |slot: Slot| !hidden.contains(&slot);
    let mut header = HeaderView {
        kind: HeaderKind::Channel,
        title: SharedString::default(),
        channel: SharedString::default(),
        topic: SharedString::default(),
        locked: false,
        locked_label: SharedString::default(),
        face: crate::FaceView::default(),
        back: SharedString::default(),
        close: SharedString::default(),
        channels: channels.clone(),
        follow: SharedString::default(),
        following: false,
        bell: bar.bell.as_ref().filter(|_| stands(Slot::Bell)).map_or_else(SharedString::default, |bell| {
            text(if bell.muted { Phrase::NotificationSettingsMuted } else { Phrase::NotificationSettings })
        }),
        bell_muted: bar.bell.as_ref().is_some_and(|bell| bell.muted),
        threads: if bar.threads && stands(Slot::Threads) { text(Phrase::Threads) } else { SharedString::default() },
        pins: if bar.pins && stands(Slot::Pins) { text(Phrase::PinnedMessages) } else { SharedString::default() },
        pins_open: open.pins.is_some(),
        star: bar.star.as_ref().filter(|_| stands(Slot::Star)).map_or_else(SharedString::default, |star| {
            text(if star.set { Phrase::RemoveFromFavourites } else { Phrase::AddToFavourites })
        }),
        star_set: bar.star.as_ref().is_some_and(|star| star.set),
        search: window.header_search(place.id(), pane),
        members: if bar.members && stands(Slot::Members) {
            text(if around.members { Phrase::HideMembers } else { Phrase::ShowMembers })
        } else {
            SharedString::default()
        },
        members_open: around.members,
        more: if window.offers_more(place.id(), pane) { text(Phrase::MoreOptions) } else { SharedString::default() },
        mobile: window.mobile(),
        details: SharedString::default(),
        more_open: window.more_menu().is_some_and(|menu| menu.menu.place == place.id() && menu.menu.pane == pane),
    };
    hold.back_closes_thread = false;
    hold.follow = None;
    match (pane, place.title(open)) {
        (Pane::CallChat, title) => {
            header.kind = HeaderKind::CallChat;
            header.title = said(called(&title, words));
            header.close = text(Phrase::CloseChat);
            header.channels = SharedString::default();
        }
        (_, Title::Person(name)) => {
            let name = name.unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
            let user_id = place.conversation_member(open).cloned();
            let avatar = person_avatar(
                &name,
                user_id.as_ref().map_or(Colouring::Plain, |user_id| {
                    Colouring::Called(screens::colour_of(
                        user_id,
                        place.directory().person(user_id).and_then(|person| person.colour),
                    ))
                }),
                user_id.as_ref().and_then(|user_id| place.picture_of(user_id)),
                false,
                &palette(held),
                &mut held.pictures.borrow_mut(),
            );
            header.kind = HeaderKind::Person;
            let phone = window.mobile() && matches!(pane, Pane::Content | Pane::Home);
            if phone {
                header.details = said(words.say(&Sentence::DirectMessageDetails(name.clone())));
            }
            let status = user_id
                .as_ref()
                .filter(|_| phone)
                .map(|user_id| screens::StatusWord::of(place.directory().presence(user_id)));
            header.title = said(name);
            header.face = face(avatar, status);
            header.back = list_back;
        }
        (pane, Title::Thread { channel }) => {
            header.kind = HeaderKind::Thread;
            header.title = text(Phrase::Thread);
            header.channel = said(channel.unwrap_or_default());
            if pane == Pane::Thread && around.covers {
                header.back = text(Phrase::Back);
                hold.back_closes_thread = true;
            } else {
                header.back = list_back;
            }
            if let Some(timeline) = open.timeline_id() {
                let follows = place.follows(timeline);
                header.follow = text(if follows { Phrase::UnfollowThread } else { Phrase::FollowThread });
                header.following = follows;
                hold.follow = Some((timeline.clone(), !follows));
            }
            if pane == Pane::Thread && !around.covers {
                header.close = text(Phrase::CloseThread);
            }
            header.channels =
                if matches!(pane, Pane::Content | Pane::Home) { channels } else { SharedString::default() };
        }
        (_, Title::Channel(name)) => {
            header.title = said(name.clone());
            let private = open.owner.channel().and_then(|channel| place.private_line(channel)).is_some();
            header.locked = private;
            header.locked_label = text(Phrase::PrivateMark);
            header.back = list_back;
            if window.mobile() && pane == Pane::Content {
                header.details = said(words.say(&Sentence::ChannelDetails(name.clone())));
            } else if pane == Pane::Content {
                header.topic = place.topic_line(open).map(SharedString::from).unwrap_or_default();
            }
        }
    }
    header
}

/// A picture's slot, for a file the host holds and has ready.
pub(super) fn slot(held: &Held, picture: FileId, radius: design::Radius) -> i32 {
    held.pictures.borrow_mut().slot(&Painted::Picture { picture, radius, faint: false })
}

/// How an emoji is drawn and named: its glyphs, or its picture's slot, and its name; none for a server's emoji this
/// server no longer has.
fn emoji_face(place: &Place, held: &Held, emoji: &ReactionEmoji) -> Option<(String, i32, bool, String)> {
    match emoji {
        ReactionEmoji::Unicode(glyph) => {
            let name = emoji::known(glyph).map_or_else(|| glyph.clone(), |known| known.name().to_owned());
            Some((glyph.clone(), 0, false, name))
        }
        ReactionEmoji::Custom(id) => {
            let custom = place.emoji().get(id)?;
            let name = format!(":{}:", custom.name.as_str());
            Some(match place.emoji_picture(id) {
                Some(picture) => (String::new(), slot(held, picture, design::Radius::None), true, name),
                None => (name.clone(), 0, false, name),
            })
        }
    }
}

/// The row of a message.
#[expect(
    clippy::too_many_lines,
    clippy::too_many_arguments,
    reason = "one row, every part of a message as Slint draws it, from the facts of the window and the pane"
)]
fn message_row(
    window: &Window,
    place: &Place,
    open: &Discussion,
    pane: Pane,
    message: &screens::chat::Message,
    starts_run: bool,
    opened: Opened,
    nested: &Nested,
    hold: &mut RowHold,
    held: &Held,
) -> MessageRowView {
    let words = window.words();
    let palette = palette(held);
    let shown = place.author(open, &message.author);
    let name = shown_name(&shown, words);
    let stamp =
        screens::chat::local(message.created_at, open.zone())
            .map(|at| {
                if starts_run { words.say(&Sentence::MessageAt { at, today: window.today() }) } else { words.clock(at) }
            })
            .unwrap_or_default();
    let avatar =
        person_avatar(&name, shown_colouring(&shown), shown.picture, false, &palette, &mut held.pictures.borrow_mut());
    let author_ink = shown_ink(&shown, &palette);
    let author_opens = !matches!(message.author, Author::Former(_));
    let author_card = starts_run && super::place_rows::carded(window, place) == Some(&message.id);
    let deleted = message.deleted();
    let editing = open.editing.as_ref().filter(|editing| editing.id == message.id);
    // The quoted line.
    let quote =
        message.reply.as_ref().filter(|_| !deleted).and_then(|reply| open.quote(reply).map(|quoted| (reply, quoted)));
    let (quoted, quote_name, quote_ink, quote_face, quote_text, quote_said) = match quote {
        Some((reply, Quoted::Message(quoted))) => {
            hold.quoted = Some(reply.place);
            let quoted_shown = place.author(open, &quoted.author);
            let who = shown_name(&quoted_shown, words);
            let avatar = person_avatar(
                &who,
                shown_colouring(&quoted_shown),
                quoted_shown.picture,
                false,
                &palette,
                &mut held.pictures.borrow_mut(),
            );
            let text = match quoted.body.as_ref() {
                Some(body) if body.text().is_empty() => words.phrase(Phrase::FilesAlone).into_owned(),
                Some(body) => unmarked(body, true),
                None => String::new(),
            };
            let line = said(format!("{who}: {text}"));
            (true, said(who), shown_ink(&quoted_shown, &palette), face(avatar, None), said(text), line)
        }
        Some((reply, Quoted::Deleted)) => {
            hold.quoted = Some(reply.place);
            let gone = phrase(words, Phrase::OriginalDeleted);
            (true, SharedString::default(), None, crate::FaceView::default(), gone.clone(), gone)
        }
        None => (
            false,
            SharedString::default(),
            None,
            crate::FaceView::default(),
            SharedString::default(),
            SharedString::default(),
        ),
    };
    // The words.
    let (body_key, body_revision, body_said, has_body) =
        match message.body.as_ref().filter(|body| !body.text().is_empty()) {
            Some(body) if !deleted => {
                // A thread's root is in no list of the pane, and its place is the channel's: it is held apart.
                let key = hold.key.as_ref().map_or_else(|| format!("{pane:?}:root"), |key| format!("{pane:?}:{key:?}"));
                let (key, revision, body_said) = body_of(window, place, open, &message.id, body, key, held);
                hold.body = Some(key.to_string());
                (key, revision, body_said, true)
            }
            Some(_) | None => (SharedString::default(), 0, SharedString::default(), false),
        };
    let pictured = |emoji: &screens::chat::EmojiId| place.emoji_picture(emoji).is_some();
    let selected = hold
        .key
        .as_ref()
        .and_then(|key| open.selection_in(key, &pictured, &|time| window.time_said(time)))
        .unwrap_or_default();
    let code_copied = open.code_copied(&message.id, CodeIn::Timeline, window.now());
    // Files.
    let (pictures, files): (Vec<_>, Vec<_>) =
        message.attachments.iter().partition(|file| file.picture.and_then(|picture| picture.thumbnail).is_some());
    hold.pictures = pictures.iter().map(|file| (file.file, file.name.clone())).collect();
    hold.files = files.iter().map(|file| (file.file, file.name.clone())).collect();
    let attachment = |file: &screens::chat::Attachment, thumbnail: bool| AttachmentView {
        name: said(file.name.as_str()),
        note: said(words.say(&Sentence::FileNote { size: file.size, name: file.name.as_str().to_owned() })),
        picture: file
            .picture
            .and_then(|picture| picture.thumbnail)
            .filter(|_| thumbnail)
            .map_or(0, |thumb| slot(held, thumb, design::Radius::M)),
        pictured: thumbnail,
        width: file.picture.map_or(0, |picture| i32::try_from(picture.width).unwrap_or(0)),
        height: file.picture.map_or(0, |picture| i32::try_from(picture.height).unwrap_or(0)),
        save: phrase(words, Phrase::Save),
        alt: file.alt.as_ref().map(|alt| said(alt.as_str())).unwrap_or_default(),
        alt_badge: phrase(words, Phrase::AltBadge),
        covered: open.covered(&message.id, file),
        spoiler: phrase(words, Phrase::SpoilerCover),
        reveal: phrase(words, Phrase::SpoilerReveal),
    };
    super::rows(&nested.pictures, pictures.iter().map(|file| attachment(file, true)));
    super::rows(&nested.files, files.iter().map(|file| attachment(file, false)));
    // The link card.
    hold.card = message.preview.as_ref().map(|card| card.url.clone());
    let card = match message.preview.as_ref() {
        Some(card) => {
            let fitted =
                card.picture.map_or((0.0, 0.0), |picture| design::preview_picture_fit(picture.width, picture.height));
            LinkCardView {
                shown: true,
                host: said(&card.host),
                title: said(&card.title),
                description: said(&card.description),
                picture: card.picture.map_or(0, |picture| slot(held, picture.thumbnail, design::Radius::S)),
                pictured: card.picture.is_some(),
                width: fitted.0 / design::PREVIEW_PICTURE_WIDTH,
                height: fitted.1 / design::PREVIEW_PICTURE_HEIGHT,
                label: said(words.say(&Sentence::OpenPreview { title: card.title.clone(), host: card.host.clone() })),
            }
        }
        None => LinkCardView::default(),
    };
    // Reactions.
    let mut chips = Vec::new();
    hold.reactions.clear();
    for reaction in &message.reactions {
        let Some((glyph, picture, pictured, said_as)) = emoji_face(place, held, &reaction.emoji) else { continue };
        let mine = open.reacted(message, &reaction.emoji);
        let moved = match open.count_moved(&message.id, &reaction.emoji) {
            Some(screens::CountMove::Grew) => CountMove::Grew,
            Some(screens::CountMove::Shrank) => CountMove::Shrank,
            None => CountMove::None,
        };
        chips.push((
            reaction.emoji.clone(),
            ReactionView {
                glyph: said(glyph),
                picture,
                pictured,
                count: said(words.count(u64::from(reaction.count))),
                mine,
                moved,
                label: said(words.say(&Sentence::Reaction { emoji: said_as, count: reaction.count, yours: mine })),
            },
        ));
        hold.reactions.push(reaction.emoji.clone());
    }
    nested.reactions.set(chips);
    // The bar's quick reactions.
    let mut quick = Vec::new();
    hold.quick.clear();
    for emoji in super::place_rows::quick_reactions(window, place, pane) {
        let Some((glyph, picture, pictured, said_as)) = emoji_face(place, held, &emoji) else { continue };
        quick.push(ReactionView {
            glyph: said(glyph),
            picture,
            pictured,
            count: SharedString::default(),
            mine: false,
            moved: CountMove::None,
            label: said(words.say(&Sentence::ReactWith(said_as))),
        });
        hold.quick.push(emoji);
    }
    super::rows(&nested.quick, quick);
    // The thread it started.
    let thread = message.thread.as_ref().filter(|thread| pane == Pane::Content && !deleted && thread.replies > 0);
    let (thread_said, thread_unread) = match thread {
        Some(thread) => {
            let mut line = words.say(&Sentence::Replies(thread.replies));
            if let Some(at) = thread.last_reply_at.and_then(|at| screens::chat::local(at, open.zone())) {
                line = format!("{line} · {}", words.say(&Sentence::LastReply { at, today: window.today() }));
            }
            let standing = place.thread_standing(&thread.timeline);
            (said(line), standing.followed && standing.unread > 0)
        }
        None => (SharedString::default(), false),
    };
    hold.message = Some(message.id.clone());
    hold.author = Some(message.author.clone());
    let whole = [
        name.clone(),
        stamp.clone(),
        if deleted { words.phrase(Phrase::MessageDeleted).into_owned() } else { body_said.to_string() },
        if message.edited() { words.phrase(Phrase::Edited).into_owned() } else { String::new() },
        thread_said.to_string(),
    ]
    .into_iter()
    .filter(|part| !part.is_empty())
    .collect::<Vec<_>>()
    .join(", ");
    MessageRowView {
        key: SharedString::default(),
        kind: TimelineRow::Message,
        day: SharedString::default(),
        new_mark: if opened == Opened::New { phrase(words, Phrase::NewMark) } else { SharedString::default() },
        starts_run,
        spaced: starts_run && opened == Opened::Row,
        called: place.mentions_me(message),
        author: said(&name),
        author_colour: author_ink.unwrap_or_default(),
        author_coloured: author_ink.is_some(),
        face: face(avatar, None),
        app: if matches!(message.author, Author::App { .. }) {
            phrase(words, Phrase::AppBadge)
        } else {
            SharedString::default()
        },
        stamp: said(stamp),
        author_opens,
        author_card,
        said: said(whole),
        quoted,
        quote_name,
        quote_colour: quote_ink.unwrap_or_default(),
        quote_coloured: quote_ink.is_some(),
        quote_face,
        quote_text,
        quote_said,
        deleted: if deleted { phrase(words, Phrase::MessageDeleted) } else { SharedString::default() },
        body_key,
        body_revision,
        body_selection_start: i32::try_from(selected.start).unwrap_or_default(),
        body_selection_end: i32::try_from(selected.end).unwrap_or_default(),
        code_copied: code_copied.is_some(),
        copied_code: code_copied.and_then(|nth| i32::try_from(nth).ok()).unwrap_or_default(),
        body_said,
        has_body,
        edited: if message.edited() { phrase(words, Phrase::Edited) } else { SharedString::default() },
        edited_tip: edited_tip(message, open, words),
        editing: editing.is_some(),
        edit_text: editing.map(|editing| said(editing.draft.text())).unwrap_or_default(),
        edit_label: phrase(words, Phrase::EditMessage),
        edit_escape: phrase(words, Phrase::EditEscape),
        edit_cancel: phrase(words, Phrase::EditCancel),
        edit_enter: phrase(words, Phrase::EditEnter),
        edit_save: phrase(words, Phrase::EditSave),
        pictures: ModelRc::from(nested.pictures.clone()),
        files: ModelRc::from(nested.files.clone()),
        card,
        reactions: ModelRc::from(nested.reactions.clone()),
        quick: ModelRc::from(nested.quick.clone()),
        add_reaction: if place.may_react(pane) && !message.reactions.is_empty() {
            phrase(words, Phrase::AddReaction)
        } else {
            SharedString::default()
        },
        thread: thread_said,
        thread_unread,
        react: if place.may_react(pane) { phrase(words, Phrase::React) } else { SharedString::default() },
        reply: if place.may_send(pane) { phrase(words, Phrase::Reply) } else { SharedString::default() },
        more: phrase(words, Phrase::MoreActions),
        held: matches!(&open.menu, Some(screens::MenuOf::Message(id)) if *id == message.id)
            || open.picking.as_ref().is_some_and(|picking| picking.target == PickFor::Message(message.id.clone())),
    }
}

/// A body laid out for its row under `key`: the key and revision the view lays it out by, and what it says.
fn body_of(
    window: &Window,
    place: &Place,
    open: &Discussion,
    id: &MessageId,
    body: &screens::chat::Body,
    key: String,
    held: &Held,
) -> (SharedString, i32, SharedString) {
    let words = window.words();
    let opens = |channel: &terms::ChannelId| place.opens_channel(channel);
    let revealed = |spoiler| open.revealed(id, spoiler);
    let hidden = words.phrase(Phrase::SpoilerHidden);
    let colour = |role: &terms::RoleId| place.role_list().role(role).and_then(|role| role.colour);
    let pictured = |emoji: &screens::chat::EmojiId| place.emoji_picture(emoji).is_some();
    let around = screens::chat::Around {
        opens: &opens,
        colour: &colour,
        revealed: &revealed,
        pictured: &pictured,
        hidden: &hidden,
        time: &|time| window.time_said(time),
    };
    let picture =
        |emoji: &screens::chat::EmojiId| place.emoji_picture(emoji).map(|file| slot(held, file, design::Radius::None));
    let made = place_body::made(key, body, &around, &palette(held), &picture);
    (SharedString::from(made.key), made.revision, said(made.said))
}

/// What the "(edited)" mark says when the pointer rests on it: when the message was last edited, in the discussion's
/// zone; nothing while it was not edited.
fn edited_tip(message: &screens::chat::Message, open: &Discussion, words: &Words) -> SharedString {
    message
        .edited_at
        .filter(|_| message.edited())
        .and_then(|at| screens::chat::local(at, open.zone()))
        .map(|at| said(words.say(&Sentence::EditedAt(at))))
        .unwrap_or_default()
}

/// A row with nothing but its day, whole; `new` where the first unread message begins under it, which the line then
/// says with its tag.
fn day_row(day: screens::chat::Date, new: bool, window: &Window) -> MessageRowView {
    let words = window.words();
    MessageRowView {
        kind: TimelineRow::Day,
        day: said(words.say(&Sentence::Day(day))),
        new_mark: if new { phrase(words, Phrase::NewMark) } else { SharedString::default() },
        ..MessageRowView::default()
    }
}

/// The beginning of the discussion: what it is, said.
fn beginning(place: &Place, open: &Discussion, pane: Pane, words: &Words) -> (SharedString, SharedString) {
    let name = called(&place.title(open), words);
    match (&open.owner, pane) {
        (Owner::Thread { .. }, _) => (said(&name), SharedString::default()),
        (Owner::Conversation(_), _) => (said(&name), said(words.say(&Sentence::ConversationStart(name.clone())))),
        (Owner::Channel(id), Pane::Content | Pane::Thread | Pane::Home) => {
            let start = place.private_line(id).unwrap_or_else(|| Sentence::ChannelStart(name.clone()));
            (said(words.say(&Sentence::ChannelWelcome(name))), said(words.say(&start)))
        }
        (Owner::Channel(_), Pane::CallChat) => (
            said(words.say(&Sentence::VoiceChatWelcome(name.clone()))),
            said(words.say(&Sentence::VoiceChatStart(name))),
        ),
    }
}

/// A thread's root as a row of its own, with no tool of a message in the list: it is not one of its rows.
fn root_row(window: &Window, place: &Place, open: &Discussion, pane: Pane, held: &Held) -> Option<MessageRowView> {
    let row = match open.root.as_ref()? {
        Root::Whole(message) => message_row(
            window,
            place,
            open,
            pane,
            message,
            true,
            Opened::Row,
            &Nested::new(),
            &mut RowHold::default(),
            held,
        ),
        Root::Brief { message, preview } => brief_row(window, place, open, pane, message, preview.as_ref()?, held),
    };
    Some(MessageRowView {
        author_opens: false,
        add_reaction: SharedString::default(),
        thread: SharedString::default(),
        react: SharedString::default(),
        reply: SharedString::default(),
        more: SharedString::default(),
        held: false,
        ..row
    })
}

/// A root known only by the brief a list carried: who wrote it, when, and its words.
fn brief_row(
    window: &Window,
    place: &Place,
    open: &Discussion,
    pane: Pane,
    id: &MessageId,
    brief: &screens::Brief,
    held: &Held,
) -> MessageRowView {
    let words = window.words();
    let author = brief.from.clone().map(Author::Member);
    let shown = author.as_ref().map(|author| place.author(open, author));
    let name = shown
        .as_ref()
        .and_then(|shown| shown.name.clone())
        .unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
    let author_ink = shown.as_ref().and_then(|shown| shown_ink(shown, &palette(held)));
    let avatar = person_avatar(
        &name,
        shown.as_ref().map_or(Colouring::Plain, shown_colouring),
        shown.as_ref().and_then(|shown| shown.picture),
        false,
        &palette(held),
        &mut held.pictures.borrow_mut(),
    );
    let stamp = screens::chat::local(brief.at, open.zone())
        .map(|at| words.say(&Sentence::MessageAt { at, today: window.today() }))
        .unwrap_or_default();
    let body = screens::chat::Body::plain(brief.text.as_str());
    let has_body = !body.text().is_empty();
    let (body_key, body_revision, body_said) = body_of(window, place, open, id, &body, format!("{pane:?}:root"), held);
    let whole = [name.as_str(), stamp.as_str(), body_said.as_str()]
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    MessageRowView {
        kind: TimelineRow::Message,
        starts_run: true,
        spaced: true,
        author: said(&name),
        author_colour: author_ink.unwrap_or_default(),
        author_coloured: author_ink.is_some(),
        face: face(avatar, None),
        stamp: said(stamp),
        said: said(whole),
        body_key,
        body_revision,
        body_said,
        has_body,
        ..MessageRowView::default()
    }
}

/// The list of the pane: the window of its rows to build, under what stands over them.
fn list_state(
    window: &Window,
    place: &Place,
    open: &Discussion,
    pane: Pane,
    hold: &mut Hold,
    held: &Held,
) -> ListState {
    let words = window.words();
    let look = window.look();
    let zoom = held.zoom.get();
    let root = if open.at_start() && matches!(open.owner, Owner::Thread { .. }) {
        root_row(window, place, open, pane, held)
    } else {
        None
    };
    let replies = match (&root, open.reply_count()) {
        (Some(_), count) if count > 0 => said(words.say(&Sentence::Replies(count))),
        _ => SharedString::default(),
    };
    let mut heads = Vec::new();
    match root {
        Some(root) => heads.push((ListKey::Root, MessageRowView { kind: TimelineRow::Root, ..root })),
        None if open.at_start() && !open.is_blank() => {
            heads.push((ListKey::Start, MessageRowView { kind: TimelineRow::Start, ..MessageRowView::default() }));
        }
        None => {}
    }
    if open.reading_older() {
        heads.push((ListKey::Loading, MessageRowView { kind: TimelineRow::Loading, ..MessageRowView::default() }));
    }
    let mut build = |line: &TimelineLine<'_>, nested: &Nested, kept: &mut RowHold| match line {
        TimelineLine::Day { day, new } => day_row(*day, *new, window),
        TimelineLine::Message { message, starts_run, opened } => {
            message_row(window, place, open, pane, message, *starts_run, *opened, nested, kept, held)
        }
    };
    hold.timeline.show(window, place, open, pane, heads, held, &mut build);
    let person = place.conversation_member(open).cloned();
    let palette = palette(held);
    let title = called(&place.title(open), words);
    let avatar = person_avatar(
        &title,
        person.as_ref().map_or(Colouring::Plain, |user_id| {
            Colouring::Called(screens::colour_of(
                user_id,
                place.directory().person(user_id).and_then(|person| person.colour),
            ))
        }),
        person.as_ref().and_then(|user_id| place.picture_of(user_id)),
        false,
        &palette,
        &mut held.pictures.borrow_mut(),
    );
    let (welcome, began) = beginning(place, open, pane, words);
    if hold.which.0.as_ref() != Some(&open.owner) {
        hold.which = (Some(open.owner.clone()), hold.which.1.wrapping_add(1));
    }
    ListState {
        which: hold.which.1,
        new_label: phrase(words, Phrase::NewMessages),
        rests_on_end: !matches!(open.owner, Owner::Thread { .. }),
        replies,
        welcome,
        began,
        blank: open.is_blank(),
        person: matches!(open.owner, Owner::Conversation(_)),
        face: face(
            avatar,
            person
                .as_ref()
                .map(|user_id| screens::StatusWord::of(place.directory().presence(user_id)))
                .filter(|status| *status != screens::StatusWord::Offline),
        ),
        loading: if open.reading_older() { phrase(words, Phrase::LoadingOlder) } else { SharedString::default() },
        size_factor: look.messages.size.factor(),
        gap: look.messages.gap.space() * zoom,
        heads: ModelRc::from(hold.timeline.heads.clone()),
        rows: ModelRc::from(hold.timeline.list.clone()),
    }
}

/// Where the list of the pane is: the rows it holds the view by, the room the rows not built take, and where the model
/// last put it; set apart from the rows so a scroll changes only what reads it.
fn list_place(open: &Discussion, hold: &Hold, zoom: f32) -> ListPlace {
    let built = hold.timeline.window();
    let (put_key, put_foot, put_offset) = match open.put_at() {
        Scroll::Newest => (SharedString::default(), false, 0.0),
        Scroll::Foot(row) => (super::place_rows::named(row), true, 0.0),
        Scroll::At { row, offset } => (super::place_rows::named(row), false, *offset),
    };
    let (anchor, anchor_foot) =
        open.anchor().map_or_else(Default::default, |(row, foot)| (super::place_rows::named(row), foot));
    ListPlace {
        moved: counter(open.moved()),
        put_newest: *open.put_at() == Scroll::Newest,
        put_key,
        put_foot,
        put_offset: put_offset * zoom,
        put_from_end: open.put_from_end() * zoom,
        anchor,
        anchor_foot,
        before: built.before * zoom,
        after: built.after * zoom,
    }
}

/// What a chooser's matches are grouped under.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Heading {
    Members,
    Roles,
    Everyone,
    Channels,
    Emoji,
}

impl Heading {
    /// The group `choice` is listed in.
    fn of(choice: &Choice) -> Heading {
        match choice {
            Choice::Member { .. } => Heading::Members,
            Choice::Role { .. } => Heading::Roles,
            Choice::Everyone | Choice::Here => Heading::Everyone,
            Choice::Channel { .. } => Heading::Channels,
            Choice::Custom(_) | Choice::Unicode(_) => Heading::Emoji,
        }
    }

    /// Its words, for what is typed after `query`'s trigger.
    fn said(self, query: &screens::chat::Query, words: &Words) -> String {
        match self {
            Heading::Members => words.phrase(Phrase::ChooserMembers).into_owned(),
            Heading::Roles => words.phrase(Phrase::ChooserRoles).into_owned(),
            Heading::Everyone => words.phrase(Phrase::ChooserEveryone).into_owned(),
            Heading::Channels => words.phrase(Phrase::ChooserChannels).into_owned(),
            Heading::Emoji => words.say(&Sentence::EmojiMatching(query.text.clone())),
        }
    }
}

/// The chooser's name for a screen reader: what its trigger looks for.
fn chooser_label(query: &screens::chat::Query, words: &Words) -> SharedString {
    match query.trigger {
        screens::chat::Trigger::Member => phrase(words, Phrase::Mentions),
        screens::chat::Trigger::Channel => phrase(words, Phrase::ChooserChannels),
        screens::chat::Trigger::Emoji => said(Heading::Emoji.said(query, words)),
    }
}

/// The chooser's rows of `choosing`, each group's first under its heading.
fn choice_views(
    place: &Place,
    open: &Discussion,
    choosing: &screens::Choosing,
    words: &Words,
    held: &Held,
) -> Vec<ChooserRowView> {
    let palette = palette(held);
    let mut last = None;
    choosing
        .choices
        .iter()
        .map(|choice| {
            let heading = Heading::of(choice);
            let mut view = choice_view(place, open, choice, words, &palette, held);
            if last != Some(heading) {
                view.heading = said(heading.said(&choosing.query, words));
            }
            last = Some(heading);
            view
        })
        .collect()
}

/// The chooser's row of a choice.
fn choice_view(
    place: &Place,
    open: &Discussion,
    choice: &Choice,
    words: &Words,
    palette: &design::Palette,
    held: &Held,
) -> ChooserRowView {
    let mut view = ChooserRowView { mark: ChooserMark::Everyone, ..ChooserRowView::default() };
    match choice {
        Choice::Member { id, name, colour } => {
            let avatar = person_avatar(
                name,
                Colouring::Called(screens::colour_of(id, *colour)),
                place.picture_of(id),
                false,
                palette,
                &mut held.pictures.borrow_mut(),
            );
            view.name = said(name);
            view.mark = ChooserMark::Person;
            view.face = face(avatar, None);
        }
        Choice::Role { name, colour, .. } => {
            view.name = said(format!("@{name}"));
            view.mark = ChooserMark::Role;
            view.coloured = colour.is_some();
            view.colour = colour.map(|colour| super::said::rgb(screens::colour::rgb(colour))).unwrap_or_default();
        }
        Choice::Everyone => {
            view.name = said("@everyone");
            view.secondary = said(words.say(&Sentence::EveryoneNote(called(&place.title(open), words))));
        }
        Choice::Here => {
            view.name = said("@here");
            view.secondary = phrase(words, Phrase::HereNote);
        }
        Choice::Channel { name, voice, category, .. } => {
            view.name = said(name);
            view.secondary = said(category.as_deref().unwrap_or_default());
            view.mark = if *voice { ChooserMark::VoiceChannel } else { ChooserMark::TextChannel };
        }
        Choice::Custom(custom) => {
            view.name = said(custom.written());
            view.secondary = said(place.server().shown());
            view.mark = ChooserMark::Picture;
            view.picture = slot(held, custom.file, design::Radius::None);
        }
        Choice::Unicode(each) => {
            view.name = said(format!(":{}:", each.shortcode().unwrap_or(each.name())));
            view.mark = ChooserMark::Emoji;
            view.glyph = said(each.as_str());
        }
    }
    view
}

/// The composer and what stands over and under it.
#[expect(clippy::too_many_lines, reason = "one composer, every part of it as Slint draws it")]
fn composer(
    window: &Window,
    place: &Place,
    open: &Discussion,
    pane: Pane,
    pad: f32,
    hold: &mut Hold,
    held: &Held,
) -> ComposerView {
    let words = window.words();
    let composing = place.composing(&open.compose);
    let draft = composing.map(|composing| &composing.draft);
    let title = called(&place.title(open), words);
    let named = match (&open.owner, pane) {
        (Owner::Conversation(_), _) => words.say(&Sentence::MessagePerson(title)),
        (Owner::Thread { .. }, _) => words.phrase(Phrase::ReplyInThread).into_owned(),
        (Owner::Channel(_), Pane::CallChat) => words.say(&Sentence::MessageVoiceChannel(title)),
        (Owner::Channel(_), Pane::Content | Pane::Thread | Pane::Home) => words.say(&Sentence::MessageChannel(title)),
    };
    let text = draft.map_or("", screens::chat::Draft::text);
    // The reply.
    let reply = match composing.and_then(|composing| composing.reply.as_ref()) {
        Some(reply) => {
            let who = match open.quote(&screens::chat::Reply { id: reply.to.clone(), place: reply.place }) {
                Some(Quoted::Message(message)) => shown_name(&place.author(open, &message.author), words),
                Some(Quoted::Deleted) | None => words.phrase(Phrase::FormerMember).into_owned(),
            };
            ReplyView {
                shown: true,
                label: phrase(words, Phrase::ReplyingTo),
                name: said(who),
                mention: reply.mention_author,
                mention_label: phrase(words, if reply.mention_author { Phrase::MentionOn } else { Phrase::MentionOff }),
                mention_name: phrase(words, Phrase::MentionAuthor),
                cancel: phrase(words, Phrase::CancelReply),
            }
        }
        None => ReplyView::default(),
    };
    // The files.
    hold.uploads =
        composing.map(|composing| composing.files().iter().map(|file| file.upload).collect()).unwrap_or_default();
    super::rows(
        &hold.files,
        composing.map(|composing| composing.files()).unwrap_or_default().iter().map(|file| {
            let (kind, progress, said_as) = match &file.state {
                AttachState::Sending { sent, of } => (
                    PendingKind::Uploading,
                    of.map_or(0.0, |of| fraction(*sent, of)),
                    of.map_or_else(
                        || words.phrase(Phrase::Uploading).into_owned(),
                        |size| words.say(&Sentence::UploadProgress { sent: *sent, size }),
                    ),
                ),
                AttachState::Ready { size, .. } => {
                    (PendingKind::Ready, 1.0, size.map(|size| words.bytes(size)).unwrap_or_default())
                }
                AttachState::Refused(why) => (PendingKind::Refused, 0.0, words.say(why)),
            };
            // Once up, a picture is shown by its file, as the message will show it.
            let picture = match file.state {
                AttachState::Ready { file, .. } => Some(held.pictures.borrow_mut().slot(&Painted::Picture {
                    picture: file,
                    radius: design::Radius::S,
                    faint: false,
                })),
                AttachState::Sending { .. } | AttachState::Refused(_) => None,
            };
            PendingView {
                pictured: picture.is_some(),
                picture: picture.unwrap_or_default(),
                name: said(file.name.as_str()),
                kind,
                progress,
                said: said(said_as),
                covered: file.covered(),
                menu_open: composing.and_then(screens::Composing::menu) == Some(file.upload),
                spoiler_item: phrase(
                    words,
                    if file.cover == proto::rules::Cover::Spoiler {
                        Phrase::SpoilerAttachmentRemove
                    } else {
                        Phrase::SpoilerAttachment
                    },
                ),
                cancel: match file.state {
                    AttachState::Sending { .. } => phrase(words, Phrase::CancelUpload),
                    AttachState::Ready { .. } | AttachState::Refused(_) => {
                        said(words.say(&Sentence::RemoveFile(file.name.as_str().to_owned())))
                    }
                },
            }
        }),
    );
    // The link bar.
    let preview = match place.link_preview(&open.compose) {
        Some(LinkPreviewShown::Loading(host)) => PreviewBarView {
            shown: true,
            said: said(words.say(&Sentence::PreviewWaiting(host.to_owned()))),
            host: said(host),
            title: SharedString::default(),
            loading: true,
            remove: phrase(words, Phrase::RemovePreview),
        },
        Some(LinkPreviewShown::Ready(made)) => PreviewBarView {
            shown: true,
            said: said(format!("{} · {}", made.host(), made.title)),
            host: said(made.host()),
            title: said(&made.title),
            loading: false,
            remove: phrase(words, Phrase::RemovePreview),
        },
        None => PreviewBarView::default(),
    };
    // The chooser.
    let choosing = place.choosing(&open.compose);
    super::rows(
        &hold.choices,
        choosing.as_ref().map(|choosing| choice_views(place, open, choosing, words, held)).unwrap_or_default(),
    );
    // What was refused, and what is behind.
    let problems: Vec<SharedString> = open
        .refused
        .as_ref()
        .map(|failed| said(words.say(&words::failure::said(failed))))
        .into_iter()
        .chain(open.notice.as_ref().map(|notice| said(words.say(notice))))
        .collect();
    super::rows(&hold.problems, problems);
    let writable = place.may_send(pane);
    let gone = if writable {
        SharedString::default()
    } else {
        match place.composer_gone(open) {
            Some(gone) => {
                let name = gone.name.unwrap_or_else(|| words.phrase(Phrase::FormerMember).into_owned());
                said(words.say(&Sentence::NoLongerHere(name)))
            }
            None => said(words.say(&Sentence::CannotSend(called(&place.title(open), words)))),
        }
    };
    let typing = open
        .timeline_id()
        .and_then(|timeline| place.typing(timeline, window.now()))
        .map(|typers| match typers {
            Typers::One(name) => words.say(&Sentence::OneTyping(name)),
            Typers::Two(first, second) => words.say(&Sentence::TwoTyping(first, second)),
            Typers::Several => words.phrase(Phrase::SeveralTyping).into_owned(),
        })
        .unwrap_or_default();
    let count = draft.and_then(screens::chat::Draft::shown_count).map(|count| {
        let most = u64::try_from(proto::rules::MAX_MESSAGE_CHARS).unwrap_or(u64::MAX);
        words.of_most(u64::try_from(count).unwrap_or(u64::MAX), most)
    });
    let sendable = draft.is_some_and(|draft| {
        draft.body(composing.map_or(proto::rules::Carries::Nothing, |composing| composing.carries())).is_ok()
    }) && composing.is_none_or(screens::Composing::files_ready);
    let over = draft.is_some_and(screens::chat::Draft::over);
    ComposerView {
        pad,
        writable,
        gone,
        text: said(text),
        placeholder: said(&named),
        caret: bytes_of(text, composing.and_then(screens::Composing::caret).unwrap_or_else(|| text.chars().count())),
        caret_moved: composing.map_or(0, |composing| counter(composing.caret_moved())),
        sel_anchor: composing.and_then(screens::Composing::sel).map_or(0, |(anchor, _)| bytes_of(text, anchor)),
        sel_focus: composing.and_then(screens::Composing::sel).map_or(0, |(_, focus)| bytes_of(text, focus)),
        sel_moved: composing.map_or(0, |composing| counter(composing.sel_moved())),
        focus_asked: composing.map_or(0, |composing| counter(composing.focus_asked())),
        reply,
        files: ModelRc::from(hold.files.clone()),
        files_label: phrase(words, Phrase::FilesToSend),
        spoiler_word: phrase(words, Phrase::SpoilerCover),
        reveal_label: phrase(words, Phrase::SpoilerReveal),
        more_label: phrase(words, Phrase::MoreActions),
        edit_label: phrase(words, Phrase::EditAttachment),
        note: composing
            .and_then(screens::Composing::notice)
            .map(|noticed| said(words.say(noticed)))
            .unwrap_or_default(),
        preview,
        count: count.map(said).unwrap_or_default(),
        over,
        attach: if place.may_attach(pane) { phrase(words, Phrase::AttachFile) } else { SharedString::default() },
        emoji: phrase(words, Phrase::Emoji),
        emoji_open: open.picking.as_ref().is_some_and(|picking| picking.target == PickFor::Composer),
        send: phrase(words, if over { Phrase::TooLongToSend } else { Phrase::Send }),
        sendable,
        choosing: choosing.is_some(),
        choose_label: choosing.as_ref().map(|choosing| chooser_label(&choosing.query, words)).unwrap_or_default(),
        choices: ModelRc::from(hold.choices.clone()),
        selected: choosing.as_ref().map_or(0, |choosing| i32::try_from(choosing.selected).unwrap_or(0)),
        typing: said(typing),
        problems: ModelRc::from(hold.problems.clone()),
        behind: if open.behind_present() { phrase(words, Phrase::ViewingOlder) } else { SharedString::default() },
        jump: phrase(words, Phrase::JumpToPresent),
    }
}

/// How far `sent` of `of` bytes is, from 0 to 1.
fn fraction(sent: u64, of: u64) -> f32 {
    const STEPS: u16 = 1000;
    let steps = sent.saturating_mul(u64::from(STEPS)).checked_div(of).unwrap_or(0).min(u64::from(STEPS));
    f32::from(u16::try_from(steps).unwrap_or(STEPS)) / f32::from(STEPS)
}

/// The pinned messages.
fn pins(window: &Window, place: &Place, open: &Discussion, pane: Pane, hold: &mut Hold, held: &Held) -> PinsView {
    let words = window.words();
    let Some(pinned) = open.pins.as_ref() else {
        hold.pinned.clear();
        super::rows(&hold.pins, std::iter::empty());
        return PinsView::default();
    };
    let palette = palette(held);
    let (mut cards, mut keys) = (Vec::new(), Vec::new());
    for message in pinned.pinned.items() {
        let Some(body) = message.body.as_ref() else { continue };
        let shown = place.author(open, &message.author);
        let name = shown_name(&shown, words);
        let avatar = person_avatar(
            &name,
            shown_colouring(&shown),
            shown.picture,
            false,
            &palette,
            &mut held.pictures.borrow_mut(),
        );
        let has_body = !body.text().is_empty();
        let code_copied = open.code_copied(&message.id, CodeIn::Pins, window.now());
        let (body_key, body_revision) = if has_body {
            let key = format!("{pane:?}:pin:{}", message.id.as_str());
            let (key, revision, _) = body_of(window, place, open, &message.id, body, key, held);
            (key, revision)
        } else {
            (SharedString::default(), 0)
        };
        cards.push(PinCardView {
            name: said(&name),
            face: face(avatar, None),
            at: screens::chat::local(message.created_at, open.zone())
                .map(|at| said(words.say(&Sentence::PinnedAt { at, today: window.today() })))
                .unwrap_or_default(),
            text: if body.text().is_empty() { phrase(words, Phrase::FilesAlone) } else { said(unmarked(body, false)) },
            body_key,
            body_revision,
            has_body,
            jump: phrase(words, Phrase::Jump),
            unpin: if place.may_pin(pane, message) { phrase(words, Phrase::Unpin) } else { SharedString::default() },
            code_copied: code_copied.is_some(),
            copied_code: code_copied.and_then(|nth| i32::try_from(nth).ok()).unwrap_or_default(),
        });
        keys.push((message.id.clone(), message.place));
    }
    let note = if let Some(failed) = pinned.failed.as_ref() {
        said(words.say(&words::failure::said(failed)))
    } else if cards.is_empty() && !pinned.reading {
        phrase(words, Phrase::NoPins)
    } else {
        SharedString::default()
    };
    hold.pinned = keys;
    super::rows(&hold.pins, cards);
    PinsView {
        open: true,
        label: phrase(words, Phrase::PinnedMessages),
        cards: ModelRc::from(hold.pins.clone()),
        note,
        more: if pinned.pinned.more() { phrase(words, Phrase::ShowMore) } else { SharedString::default() },
    }
}

/// The picture viewer.
fn viewer(window: &Window, place: &Place, open: &Discussion, hold: &mut Hold, held: &Held) -> ViewerView {
    let words = window.words();
    let Some((_, file)) = open.viewed() else {
        hold.viewing = None;
        return ViewerView::default();
    };
    hold.viewing = Some((file.file, file.name.clone()));
    let fetched = place.fetched(&file.file);
    let thumbnail = file.picture.and_then(|picture| picture.thumbnail);
    let (shown, failed) = match fetched {
        Some(screens::Fetched::Ready) => (Some(file.file), false),
        Some(screens::Fetched::Failed) => (thumbnail, true),
        Some(screens::Fetched::Asked) | None => (thumbnail, false),
    };
    let note = match (failed, file.picture) {
        (true, _) => words.phrase(Phrase::PictureNotFetched).into_owned(),
        (false, Some(shape)) => {
            words.say(&Sentence::PictureNote { width: shape.width, height: shape.height, size: file.size })
        }
        (false, None) => words.say(&Sentence::FileNote { size: file.size, name: file.name.as_str().to_owned() }),
    };
    let steps = open.viewer_steps();
    ViewerView {
        open: true,
        picture: shown.map_or(0, |picture| slot(held, picture, design::Radius::None)),
        pictured: shown.is_some(),
        name: said(file.name.as_str()),
        note: said(note),
        steps,
        arrows: steps && !window.mobile(),
        previous: phrase(words, Phrase::PreviousAttachment),
        next: phrase(words, Phrase::NextAttachment),
        save: phrase(words, Phrase::Save),
        close: phrase(words, Phrase::Close),
        width: file.picture.map_or(0, |shape| i32::try_from(shape.width).unwrap_or(0)),
        height: file.picture.map_or(0, |shape| i32::try_from(shape.height).unwrap_or(0)),
    }
}

/// The view of one pane, and where its list is.
fn pane_view(
    window: &Window,
    place: &Place,
    open: Option<&Discussion>,
    pane: Pane,
    around: Around,
    hold: &mut Hold,
    held: &Held,
) -> (DiscussionView, ListPlace) {
    let Some(open) = open else {
        hold.clear();
        return (DiscussionView::default(), ListPlace::default());
    };
    hold.place = Some(place.id());
    let header = header(window, place, open, pane, around, hold, held);
    let list = list_state(window, place, open, pane, hold, held);
    let list_place = list_place(open, hold, held.zoom.get());
    let composer = composer(window, place, open, pane, around.composer_pad * held.zoom.get(), hold, held);
    let picker = picker::view(window, place, open.picking.as_ref(), &mut hold.picker, held);
    let pins = pins(window, place, open, pane, hold, held);
    let viewer = viewer(window, place, open, hold, held);
    let view = DiscussionView {
        shown: true,
        header,
        list,
        composer,
        picker,
        pins,
        viewer,
        drop: window
            .drop_target()
            .filter(|target| target.pane == pane)
            .map(|target| said(window.words().say(&target.note)))
            .unwrap_or_default(),
        drop_title: phrase(window.words(), Phrase::DropToAttach),
        side: screens::frame::message_side(
            pane,
            match pane {
                Pane::Content | Pane::Home => around.channel_width,
                Pane::Thread => 0.0,
                Pane::CallChat => around.call_chat_width,
            },
        ) * held.zoom.get(),
    };
    (view, list_place)
}

/// Sets every pane of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held, around: Around) {
    let global = ui.global::<Chat<'_>>();
    let mut kept = held.placed.chat.borrow_mut();
    // The conversation Home shows is the seat of the one server that holds it.
    let home_place =
        window.places().iter().find(|place| place.home_discussion().is_some()).filter(|_| window.seat_shown());
    let (mut home, home_place_at) = match home_place {
        Some(place) => pane_view(window, place, place.home_discussion(), Pane::Home, around, &mut kept.home, held),
        None => {
            kept.home.clear();
            (DiscussionView::default(), ListPlace::default())
        }
    };
    // A phone's sheet lists its discussion's pins, so the popover over the list stands down.
    let sheet = window.details().map(|shown| shown.open.pane);
    let mut sheet_pins = (PinsView::default(), DiscussionSlot::Content);
    if sheet == Some(Pane::Home) {
        sheet_pins = (std::mem::take(&mut home.pins), DiscussionSlot::Home);
    }
    super::update(&global.get_home(), home, |now| global.set_home(now));
    super::update(&global.get_home_place(), home_place_at, |now| global.set_home_place(now));
    let titles: Vec<SharedString> =
        [Phrase::AlertNote, Phrase::AlertTip, Phrase::AlertImportant, Phrase::AlertWarning, Phrase::AlertCaution]
            .into_iter()
            .map(|alert| phrase(window.words(), alert))
            .collect();
    let bodies = ui.global::<BodyFlows<'_>>();
    super::update(&bodies.get_alert_titles().iter().collect::<Vec<_>>(), titles.clone(), |now| {
        bodies.set_alert_titles(ModelRc::from(Rc::new(VecModel::from(now))));
    });
    super::update(&bodies.get_copy_code(), phrase(window.words(), Phrase::CopyCode), |now| bodies.set_copy_code(now));
    super::update(&bodies.get_copied(), phrase(window.words(), Phrase::CopiedShort), |now| bodies.set_copied(now));
    let Some(place) = window.open() else {
        for slot in [DiscussionSlot::Content, DiscussionSlot::Thread, DiscussionSlot::CallChat] {
            kept.hold_mut(slot).clear();
        }
        super::details::show(window, ui, held, sheet_pins);
        super::update(&global.get_content(), DiscussionView::default(), |now| global.set_content(now));
        super::update(&global.get_thread(), DiscussionView::default(), |now| global.set_thread(now));
        super::update(&global.get_call_chat(), DiscussionView::default(), |now| global.set_call_chat(now));
        super::update(&global.get_content_place(), ListPlace::default(), |now| global.set_content_place(now));
        super::update(&global.get_thread_place(), ListPlace::default(), |now| global.set_thread_place(now));
        super::update(&global.get_call_chat_place(), ListPlace::default(), |now| global.set_call_chat_place(now));
        return;
    };
    let (mut content, content_place) =
        pane_view(window, place, place.discussion(), Pane::Content, around, &mut kept.content, held);
    if sheet == Some(Pane::Content) {
        sheet_pins = (std::mem::take(&mut content.pins), DiscussionSlot::Content);
    }
    super::details::show(window, ui, held, sheet_pins);
    let (thread, thread_place) = pane_view(window, place, place.thread(), Pane::Thread, around, &mut kept.thread, held);
    let (call_chat, call_chat_place) =
        pane_view(window, place, place.call_chat(), Pane::CallChat, around, &mut kept.call_chat, held);
    kept.next_tone = {
        let tone = window.emoji_picks().tone;
        let at = TONES.iter().position(|each| *each == tone).unwrap_or(0);
        TONES.get((at + 1) % TONES.len()).copied().unwrap_or(SkinTone::Default)
    };
    super::update(&global.get_content(), content, |now| global.set_content(now));
    super::update(&global.get_thread(), thread, |now| global.set_thread(now));
    super::update(&global.get_call_chat(), call_chat, |now| global.set_call_chat(now));
    super::update(&global.get_content_place(), content_place, |now| global.set_content_place(now));
    super::update(&global.get_thread_place(), thread_place, |now| global.set_thread_place(now));
    super::update(&global.get_call_chat_place(), call_chat_place, |now| global.set_call_chat_place(now));
}

/// The server and pane `slot` is of, and what is held for its rows.
fn at<R>(held: &Held, slot: DiscussionSlot, then: impl FnOnce(PlaceId, Pane, &Hold) -> Option<R>) -> Option<R> {
    let kept = held.placed.chat.borrow();
    let hold = kept.hold(slot);
    then(hold.place?, pane_of(slot), hold)
}

/// The message `index` of `slot`'s rows holds, and its row.
fn row_of<R>(
    held: &Held,
    slot: DiscussionSlot,
    index: i32,
    then: impl FnOnce(PlaceId, Pane, &RowHold) -> Option<R>,
) -> Option<R> {
    at(held, slot, |id, pane, hold| then(id, pane, hold.timeline.holds.get(usize::try_from(index).ok()?)?))
}

/// The panes' own callbacks.
#[expect(clippy::too_many_lines, reason = "one line to say what each callback of the panes does")]
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Chat<'_>>();
    // A message of the discussion in `slot`, sent when the pane is of a server.
    let said_in = |sent: &Send, kept: &Rc<Held>, slot: DiscussionSlot, message: DiscussionMessage| {
        if let Some((id, pane)) = at(kept, slot, |id, pane, _| Some((id, pane))) {
            sent(WindowMessage::At(id, pane.carrying(message)));
        }
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_back(move |slot| {
        let Some((id, closes)) = at(&kept, slot, |id, _, hold| Some((id, hold.back_closes_thread))) else { return };
        let message = if closes { TalkMessage::CloseThread } else { TalkMessage::Back };
        sent(WindowMessage::At(id, PlaceMessage::Talk(message)));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_close(move |slot| match slot {
        DiscussionSlot::CallChat => sent(WindowMessage::CloseCallChat),
        DiscussionSlot::Thread | DiscussionSlot::Content => {
            if let Some(id) = at(&kept, slot, |id, _, _| Some(id)) {
                sent(WindowMessage::At(id, PlaceMessage::Talk(TalkMessage::CloseThread)));
            }
        }
        // A conversation at Home has no close: its header offers none.
        DiscussionSlot::Home => {}
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_topic(move |slot| {
        if let Some(id) = at(&kept, slot, |id, _, _| Some(id)) {
            sent(WindowMessage::OpenTopic(id));
        }
    });
    let sent = send.clone();
    global.on_channels(move || sent(WindowMessage::ToggleChannels));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_tool(move |slot, kind| {
        let Some((id, pane)) = at(&kept, slot, |id, pane, _| Some((id, pane))) else { return };
        sent(match kind {
            ToolKind::More => WindowMessage::MoreMenu(id, pane),
            ToolKind::Details => WindowMessage::Details(id, pane),
            ToolKind::Threads => WindowMessage::Tool(id, pane, Slot::Threads),
            ToolKind::Pins => WindowMessage::Tool(id, pane, Slot::Pins),
            ToolKind::Bell => WindowMessage::Tool(id, pane, Slot::Bell),
            ToolKind::Members => WindowMessage::Tool(id, pane, Slot::Members),
            ToolKind::Star => WindowMessage::Tool(id, pane, Slot::Star),
        });
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_follow(move |slot| {
        let Some((id, follow)) = at(&kept, slot, |id, _, hold| Some((id, hold.follow.clone()))) else { return };
        if let Some((timeline, follow)) = follow {
            sent(WindowMessage::At(id, PlaceMessage::Talk(TalkMessage::Follow { timeline, follow })));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pins(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::TogglePins));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_scrolled(move |slot, from_end, viewport| {
        let zoom = kept.zoom.get();
        let (from_end, viewport) = (super::unzoomed(from_end, zoom), super::unzoomed(viewport, zoom));
        said_in(&sent, &kept, slot, DiscussionMessage::Scrolled { from_end, viewport });
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_measured(move |slot, key, height| {
        let Some(row) = at(&kept, slot, |_, _, hold| hold.timeline.keyed(&key)) else { return };
        let height = super::unzoomed(height, kept.zoom.get());
        said_in(&sent, &kept, slot, DiscussionMessage::Measured { row, height });
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_flicked(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::Flicked));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_author(move |slot, index| {
        let Some((id, message, author)) =
            row_of(&kept, slot, index, |id, _, row| Some((id, row.message.clone()?, row.author.clone()?)))
        else {
            return;
        };
        match author {
            Author::Member(user_id) => sent(WindowMessage::Person(id, user_id, PersonFrom::Author(message))),
            Author::App { .. } => sent(WindowMessage::AppAbout(id, message)),
            Author::Former(_) => {}
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_linked(move |slot, index, at| {
        let press = row_of(&kept, slot, index, |id, _, row| {
            let press = flow::press(row.body.as_deref()?, usize::try_from(at).ok()?)?;
            Some((id, row.message.clone()?, press))
        });
        let Some((id, message, press)) = press else { return };
        match press {
            Press::Person(user_id) => sent(WindowMessage::Clicked(id, Clicked::Mention(user_id))),
            Press::Role(role) => sent(WindowMessage::Clicked(id, Clicked::Role(role))),
            Press::Channel(channel) => sent(WindowMessage::Clicked(id, Clicked::Channel(channel))),
            Press::Link(link) => sent(WindowMessage::Clicked(id, Clicked::Link(link))),
            Press::Spoiler(spoiler) => said_in(&sent, &kept, slot, DiscussionMessage::Reveal(message, spoiler)),
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_body_pressed(move |slot, index, x, y| {
        let spot =
            row_of(&kept, slot, index, |_, _, row| Some((row.key.clone()?, flow::spot(row.body.as_deref()?, x, y)?)));
        if let Some((row, spot)) = spot {
            said_in(&sent, &kept, slot, DiscussionMessage::Pressed { row, spot });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_body_dragged(move |slot, index, x, y| {
        let spot = row_of(&kept, slot, index, |_, _, row| flow::spot(row.body.as_deref()?, x, y));
        if let Some(spot) = spot {
            said_in(&sent, &kept, slot, DiscussionMessage::Dragged(spot));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_body_released(move |slot, _| said_in(&sent, &kept, slot, DiscussionMessage::Released));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_copy_selection(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::CopySelection));
    let bodies = ui.global::<BodyFlows<'_>>();
    bodies.on_laid(|key, _, width, window, setting, titles| {
        let setting = flow::Setting {
            alert_titles: titles.iter().map(|title| title.to_string()).collect(),
            ..flow::Setting::from(&setting)
        };
        flow::laid(&key, width, window * design::CODE_BLOCK_MOST_SHARE, &setting)
            .map(BodyLaid::from)
            .unwrap_or_default()
    });
    bodies.on_selected(|key, _, width, window, setting, start, end| {
        let range = usize::try_from(start).unwrap_or_default()..usize::try_from(end).unwrap_or_default();
        let most = window * design::CODE_BLOCK_MOST_SHARE;
        flow::rect_model(flow::selection(&key, width, most, &flow::Setting::from(&setting), range))
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_copy_code(move |slot, index, nth| {
        let message = row_of(&kept, slot, index, |_, _, row| row.message.clone());
        if let (Some(message), Ok(block)) = (message, usize::try_from(nth)) {
            said_in(&sent, &kept, slot, DiscussionMessage::CopyCode { message, block, from: CodeIn::Timeline });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_quote(move |slot, index| {
        if let Some(place) = row_of(&kept, slot, index, |_, _, row| row.quoted) {
            said_in(&sent, &kept, slot, DiscussionMessage::Jump(place));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picture(move |slot, index, at| {
        let shown = row_of(&kept, slot, index, |_, _, row| {
            Some((row.message.clone()?, row.pictures.get(usize::try_from(at).ok()?)?.0))
        });
        if let Some((message, file)) = shown {
            said_in(&sent, &kept, slot, DiscussionMessage::View { message, file });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picture_menu(move |slot, index, at| {
        let shown = row_of(&kept, slot, index, |_, _, row| {
            Some((row.message.clone()?, row.pictures.get(usize::try_from(at).ok()?)?.0))
        });
        if let Some((message, file)) = shown {
            said_in(&sent, &kept, slot, DiscussionMessage::PictureMenu { message, file });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_save(move |slot, index, at| {
        let file = row_of(&kept, slot, index, |_, _, row| row.files.get(usize::try_from(at).ok()?).cloned());
        if let Some((file, name)) = file {
            said_in(&sent, &kept, slot, DiscussionMessage::Save { file, name });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_uncover(move |slot, index, at| {
        let shown = row_of(&kept, slot, index, |_, _, row| {
            Some((row.message.clone()?, row.files.get(usize::try_from(at).ok()?)?.0))
        });
        if let Some((message, file)) = shown {
            said_in(&sent, &kept, slot, DiscussionMessage::Uncover(message, file));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_card(move |slot, index| {
        if let Some((id, link)) = row_of(&kept, slot, index, |id, _, row| Some((id, row.card.clone()?))) {
            sent(WindowMessage::Clicked(id, Clicked::Link(link)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_react(move |slot, index, at| {
        let toggled = row_of(&kept, slot, index, |_, _, row| {
            Some((row.message.clone()?, row.reactions.get(usize::try_from(at).ok()?)?.clone()))
        });
        if let Some((message, emoji)) = toggled {
            said_in(&sent, &kept, slot, DiscussionMessage::Reaction(message, emoji));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_quick_react(move |slot, index, at| {
        let toggled = row_of(&kept, slot, index, |_, _, row| {
            Some((row.message.clone()?, row.quick.get(usize::try_from(at).ok()?)?.clone()))
        });
        if let Some((message, emoji)) = toggled {
            said_in(&sent, &kept, slot, DiscussionMessage::Reaction(message, emoji));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_react_add(move |slot, index| {
        if let Some(message) = row_of(&kept, slot, index, |_, _, row| row.message.clone()) {
            said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::Open(PickFor::Message(message))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_thread_open(move |slot, index| {
        if let Some((id, message)) = row_of(&kept, slot, index, |id, _, row| Some((id, row.message.clone()?))) {
            sent(WindowMessage::At(id, PlaceMessage::Talk(TalkMessage::OpenThread(message))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_reply(move |slot, index| {
        if let Some(message) = row_of(&kept, slot, index, |_, _, row| row.message.clone()) {
            said_in(&sent, &kept, slot, DiscussionMessage::Reply(message));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_menu(move |slot, index| {
        if let Some(message) = row_of(&kept, slot, index, |_, _, row| row.message.clone()) {
            said_in(&sent, &kept, slot, DiscussionMessage::Menu(message));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_edited(move |slot, text| said_in(&sent, &kept, slot, DiscussionMessage::EditDraft(text.to_string())));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_edit_save(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::SaveEdit));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_edit_cancel(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::CancelEdit));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_draft(move |slot, text| said_in(&sent, &kept, slot, DiscussionMessage::Draft(text.to_string())));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_caret(move |slot, text, offset| {
        let at = usize::try_from(offset).unwrap_or(0).min(text.len());
        let chars = text.get(..at).map_or_else(|| text.chars().count(), |before| before.chars().count());
        said_in(&sent, &kept, slot, DiscussionMessage::Caret(chars));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_send(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::Send));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_escape(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::Escape));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose_next(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::ChooseNext));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose_previous(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::ChoosePrevious));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose(move |slot, index| {
        if let Ok(index) = usize::try_from(index) {
            said_in(&sent, &kept, slot, DiscussionMessage::Choose(Some(index)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_chose_current(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::Choose(None)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_attach(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::Attach));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_emoji(move |slot| {
        said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::Open(PickFor::Composer)));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_cancel_reply(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::CancelReply));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_mention_author(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::MentionAuthor));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_remove_file(move |slot, index| {
        let upload = at(&kept, slot, |_, _, hold| hold.uploads.get(usize::try_from(index).ok()?).copied());
        if let Some(upload) = upload {
            said_in(&sent, &kept, slot, DiscussionMessage::RemoveFile(upload));
        }
    });
    let file_of = |kept: &Rc<Held>, slot, index| {
        at(kept, slot, |_, _, hold| hold.uploads.get(usize::try_from(index).ok()?).copied())
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_file_menu(move |slot, index| {
        if let Some(upload) = file_of(&kept, slot, index) {
            said_in(&sent, &kept, slot, DiscussionMessage::FileMenu(upload));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_file_spoiler(move |slot, index| {
        if let Some(upload) = file_of(&kept, slot, index) {
            said_in(&sent, &kept, slot, DiscussionMessage::SpoilerFile(upload));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_file_uncover(move |slot, index| {
        if let Some(upload) = file_of(&kept, slot, index) {
            said_in(&sent, &kept, slot, DiscussionMessage::UncoverFile(upload));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_file_edit(move |slot, index| {
        if let Some(upload) = file_of(&kept, slot, index) {
            said_in(&sent, &kept, slot, DiscussionMessage::EditFile(upload));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_remove_preview(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::RemovePreview));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_jump_present(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::JumpToPresent));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_tone(move || sent(WindowMessage::EmojiTone(kept.placed.chat.borrow().next_tone)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picker_query(move |slot, text| {
        said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::Query(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picker_tab(move |slot, index| {
        let section = at(&kept, slot, |_, _, hold| hold.picker.tab(index));
        if let Some(section) = section {
            said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::Section(section)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picker_pick(move |slot, index| {
        let picked = at(&kept, slot, |_, _, hold| hold.picker.picked(index));
        if let Some(emoji) = picked {
            said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::Pick(emoji)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picker_scrolled(move |slot, offset| {
        let offset = super::unzoomed(offset, kept.zoom.get());
        let section = at(&kept, slot, |_, _, hold| hold.picker.scrolled_to(offset));
        if let Some(section) = section {
            said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::InView(section)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picker_close(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::Picker(PickerMessage::Close)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pin_jump(move |slot, index| {
        let pinned = at(&kept, slot, |_, _, hold| hold.pinned.get(usize::try_from(index).ok()?).cloned());
        if let Some((_, place)) = pinned {
            said_in(&sent, &kept, slot, DiscussionMessage::Jump(place));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pin_unpin(move |slot, index| {
        let pinned = at(&kept, slot, |_, _, hold| hold.pinned.get(usize::try_from(index).ok()?).cloned());
        if let Some((message, _)) = pinned {
            said_in(&sent, &kept, slot, DiscussionMessage::Unpin(message));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pin_copy_code(move |slot, index, nth| {
        let pinned = at(&kept, slot, |_, _, hold| hold.pinned.get(usize::try_from(index).ok()?).cloned());
        if let (Some((message, _)), Ok(block)) = (pinned, usize::try_from(nth)) {
            said_in(&sent, &kept, slot, DiscussionMessage::CopyCode { message, block, from: CodeIn::Pins });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pins_more(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::MorePins));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_viewer_save(move |slot| {
        let file = at(&kept, slot, |_, _, hold| hold.viewing.clone());
        if let Some((file, name)) = file {
            said_in(&sent, &kept, slot, DiscussionMessage::Save { file, name });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_viewer_close(move |slot| said_in(&sent, &kept, slot, DiscussionMessage::CloseViewer));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_viewer_step(move |slot, previous| {
        let step = if previous { Step::Previous } else { Step::Next };
        said_in(&sent, &kept, slot, DiscussionMessage::StepViewer(step));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_markup(move |slot, kind, anchor, focus| {
        let kind = match kind {
            MarkupKind::Bold => screens::chat::Markup::Bold,
            MarkupKind::Italic => screens::chat::Markup::Italic,
            MarkupKind::Underline => screens::chat::Markup::Underline,
            MarkupKind::Strike => screens::chat::Markup::Strike,
        };
        said_in(
            &sent,
            &kept,
            slot,
            DiscussionMessage::Markup {
                kind,
                anchor: usize::try_from(anchor).unwrap_or_default(),
                focus: usize::try_from(focus).unwrap_or_default(),
            },
        );
    });
}
