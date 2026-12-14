//! The confirmation open over the window, about one server: what it asks, what is done in it, and the server's
//! answers to it.

use super::*;
use crate::custom_status::{ClearAfter, CustomDraft, CustomMessage, Outcome};
use crate::place::ops;
use crate::shortened::shortened;

/// What a confirmation asks.
#[derive(Debug)]
pub enum Asking {
    /// Signing out of the server on this device.
    SignOut,
    /// Removing the server from this device.
    Remove,
    /// Leaving a server, proved by the current password.
    Leave(Leaving),
    /// A server's owner cannot leave until someone else owns it.
    OwnerLeaves,
    /// Inviting people: the terms, then the link.
    Invite(Inviting),
    /// Resetting a member's password, then the temporary one to hand over.
    Reset(Resetting),
    /// Handing the server to its picked member, after a countdown.
    Transfer(Transferring),
    /// Signing a member out everywhere.
    Kick(Kicking),
    /// Banning a member, or lifting their ban.
    Ban(Banning),
    /// Deleting a role.
    DeleteRole(DeletingRole),
    /// A new channel: its kind, name, category and who sees it or writes in it.
    MakeChannel(Making),
    /// A new name for a channel, a new category's name, or a new name for one.
    Name(Naming),
    /// A channel to duplicate: the copy's name.
    Duplicate(crate::duplicate::Duplicating),
    /// A favourite's nickname, or a Favourites category's name, being typed.
    Favourite(super::FavouriteNaming),
    /// The channels of a server being added to Favourites or taken from it.
    AddFavourites(super::AddingFavourites),
    /// Deleting a channel.
    DeleteChannel(Deleting),
    /// Deleting a category, which keeps its channels.
    DeleteCategory(DeletingCategory),
    /// A name and a colour for a server its owner just arrived at.
    SetUp(SetUp),
    /// Closing the window, which ends the call held at this server.
    Quit,
    /// Deleting one of the server's emoji, and its reactions.
    DeleteEmoji(DeletingEmoji),
    /// Deleting a message.
    DeleteMessage(DeletingMessage),
    /// A member's profile, with this account's note on them.
    Profile(Profiling),
    /// The account's custom status being written.
    CustomStatus(CustomDraft),
    /// A file of the composer's strip being described.
    Attachment(super::EditingAttachment),
    /// A channel's topic opened whole.
    Topic(super::OpenTopic),
    /// A link that leaves the app, before it opens.
    Link(OpeningLink),
}

/// The widest a profile dialog is, in pixels.
const PROFILE_WIDTH_MOST: f32 = 640.0;
/// The room a profile dialog leaves on each side of the window.
const PROFILE_MARGIN: f32 = 24.0;
/// How much of its height a profile dialog's width is: its 10:13 shape (width over height) of the body, and
/// [`PROFILE_HEADER`] over it.
const PROFILE_ASPECT: f32 = 0.76923;
/// The height the profile dialog's header takes from the window's height, which the 10:13 shape leaves out.
const PROFILE_HEADER: f32 = 36.9;

/// How wide the profile dialog is in a window of `room`: at most 640, 24 clear on each side, and no wider
/// than its 10:13 shape allows in the height.
pub fn profile_width(room: Room) -> f32 {
    PROFILE_WIDTH_MOST.min(room.width - 2.0 * PROFILE_MARGIN).min(PROFILE_ASPECT * room.height - PROFILE_HEADER)
}

/// What is done in a member's profile dialog.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProfileMessage {
    /// The note, as typed: taken only within its bound.
    Typed(String),
    /// The note's field lost the focus: a changed note is kept by the server.
    Blurred,
    /// The More menu's button.
    More,
    /// Copy user ID in the More menu.
    CopyUserId,
    /// The button at the foot of their card, as [`super::CardFoot`] says what it does.
    Foot,
}

/// Where the focus stands as a profile dialog opens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ProfileFocus {
    /// The dialog's own, which Escape closes.
    #[default]
    Dialog,
    /// The note's field, ready to be typed in: what "Add note" opens.
    Note,
}

/// A member's profile open as a dialog: the note being written, and what the server keeps of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profiling {
    user_id: MemberId,
    focus: ProfileFocus,
    note: String,
    kept: String,
    asked: Option<String>,
    more: bool,
    refused: Option<LinkError>,
}

impl Profiling {
    /// A profile open on `user_id`, whose note the server keeps as `kept`, if it keeps one, with the focus at `focus`.
    pub(super) fn new(user_id: MemberId, kept: Option<String>, focus: ProfileFocus) -> Profiling {
        let kept = kept.unwrap_or_default();
        Profiling { user_id, focus, note: kept.clone(), kept, asked: None, more: false, refused: None }
    }

    /// Whose profile it is.
    pub fn user_id(&self) -> &MemberId {
        &self.user_id
    }

    /// The note as it is written now.
    pub fn note(&self) -> &str {
        &self.note
    }

    /// The More menu is open.
    pub fn more(&self) -> bool {
        self.more
    }

    /// Why the server did not keep the note.
    pub fn refused(&self) -> Option<&LinkError> {
        self.refused.as_ref()
    }

    /// The note was told another way (from another device): taken unless it is being edited.
    pub(super) fn noted(&mut self, told: Option<String>) {
        let told = told.unwrap_or_default();
        if self.note == self.kept {
            self.note.clone_from(&told);
        }
        self.kept = told;
    }

    /// The note as typed: taken only within its bound.
    pub(super) fn typed(&mut self, text: String) {
        if text.chars().count() <= proto::rules::MAX_NOTE_CHARS {
            self.note = text;
            self.refused = None;
        }
    }

    /// The note's field was left: a changed note is asked of the server.
    pub(super) fn blurred(&mut self) -> Next {
        let trimmed = self.note.trim();
        if trimmed == self.kept {
            return Next::Stays;
        }
        let trimmed = trimmed.to_owned();
        let note = (!trimmed.is_empty()).then(|| trimmed.clone());
        self.asked = Some(trimmed);
        Next::Asks(ops::set_note(&self.user_id, note))
    }

    /// The note was asked of the server and not yet answered.
    pub(super) fn saving(&self) -> bool {
        self.asked.is_some()
    }

    /// The server's answer to keeping the note asked last.
    pub(super) fn set(&mut self, answer: Result<(), LinkError>) {
        match answer {
            Ok(()) => {
                self.refused = None;
                if let Some(asked) = self.asked.take() {
                    self.kept = asked;
                }
            }
            Err(refused) => {
                self.asked = None;
                self.refused = Some(refused);
            }
        }
    }
}

impl Confirming for Profiling {
    fn holds_outside(&self) -> bool {
        false
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        let DialogMessage::Profile(said) = said else { return Next::Stays };
        match said {
            ProfileMessage::Typed(text) => {
                self.typed(text);
                Next::Stays
            }
            ProfileMessage::Blurred => self.blurred(),
            ProfileMessage::More => {
                self.more = !self.more;
                Next::Stays
            }
            ProfileMessage::CopyUserId => {
                self.more = false;
                Next::Copies(Secret::new(self.user_id.as_str().to_owned()), Copied::UserId)
            }
            ProfileMessage::Foot => Next::Stays,
        }
    }
}

/// A member's profile dialog, as drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct ProfileView {
    /// What the card shows of them.
    pub card: PersonCard,
    /// The note as it is written now.
    pub note: String,
    /// Where the focus stands as it opens.
    pub focus: ProfileFocus,
    /// The More menu is open.
    pub more: bool,
    /// Why the note was not kept, in a sentence.
    pub refused: Option<Sentence>,
    /// How wide the dialog is.
    pub width: f32,
}

impl ProfileView {
    /// How much its parts are scaled from their drawn sizes: its width over [`design::PROFILE_SCALE_BASE`].
    pub fn scale(&self) -> f32 {
        self.width / design::PROFILE_SCALE_BASE
    }
}

/// The longest line of a message's text a confirmation quotes, in characters.
const QUOTED_CHARS: usize = 80;

/// A message asked to be deleted: which, who wrote it and the start of what it says, as the confirmation shows them.
#[derive(Debug)]
pub struct DeletingMessage {
    pane: place::Pane,
    message: chat::MessageId,
    author: Option<String>,
    line: Option<String>,
}

impl DeletingMessage {
    /// The name its writer is shown by; none for one who is gone.
    pub fn author(&self) -> Option<&str> {
        self.author.as_deref()
    }

    /// The first line of its text, cut at a bound with an ellipsis; none for a message with no text.
    pub fn line(&self) -> Option<&str> {
        self.line.as_deref()
    }
}

impl Confirming for DeletingMessage {
    fn holds_outside(&self) -> bool {
        false
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Confirm => {
                Next::Telling(self.pane.carrying(place::DiscussionMessage::DeleteConfirmed(self.message.clone())))
            }
            _ => Next::Stays,
        }
    }
}

/// The first non-empty line `body` shows, its markdown markers left out, cut to `QUOTED_CHARS` characters with an
/// ellipsis.
fn first_line(body: &chat::Body) -> Option<String> {
    body.first_line_shown().map(|line| shortened(&line, QUOTED_CHARS))
}

/// An emoji asked to be deleted: which, and its name as the confirmation says it.
#[derive(Debug)]
pub struct DeletingEmoji {
    emoji: chat::EmojiId,
    name: proto::rules::EmojiName,
}

impl DeletingEmoji {
    /// The emoji's name, without colons.
    pub fn name(&self) -> &str {
        self.name.as_str()
    }
}

impl Confirming for DeletingEmoji {
    fn holds_outside(&self) -> bool {
        false
    }

    // The page says a refusal; the confirmation has nothing to wait for.
    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Confirm => Next::Closing(vec![ops::delete_emoji(&self.emoji)]),
            _ => Next::Stays,
        }
    }
}

/// A link out of the app waiting to be opened, which Visit site does.
#[derive(Debug)]
pub struct OpeningLink {
    address: String,
}

impl OpeningLink {
    pub(super) fn new(address: &str) -> Self {
        Self { address: address.to_owned() }
    }

    /// The link's whole address, as it opens.
    pub fn address(&self) -> &str {
        &self.address
    }
}

impl Confirming for OpeningLink {
    fn holds_outside(&self) -> bool {
        false
    }

    fn said(&mut self, said: DialogMessage) -> Next {
        match said {
            DialogMessage::Confirm => Next::Closing(vec![place::Ask::OpenLink(self.address.clone())]),
            _ => Next::Stays,
        }
    }
}

/// One choice of the custom status dialog's "Clear after".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClearOption {
    /// What it is.
    pub after: ClearAfter,
    /// Its name, before the moment it clears is added.
    pub phrase: words::Phrase,
    /// When it clears, said by the day it falls on; none for never, or before the day is known.
    pub ends: Option<words::Ends>,
    /// It is the one chosen.
    pub chosen: bool,
}

/// The custom status dialog as drawn.
#[derive(Debug)]
pub struct CustomStatusView<'a> {
    /// The server whose account's status it is, and whose own emoji the picker lists.
    pub place: PlaceId,
    /// What is typed and picked.
    pub draft: &'a CustomDraft,
    /// The emoji picker while it is open: what its search holds and the section in view.
    pub picker: Option<&'a crate::place::Picking>,
    /// The account's own card as the status would show it, beside the field.
    pub card: PersonCard,
    /// The field's count.
    pub length: words::Sentence,
    /// The choices of "Clear after", in order.
    pub options: Vec<ClearOption>,
}

/// The dialog open over the window: one server's, or the window's own, which no server owns.
#[derive(Debug)]
pub(super) enum Open {
    /// About one server.
    Place(Dialog),
    /// A rail folder's settings: a folder gathers servers that are separate installs, so it is none of theirs.
    Folder(super::FolderSettings),
}

impl super::places::Desk {
    /// The dialog open about one server, if that is what is open.
    pub(super) fn place_dialog(&self) -> Option<&Dialog> {
        match self.dialog.as_ref()? {
            Open::Place(dialog) => Some(dialog),
            Open::Folder(_) => None,
        }
    }

    /// The dialog open about one server, to change, if that is what is open.
    pub(super) fn place_dialog_mut(&mut self) -> Option<&mut Dialog> {
        match self.dialog.as_mut()? {
            Open::Place(dialog) => Some(dialog),
            Open::Folder(_) => None,
        }
    }
}

/// A confirmation open over the window, about one server.
#[derive(Debug)]
pub struct Dialog {
    pub(super) place: PlaceId,
    pub(super) asking: Asking,
    /// The name of the channel of this window's call when the server holds it: confirming leaves the call too.
    pub(super) call: Option<String>,
}

impl Dialog {
    /// The server it is about.
    pub fn place(&self) -> PlaceId {
        self.place
    }

    /// What it asks, with what is typed or chosen in it so far.
    pub fn asking(&self) -> &Asking {
        &self.asking
    }

    /// The name of the channel of this window's call when the server holds it: confirming leaves the call too.
    pub fn call(&self) -> Option<&str> {
        self.call.as_deref()
    }
}

/// What a person does in a confirmation.
#[derive(Clone, Debug)]
pub enum DialogMessage {
    /// The current password, as typed.
    Password(Secret),
    /// The button beside the password that shows or hides it.
    Reveal,
    /// The box that asks leaving a server to take this account's messages with it, ticked or cleared.
    AlsoDelete,
    /// Its main button, or Enter.
    Confirm,
    /// Cancel, its ✕, or Escape.
    Cancel,
    /// A press outside it: ignored while something is typed or made, or an answer awaited.
    Outside,
    /// Something done in the invite dialog.
    Invite(InviteMessage),
    /// Copy beside a temporary password.
    CopyTemporary,
    /// A name, as typed: a channel's, a new role's.
    Named(String),
    /// Something done in the set-up dialog a server's owner sees first.
    SetUp(SetUpMessage),
    /// Something done in the create-channel dialog, apart from its name.
    Making(MakingMessage),
    /// Something done in a member's profile dialog.
    Profile(ProfileMessage),
    /// Something done in the Edit attachment dialog.
    Attachment(super::AttachmentEdit),
    /// Something done in its colour field.
    Colour(crate::colour::Message),
    /// The danger button at its foot's start, which removes what it is about.
    Remove,
}

impl Asking {
    /// The feature whose dialog it is, which takes what is done in it; none for a question of the window's own.
    fn feature(&mut self) -> Option<&mut dyn Confirming> {
        match self {
            Asking::Leave(proof) => Some(proof),
            Asking::Invite(inviting) => Some(inviting),
            Asking::Reset(resetting) => Some(resetting),
            Asking::Transfer(transferring) => Some(transferring),
            Asking::Kick(kicking) => Some(kicking),
            Asking::Ban(banning) => Some(banning),
            Asking::DeleteRole(deleting) => Some(deleting),
            Asking::MakeChannel(making) => Some(making),
            Asking::Name(naming) => Some(naming),
            Asking::Duplicate(duplicating) => Some(duplicating),
            Asking::Favourite(naming) => Some(naming),
            Asking::DeleteChannel(deleting) => Some(deleting),
            Asking::DeleteCategory(deleting) => Some(deleting),
            Asking::SetUp(first) => Some(first),
            Asking::DeleteEmoji(deleting) => Some(deleting),
            Asking::DeleteMessage(deleting) => Some(deleting),
            Asking::Profile(profiling) => Some(profiling),
            Asking::Attachment(editing) => Some(editing),
            Asking::Link(opening) => Some(opening),
            Asking::SignOut
            | Asking::Remove
            | Asking::OwnerLeaves
            | Asking::Quit
            | Asking::CustomStatus(_)
            | Asking::Topic(_)
            | Asking::AddFavourites(_) => None,
        }
    }
}

/// What becomes of a confirmation once its feature has taken what a person did in it or the server's answer, for the
/// window to carry out.
#[derive(Debug)]
pub(crate) enum Next {
    /// It stays open, as it now is.
    Stays,
    /// It closes.
    Closes,
    /// The server is asked this, the dialog open for the answer.
    Asks(place::Ask),
    /// It closes, and the server is asked these.
    Closing(Vec<place::Ask>),
    /// It closes, and its place is told this, which decides what is asked.
    Telling(place::Message),
    /// Its text goes on the clipboard, and its button says so once it went.
    Copies(Secret, Copied),
    /// It asks this instead.
    Becomes(Asking),
    /// It closes, and the Favourites place changes as this says.
    Favourites(super::favourites_dialog::FavouriteDone),
    /// It closes, and a toast says this.
    Done(Sentence),
}

/// A feature's confirmation: what keeps it open, and what is done in it.
pub(crate) trait Confirming {
    /// Whether a press outside leaves it open: something typed or made would be lost, or an answer is awaited.
    fn holds_outside(&self) -> bool;

    /// Whether Cancel leaves it open too: an answer under way would be lost.
    fn holds_cancel(&self) -> bool {
        false
    }

    /// What `said`, never Cancel or a press outside, does to it.
    fn said(&mut self, said: DialogMessage) -> Next;
}

impl Window {
    /// Whether the dialog open is the one setting up server `id`, which a picture picked belongs to.
    pub(super) fn asking_set_up(&self, id: PlaceId) -> bool {
        self.desk.place_dialog().is_some_and(|open| open.place == id && matches!(open.asking, Asking::SetUp(_)))
    }

    /// A picture picked for the server being set up, said to its dialog.
    pub(super) fn on_picture(&mut self, message: crate::picture_row::Message, at: Moment) -> Vec<Ask> {
        self.update(Message::Dialog(DialogMessage::SetUp(SetUpMessage::Picture(message))), at)
    }

    /// The press on Overview's transfer button: the confirmation for the member picked, counting down, opens.
    pub(super) fn ask_transfer(&mut self, id: PlaceId) -> Vec<Ask> {
        let picked = self.place(id).and_then(|place| {
            let member = place.settings()?.overview()?.transfer().picked()?.clone();
            let name = place.name_of(&member)?;
            Some((member, name))
        });
        if let Some((member, name)) = picked {
            let asking = Asking::Transfer(Transferring::new(member, name, self.times.now));
            self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call: None }));
        }
        Vec::new()
    }

    /// A member's profile opens as a dialog over the window, their card or menu put away, with the focus at `focus`;
    /// it asks for the profile unless it is read. A member this account does not know opens nothing.
    pub(super) fn open_profile(&mut self, id: PlaceId, user_id: MemberId, focus: ProfileFocus) -> Vec<Ask> {
        let Some(place) = self.place(id).filter(|place| place.signed_in() && place.name_of(&user_id).is_some()) else {
            return Vec::new();
        };
        let kept = place.note_on(&user_id).map(str::to_owned);
        let ask = self.ask_profile(id, &user_id);
        self.desk.menu = None;
        self.desk.role_open = None;
        let asking = Asking::Profile(Profiling::new(user_id, kept, focus));
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call: None }));
        ask.into_iter().collect()
    }

    /// The custom status dialog opens on the account's server, over its popover, which goes: its words and emoji start
    /// as the status set now. Nothing where the account is not signed in.
    pub(super) fn open_custom_status(&mut self, at: Moment) -> Vec<Ask> {
        let Some(place) = self.account().filter(|place| place.signed_in()) else { return Vec::new() };
        let current = place.me().and_then(|me| place.directory().custom(me, at.wall));
        let draft = CustomDraft::new(current, at.wall);
        let id = place.id();
        self.desk.menu = None;
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::CustomStatus(draft), call: None }));
        Vec::new()
    }

    /// What is done in the custom status dialog; saving asks the server and closes it. One for a dialog no longer open
    /// does nothing.
    pub(super) fn on_custom_status(&mut self, message: CustomMessage, at: Moment) -> Vec<Ask> {
        let Some(Dialog { place: id, asking: Asking::CustomStatus(draft), .. }) = self.desk.place_dialog_mut() else {
            return Vec::new();
        };
        let id = *id;
        if draft.take(message) == Outcome::Editing {
            return Vec::new();
        }
        let status = draft.status(at.wall);
        if !self.place(id).is_some_and(|place| place.signed_in()) {
            return Vec::new();
        }
        self.desk.dialog = None;
        vec![Ask::At(id, ops::set_custom_status(status.as_ref()))]
    }

    /// Clear custom status: the account's custom status is cleared at once, asked of the server its popover is on.
    pub(super) fn clear_custom_status(&mut self) -> Vec<Ask> {
        let Some(id) = self.account().filter(|place| place.signed_in()).map(Place::id) else { return Vec::new() };
        self.desk.menu = None;
        vec![Ask::At(id, ops::set_custom_status(None))]
    }

    /// The custom status dialog open, as drawn; none where none is.
    pub fn custom_status_dialog(&self) -> Option<CustomStatusView<'_>> {
        let dialog = self.desk.place_dialog()?;
        let Asking::CustomStatus(draft) = &dialog.asking else { return None };
        let place = self.place(dialog.place)?;
        let open = person::PersonOpen {
            place: dialog.place,
            user_id: place.me()?.clone(),
            from: PersonFrom::Card,
            picking: None,
            noting: None,
        };
        // The preview here shows the username and no Member since, roles or Message.
        let mut card = self.card_of(&open)?;
        card.form = CardForm::Preview;
        card.foot = None;
        card.roles = None;
        card.username = place.identity().map(str::to_owned);
        if let person::CardProfile::Shown { member_since, .. } = &mut card.profile {
            *member_since = None;
        }
        card.custom_row = None;
        card.custom = draft.holds_any().then(|| CustomLine {
            words: Some(draft.words().trim().to_owned()).filter(|words| !words.is_empty()),
            emoji: draft.emoji().cloned(),
        });
        let options = ClearAfter::ALL
            .into_iter()
            .map(|after| ClearOption {
                after,
                phrase: after.phrase(),
                ends: draft.ends(after).and_then(|until| self.ends_at(until)),
                chosen: draft.clear_after() == after,
            })
            .collect();
        Some(CustomStatusView {
            place: dialog.place,
            draft,
            picker: draft.picker(),
            card,
            length: draft.length(),
            options,
        })
    }

    /// The member's profile dialog open, as drawn; none where none is, or its member is no longer known.
    pub fn profile_dialog(&self) -> Option<ProfileView> {
        let dialog = self.desk.place_dialog()?;
        let Asking::Profile(profiling) = &dialog.asking else { return None };
        let open = person::PersonOpen {
            place: dialog.place,
            user_id: profiling.user_id.clone(),
            from: PersonFrom::Members,
            picking: None,
            noting: None,
        };
        let card = self.card_of(&open)?;
        let width = profile_width(self.layout.room.unwrap_or(Room { width: PROFILE_WIDTH_MOST, height: f32::MAX }));
        Some(ProfileView {
            card,
            note: profiling.note.clone(),
            focus: profiling.focus,
            more: profiling.more,
            refused: profiling.refused.as_ref().map(words::failure::said),
            width,
        })
    }

    /// The server's answer to keeping a note: the profile dialog open on that member says why not, or notes it kept.
    pub(super) fn profile_note_set(&mut self, id: PlaceId, told: place::PeopleMessage, at: Moment) -> Vec<Ask> {
        if let (place::PeopleMessage::NoteSet { user_id, answer }, Some(dialog)) = (&told, self.desk.place_dialog_mut())
            && dialog.place == id
            && let Asking::Profile(profiling) = &mut dialog.asking
            && profiling.user_id == *user_id
        {
            profiling.set(answer.clone());
        }
        if let (place::PeopleMessage::NoteSet { user_id, answer }, Some(menu::Opened::Person(open))) =
            (&told, self.desk.menu.as_mut())
            && open.place == id
            && let Some(noting) = open.noting.as_mut()
            && noting.user_id() == user_id
        {
            let saving = noting.saving();
            noting.set(answer.clone());
            if saving && noting.refused().is_none() {
                open.noting = None;
            }
        }
        self.at(id, place::Message::People(told), at)
    }

    /// This account's note on a member changed, from another device or this one: an open profile on them follows it
    /// unless it is being edited.
    pub(super) fn profile_note_told(&mut self, id: PlaceId, told: place::PeopleMessage, at: Moment) -> Vec<Ask> {
        if let (place::PeopleMessage::Note { user_id, note }, Some(dialog)) = (&told, self.desk.place_dialog_mut())
            && dialog.place == id
            && let Asking::Profile(profiling) = &mut dialog.asking
            && profiling.user_id == *user_id
        {
            profiling.noted(note.clone());
        }
        if let (place::PeopleMessage::Note { user_id, note }, Some(menu::Opened::Person(open))) =
            (&told, self.desk.menu.as_mut())
            && open.place == id
            && let Some(noting) = open.noting.as_mut()
            && noting.user_id() == user_id
        {
            noting.noted(note.clone());
        }
        self.at(id, place::Message::People(told), at)
    }

    /// A time passed: an invite's "Copied" that ran out goes, and a transfer's countdown that ended is seen to end.
    pub(super) fn tick_dialog(&mut self, now: Instant) {
        match self.desk.place_dialog_mut().map(|dialog| &mut dialog.asking) {
            Some(Asking::Invite(inviting)) => inviting.tick(now),
            Some(Asking::Transfer(transferring)) => transferring.tick(now),
            Some(_) | None => {}
        }
    }

    /// When the open confirmation next changes by itself: the invite's "Copied" going, or the transfer's count
    /// falling to its next whole second.
    pub(super) fn dialog_due(&self) -> Option<Instant> {
        match self.desk.place_dialog().map(|dialog| &dialog.asking) {
            Some(Asking::Invite(inviting)) => inviting.due(),
            Some(Asking::Transfer(transferring)) => {
                let left = transferring.seconds_left(self.times.now);
                (left > 0).then(|| transferring.counting_until() - Duration::from_secs(u64::from(left - 1)))
            }
            _ => None,
        }
    }

    /// The confirmation open over the window about one server, if one is.
    pub fn dialog(&self) -> Option<&Dialog> {
        self.desk.place_dialog()
    }

    /// A role ticked in a member's Roles menu, given or taken at once with the menu left open; an entry of their More
    /// menu, or Unban, asked first. One the row no longer offers (the list or the account's standing changed under it)
    /// does nothing.
    pub(super) fn member(&mut self, id: PlaceId, action: MemberAction, user_id: &MemberId) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let Some(Loaded::Ready(members)) = place.settings().map(crate::ServerSettings::members) else {
            return Vec::new();
        };
        let Some(member) = members.iter().find(|member| &member.user_id == user_id) else { return Vec::new() };
        if !member.actions(place.role_list(), place.role_place(), place.grants()).contains(&action) {
            return Vec::new();
        }
        let (user_id, name) = (member.user_id.clone(), member.name.clone());
        let held = matches!(action, MemberAction::GiveRole(..));
        let asking = match action {
            MemberAction::GiveRole(role, _) | MemberAction::TakeRole(role, _) => {
                if let Some(place) = self.places.iter_mut().find(|place| place.id() == id) {
                    place.hold(&user_id, &role, held);
                }
                return vec![Ask::At(id, ops::set_role(&user_id, &role, name, held))];
            }
            MemberAction::ResetPassword => Asking::Reset(Resetting::new(user_id, name)),
            MemberAction::Kick => Asking::Kick(Kicking::new(user_id, name)),
            MemberAction::Ban => Asking::Ban(Banning { user_id, name, ask: BanAsk::Ban, proof: Proof::default() }),
            MemberAction::Unban => Asking::Ban(Banning { user_id, name, ask: BanAsk::Unban, proof: Proof::default() }),
        };
        if let Some(place) = self.places.iter_mut().find(|place| place.id() == id) {
            place.close_member_menu();
        }
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call: None }));
        Vec::new()
    }

    /// Create role on the roles tab: a role named "New role" is made at once, from whoever manages roles.
    pub(super) fn create_role(&mut self, id: PlaceId) -> Vec<Ask> {
        if !self.place(id).is_some_and(|place| place.grants().holds(Grant::ManageRoles) && place.roles().is_some()) {
            return Vec::new();
        }
        let name = self.speech.words.said(&Sentence::Phrase(Phrase::NewRole));
        vec![Ask::At(id, ops::create_role(name))]
    }

    /// Delete role, under the chosen role: asked first, for a made role this account may change.
    pub(super) fn delete_role(&mut self, id: PlaceId) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let asker = place.role_place();
        let list = place.role_list();
        let chosen = place.roles().and_then(|roles| roles.chosen()).and_then(|values| list.role(&values.id));
        let Some(role) = chosen.filter(|role| {
            role.kind == crate::roles::RoleKind::Made
                && role.changeable(asker)
                && place.grants().holds(Grant::ManageRoles)
        }) else {
            return Vec::new();
        };
        let deleting = DeletingRole::new(role.id.clone(), role.name.clone());
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::DeleteRole(deleting), call: None }));
        Vec::new()
    }

    /// A button on a channel's row, or an item of its menu: rename it, or delete it after asking. A channel no longer
    /// listed does nothing.
    pub(super) fn channel(&mut self, id: PlaceId, action: ChannelAction, channel: &ChannelId) -> Vec<Ask> {
        let listed = match self.place(id).filter(|place| place.manages_channels()).and_then(Place::lobby) {
            Some(Lobby::Ready(listed)) => listed.find(channel),
            Some(Lobby::Loading | Lobby::Failed(_)) | None => None,
        };
        let (kind, name) = match listed {
            Some(place::ListEntry::Text(listed)) => (Kind::Text, listed.name.clone()),
            Some(place::ListEntry::Voice(listed)) => (Kind::Voice, listed.name.clone()),
            Some(place::ListEntry::Link(listed)) => (Kind::Link, listed.name.clone()),
            Some(place::ListEntry::Category(_)) | None => return Vec::new(),
        };
        let channel = channel.clone();
        let asking = match action {
            ChannelAction::Rename => Asking::Name(Naming::new(Named::Channel { id: channel, kind, name })),
            ChannelAction::Delete => Asking::DeleteChannel(Deleting::new(channel, name)),
        };
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call: None }));
        Vec::new()
    }

    /// Rename or delete on a category's menu: a category no longer listed does nothing.
    pub(super) fn category(&mut self, id: PlaceId, action: ChannelAction, category: &terms::CategoryId) -> Vec<Ask> {
        let Some(Lobby::Ready(listed)) = self.place(id).filter(|place| place.manages_channels()).and_then(Place::lobby)
        else {
            return Vec::new();
        };
        let Some(found) = listed.categories.iter().find(|one| one.id == *category) else { return Vec::new() };
        let keeps = self.place(id).is_some_and(Place::keeps_channels_of_a_deleted_category);
        let (category, name) = (found.id.clone(), found.name.clone());
        let held = listed.placed.values().filter(|placed| placed.category.as_ref() == Some(&category));
        let channels = u32::try_from(held.count()).unwrap_or(u32::MAX);
        let asking = match action {
            ChannelAction::Rename => Asking::Name(Naming::new(Named::Category { id: category, name })),
            ChannelAction::Delete => Asking::DeleteCategory(DeletingCategory::new(category, name, channels, keeps)),
        };
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call: None }));
        Vec::new()
    }

    /// A name asked for a new category, from whoever manages the channels.
    pub(super) fn create_category(&mut self, id: PlaceId) -> Vec<Ask> {
        if self.place(id).is_some_and(Place::manages_channels) {
            self.desk.dialog = Some(Open::Place(Dialog {
                place: id,
                asking: Asking::Name(Naming::new(Named::NewCategory)),
                call: None,
            }));
        }
        Vec::new()
    }

    /// Revoke on a row of `id`'s invites: done at once; the list is read again from the answer.
    pub(super) fn delete_invite(&mut self, id: PlaceId, invite: &InviteId) -> Vec<Ask> {
        match self.place(id).filter(|place| place.grants().holds(Grant::InviteMember)) {
            Some(_) => vec![Ask::At(id, ops::delete_invite(invite))],
            None => Vec::new(),
        }
    }

    /// A card's bin on the emoji page: asked first, by a holder of Manage emoji, for an emoji the server holds.
    pub(super) fn delete_emoji(&mut self, id: PlaceId, emoji: &chat::EmojiId) -> Vec<Ask> {
        let Some(place) = self.place(id).filter(|place| place.grants().holds(Grant::ManageEmoji)) else {
            return Vec::new();
        };
        let Some(held) = place.emoji().get(emoji) else { return Vec::new() };
        let deleting = DeletingEmoji { emoji: held.id.clone(), name: held.name.clone() };
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::DeleteEmoji(deleting), call: None }));
        Vec::new()
    }

    /// Delete on a message's menu or hover bar in the discussion `pane` names: asked first, for a message this account
    /// may delete; the menu goes away either way.
    pub(super) fn delete_message(
        &mut self,
        id: PlaceId,
        pane: place::Pane,
        message: &chat::MessageId,
        at: Moment,
    ) -> Vec<Ask> {
        let deleting = self.place(id).and_then(|place| {
            let open = place.in_pane(pane)?;
            let held = open.timeline()?.get(message).filter(|held| place.may_delete(pane, held))?;
            Some(DeletingMessage {
                pane,
                message: held.id.clone(),
                author: place.author(open, &held.author).name,
                line: held.body.as_ref().and_then(first_line),
            })
        });
        if let Some(deleting) = deleting {
            self.desk.dialog =
                Some(Open::Place(Dialog { place: id, asking: Asking::DeleteMessage(deleting), call: None }));
        }
        self.at(id, pane.carrying(place::DiscussionMessage::CloseMenu), at)
    }

    /// A new channel asked for, a text one to start with, in `category` or, with none given, the first category, from
    /// whoever manages the channels; nothing where no such category is listed. Who sees it is offered to whoever
    /// manages roles too.
    pub(super) fn create_channel(&mut self, id: PlaceId, category: Option<terms::CategoryId>) -> Vec<Ask> {
        let Some(place) = self.place(id).filter(|place| place.manages_channels()) else { return Vec::new() };
        let Some(Lobby::Ready(listed)) = place.lobby() else { return Vec::new() };
        let category = match category {
            Some(wanted) => listed.categories.iter().find(|one| one.id == wanted),
            None => listed.categories.first(),
        };
        let Some(category) = category.map(|one| one.id.clone()) else { return Vec::new() };
        let access = place.grants().holds(Grant::ManageRoles);
        let making = Making::new(Kind::Text, category, access, place.offers_link_channels());
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking: Asking::MakeChannel(making), call: None }));
        Vec::new()
    }

    /// The dialog that duplicates `channel` of server `id`, from whoever manages the channels: a channel in no category
    /// cannot be, the server making each channel in one; nothing for a channel no longer listed.
    pub(super) fn duplicate_channel(&mut self, id: PlaceId, channel: &ChannelId) -> Vec<Ask> {
        let Some(place) = self.place(id).filter(|place| place.manages_channels()) else { return Vec::new() };
        let Some(source) = place.duplicable(channel) else { return Vec::new() };
        let asking = Asking::Duplicate(crate::duplicate::Duplicating::new(source));
        self.desk.dialog = Some(Open::Place(Dialog { place: id, asking, call: None }));
        Vec::new()
    }

    /// The server's word on the overwrites of `channel`, which the copy being made of it waits for: the copy is asked,
    /// or the dialog says why not.
    pub(super) fn overwrites_read(
        &mut self,
        id: PlaceId,
        channel: &ChannelId,
        answer: &Result<Vec<proto::chatkord_v1::ChannelOverwrite>, LinkError>,
    ) -> Vec<Ask> {
        let Some(dialog) = self.desk.place_dialog_mut().filter(|dialog| dialog.place == id) else { return Vec::new() };
        let Asking::Duplicate(duplicating) = &mut dialog.asking else { return Vec::new() };
        let told = answer.as_ref().map(Vec::as_slice);
        duplicating.read(channel, told).into_iter().map(|asked| Ask::At(id, asked)).collect()
    }

    /// What is done in a confirmation: Cancel and a press outside close it unless its feature holds it, and the rest is
    /// its feature's, or the window's for a question of its own.
    pub(super) fn confirm(&mut self, said: DialogMessage, at: Moment) -> Vec<Ask> {
        if let Some(Open::Folder(_)) = self.desk.dialog {
            return self.on_folder_settings(said);
        }
        let Some(dialog) = self.desk.place_dialog_mut() else { return Vec::new() };
        let id = dialog.place;
        if let (Asking::Profile(profiling), DialogMessage::Profile(ProfileMessage::Foot)) = (&dialog.asking, &said) {
            let user_id = profiling.user_id.clone();
            let Some(foot) = self.profile_dialog().and_then(|shown| shown.card.foot) else { return Vec::new() };
            self.desk.dialog = None;
            return self.foot_pressed(id, user_id, foot, at);
        }
        if let Asking::Transfer(transferring) = &mut dialog.asking {
            transferring.tick(self.times.now);
        }
        let next = match (dialog.asking.feature(), said) {
            (Some(feature), DialogMessage::Cancel) if feature.holds_cancel() => Next::Stays,
            (_, DialogMessage::Cancel) => Next::Closes,
            (Some(feature), DialogMessage::Outside) if feature.holds_outside() => Next::Stays,
            (_, DialogMessage::Outside) => Next::Closes,
            (Some(feature), said) => feature.said(said),
            (None, DialogMessage::Confirm) => return self.confirmed(id, at),
            (
                None,
                DialogMessage::Password(_)
                | DialogMessage::Reveal
                | DialogMessage::AlsoDelete
                | DialogMessage::Invite(_)
                | DialogMessage::CopyTemporary
                | DialogMessage::Named(_)
                | DialogMessage::SetUp(_)
                | DialogMessage::Making(_)
                | DialogMessage::Profile(_)
                | DialogMessage::Attachment(_)
                | DialogMessage::Colour(_)
                | DialogMessage::Remove,
            ) => Next::Stays,
        };
        self.next(id, next, at)
    }

    /// A question of the window's own, confirmed.
    fn confirmed(&mut self, id: PlaceId, at: Moment) -> Vec<Ask> {
        let Some(dialog) = self.desk.place_dialog() else { return Vec::new() };
        match dialog.asking {
            // "Choose a new owner": the members, where Make owner is.
            Asking::OwnerLeaves => {
                if self.place(id).is_some_and(|place| place.pages().contains(&Page::Members)) {
                    self.desk.dialog = None;
                    return self.at(id, place::Message::Page(place::PageMessage::Settings(Page::Members)), at);
                }
                Vec::new()
            }
            Asking::SignOut => {
                self.desk.dialog = None;
                let Some(place) = self.places.iter_mut().find(|place| place.id() == id) else { return Vec::new() };
                let mut todo: Vec<Ask> = place.sign_out().into_iter().map(|asked| Ask::At(id, asked)).collect();
                todo.extend(self.join_pending(at));
                todo
            }
            Asking::Quit => {
                self.desk.dialog = None;
                vec![Ask::Quit]
            }
            Asking::Remove => {
                self.desk.dialog = None;
                self.remove(id, at)
            }
            Asking::AddFavourites(_) => {
                self.desk.dialog = None;
                Vec::new()
            }
            Asking::Leave(_)
            | Asking::Favourite(_)
            | Asking::Invite(_)
            | Asking::Reset(_)
            | Asking::Transfer(_)
            | Asking::Kick(_)
            | Asking::Ban(_)
            | Asking::DeleteRole(_)
            | Asking::MakeChannel(_)
            | Asking::Name(_)
            | Asking::Duplicate(_)
            | Asking::DeleteChannel(_)
            | Asking::DeleteCategory(_)
            | Asking::SetUp(_)
            | Asking::DeleteEmoji(_)
            | Asking::DeleteMessage(_)
            | Asking::Profile(_)
            | Asking::Attachment(_)
            | Asking::Link(_)
            | Asking::Topic(_)
            | Asking::CustomStatus(_) => Vec::new(),
        }
    }

    /// Carries out what becomes of the confirmation over `id`.
    fn next(&mut self, id: PlaceId, next: Next, at: Moment) -> Vec<Ask> {
        match next {
            Next::Stays => Vec::new(),
            Next::Closes => {
                self.desk.dialog = None;
                Vec::new()
            }
            Next::Asks(asked) => vec![Ask::At(id, asked)],
            Next::Closing(asked) => {
                self.desk.dialog = None;
                asked.into_iter().map(|asked| Ask::At(id, asked)).collect()
            }
            Next::Telling(told) => {
                self.desk.dialog = None;
                self.at(id, told, at)
            }
            Next::Copies(text, what) => {
                self.desk.copying = Some(Copying { place: Some(id), text, what });
                Vec::new()
            }
            Next::Becomes(asking) => {
                if let Some(dialog) = self.desk.place_dialog_mut() {
                    dialog.asking = asking;
                }
                Vec::new()
            }
            Next::Favourites(done) => {
                self.desk.dialog = None;
                self.favourites_done(done, at)
            }
            Next::Done(said) => match self.desk.dialog.take() {
                Some(Open::Place(closed)) => self.done(closed.place, said),
                Some(Open::Folder(_)) => Vec::new(),
                None => Vec::new(),
            },
        }
    }

    /// The server's answer to what the confirmation over `id` asked, taken by its feature when `answered` finds the
    /// confirmation open that asked it; none when no such one is.
    fn answered(
        &mut self,
        id: PlaceId,
        answered: impl FnOnce(&mut Asking) -> Option<Next>,
        at: Moment,
    ) -> Option<Vec<Ask>> {
        let dialog = self.desk.place_dialog_mut().filter(|dialog| dialog.place == id)?;
        let next = answered(&mut dialog.asking)?;
        Some(self.next(id, next, at))
    }

    /// The server's answer to leaving: gone from the window, or the dialog says why not.
    pub(super) fn left(&mut self, id: PlaceId, answer: Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        match answer {
            Ok(()) => {
                if self.desk.place_dialog().is_some_and(|dialog| dialog.place == id) {
                    self.desk.dialog = None;
                }
                let mut todo = self.remove(id, at);
                // The server ended the account and its sessions itself.
                for done in &mut todo {
                    if let Ask::At(at, place::Ask::EndAccount { sign_out, .. }) = done
                        && *at == id
                    {
                        *sign_out = false;
                    }
                }
                todo
            }
            Err(refused) => {
                let answered = |asking: &mut Asking| match asking {
                    Asking::Leave(leaving) => Some(leaving.proof.leave_refused(&refused)),
                    _ => None,
                };
                self.answered(id, answered, at).unwrap_or_default()
            }
        }
    }

    /// The server's answer to making an invite: the link in the dialog, or why not; the invites listed again when a
    /// tab shows them.
    pub(super) fn invited(&mut self, id: PlaceId, answer: Result<terms::Invited, LinkError>, at: Moment) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let host = place.server().host().to_string();
        let listed = answer.is_ok() && place.showing_invites();
        let answered = |asking: &mut Asking| match asking {
            Asking::Invite(inviting) => Some(inviting.answered(answer, &host)),
            _ => None,
        };
        self.answered(id, answered, at);
        if listed { vec![Ask::At(id, ops::list_invites())] } else { Vec::new() }
    }

    /// The server's answer to revoking an invite: the list is read again, or a toast says why not.
    pub(super) fn invite_deleted(&mut self, id: PlaceId, answer: &Result<(), LinkError>) -> Vec<Ask> {
        match answer {
            Ok(()) if self.place(id).is_some_and(Place::showing_invites) => vec![Ask::At(id, ops::list_invites())],
            Ok(()) => Vec::new(),
            Err(refused) => self.tell(id, Telling::of(design::Status::Danger, words::failure::said(refused))),
        }
    }

    /// The server's answer to making a channel: the dialog closes and the list shows it, the rest of who it lets in
    /// asked now; or the dialog says why not. A made channel's list is the answer.
    pub(super) fn channel_made(
        &mut self,
        id: PlaceId,
        answer: Result<proto::chatkord_v1::ChannelsSummary, LinkError>,
        at: Moment,
    ) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let made = answer.as_ref().ok().and_then(|summary| {
            let listed = place::listed(summary);
            let known = match place.lobby() {
                Some(Lobby::Ready(known)) => Some(known),
                Some(Lobby::Loading | Lobby::Failed(_)) | None => None,
            };
            listed.in_order().into_iter().find_map(|entry| match entry {
                place::ListEntry::Text(channel) if known.is_none_or(|known| known.find(&channel.id).is_none()) => {
                    Some(channel.id.clone())
                }
                place::ListEntry::Voice(channel) if known.is_none_or(|known| known.find(&channel.id).is_none()) => {
                    Some(channel.id.clone())
                }
                place::ListEntry::Link(channel) if known.is_none_or(|known| known.find(&channel.id).is_none()) => {
                    Some(channel.id.clone())
                }
                place::ListEntry::Text(_)
                | place::ListEntry::Voice(_)
                | place::ListEntry::Link(_)
                | place::ListEntry::Category(_) => None,
            })
        });
        let everyone = place.role_list().default_role().map(|role| role.id.clone());
        let (me, owner) = (place.me().cloned(), place.role_place().is_owner());
        let mut after = Vec::new();
        let mut opens = None;
        let answered = |asking: &mut Asking| match asking {
            Asking::MakeChannel(making) if making.asking() => {
                if let Some(made) = &made {
                    after = making.after_made(made, everyone.as_ref(), me.as_ref(), owner);
                }
                Some(making.answered(answer.as_ref().map(|_| ())))
            }
            Asking::Duplicate(duplicating) if duplicating.making() => {
                if let Some(made) = &made {
                    after = duplicating.after_made(made);
                    opens = duplicating.opens().then(|| made.clone());
                }
                Some(duplicating.answered(answer.as_ref().map(|_| ())))
            }
            _ => None,
        };
        let mut todo = self.answered(id, answered, at).unwrap_or_default();
        todo.extend(after.into_iter().map(|asked| Ask::At(id, asked)));
        if let Ok(listed) = answer {
            let listed = place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(place::listed(&listed)))));
            todo.extend(self.at(id, listed, at));
        }
        if let Some(made) = opens {
            todo.extend(self.open_discussion(id, &made));
        }
        todo
    }

    /// The server's answer to a name asked in a dialog: renaming a channel, making or renaming a category. The dialog
    /// closes and the list shows it, or the dialog says why not;     /// A made category's list is the answer; a rename's comes with the server's event.
    pub(super) fn named(
        &mut self,
        id: PlaceId,
        answer: Result<Option<proto::chatkord_v1::ChannelsSummary>, LinkError>,
        at: Moment,
    ) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::Name(naming) if naming.asking() => Some(naming.answered(answer.as_ref().map(|_| ()))),
            _ => None,
        };
        let mut todo = self.answered(id, answered, at).unwrap_or_default();
        if let Ok(Some(listed)) = answer {
            let listed = place::Message::Lobby(place::LobbyMessage::Channels(Ok(Box::new(place::listed(&listed)))));
            todo.extend(self.at(id, listed, at));
        }
        todo
    }

    /// The server's answer to deleting a category.
    pub(super) fn category_deleted(&mut self, id: PlaceId, answer: &Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::DeleteCategory(deleting) if deleting.asking() => Some(deleting.answered(answer)),
            _ => None,
        };
        self.answered(id, answered, at).unwrap_or_default()
    }

    /// The server's answer to deleting a channel.
    pub(super) fn channel_deleted(&mut self, id: PlaceId, answer: &Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::DeleteChannel(deleting) if deleting.asking() => Some(deleting.answered(answer)),
            _ => None,
        };
        self.answered(id, answered, at).unwrap_or_default()
    }

    /// The members asked for again, when the settings still show them.
    fn list_members(&self, id: PlaceId) -> Vec<Ask> {
        match self.place(id) {
            Some(place) if place.showing(Page::Members) || place.showing(Page::Bans) => {
                vec![Ask::At(id, place::Ask::ListMembers)]
            }
            Some(_) | None => Vec::new(),
        }
    }

    /// The server's answer to giving or taking a role: the list shows it when it went through, and the page says why
    /// when it did not; the list is asked for again.
    pub(super) fn role_set(&mut self, id: PlaceId, name: String, answer: &Result<(), LinkError>) -> Vec<Ask> {
        let Some(place) = self.place(id) else { return Vec::new() };
        let server = place.server().shown().to_string();
        let todo = self.list_members(id);
        let Some(refused) = members::roles_refused(name, server, answer) else { return todo };
        if let Some(place) = self.places.iter_mut().find(|place| place.id() == id) {
            place.raise_on_page(Notice::new(Subject::Roles, design::Status::Warning, refused));
        }
        todo
    }

    /// The server's answer to a reset; the list is asked for again.
    pub(super) fn reset(&mut self, id: PlaceId, answer: Result<Secret, LinkError>, at: Moment) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::Reset(resetting) => Some(resetting.answered(answer)),
            _ => None,
        };
        let Some(mut todo) = self.answered(id, answered, at) else { return Vec::new() };
        todo.extend(self.list_members(id));
        todo
    }

    /// The server's answer to a kick: said in a toast once done, and the list asked for again.
    pub(super) fn kicked(&mut self, id: PlaceId, answer: &Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::Kick(kicking) => Some(kicking.answered(answer)),
            _ => None,
        };
        let Some(mut todo) = self.answered(id, answered, at) else { return Vec::new() };
        todo.extend(self.list_members(id));
        todo
    }

    /// The server's answer to a ban or an unban: once the dialog closes, the list is asked for again.
    pub(super) fn ban_set(&mut self, id: PlaceId, answer: &Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::Ban(banning) => Some(banning.answered(answer)),
            _ => None,
        };
        let Some(mut todo) = self.answered(id, answered, at) else { return Vec::new() };
        if self.desk.dialog.is_none() {
            todo.extend(self.list_members(id));
        }
        todo
    }

    /// The server's answer to making a role: the page lists the roles it answered with, the new one chosen, and a toast
    /// says so; or the toast says why not.
    pub(super) fn role_created(
        &mut self,
        id: PlaceId,
        answer: Result<Vec<proto::chatkord_v1::RoleEntry>, LinkError>,
        _at: Moment,
    ) -> Vec<Ask> {
        match answer {
            Ok(listed) => {
                let Some(place) = self.places.iter_mut().find(|place| place.id() == id) else { return Vec::new() };
                let mut todo: Vec<Ask> =
                    place.roles_created(listed).into_iter().map(|asked| Ask::At(id, asked)).collect();
                todo.extend(self.done(id, Sentence::Phrase(Phrase::RoleCreated)));
                todo
            }
            Err(refused) => self.tell(id, Telling::of(design::Status::Danger, words::failure::said(&refused))),
        }
    }

    /// The server's answer to deleting a role: from the dialog, it closes and the role leaves the list; from a row's
    /// menu, the roles are read again. A toast says it was deleted, or why not.
    pub(super) fn role_deleted(&mut self, id: PlaceId, answer: &Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        let mut gone = None;
        let asking = self
            .desk
            .place_dialog()
            .is_some_and(|dialog| dialog.place == id && matches!(dialog.asking, Asking::DeleteRole(_)));
        let answered = |asking: &mut Asking| match asking {
            Asking::DeleteRole(deleting) if deleting.asking() => {
                let next = deleting.answered(answer);
                if matches!(next, Next::Closes) {
                    gone = Some(deleting.id.clone());
                }
                Some(next)
            }
            _ => None,
        };
        let mut todo = self.answered(id, answered, at).unwrap_or_default();
        if let Some(role) = gone
            && let Some(place) = self.places.iter_mut().find(|place| place.id() == id)
        {
            place.role_deleted(&role);
        } else if answer.is_ok() && !asking {
            todo.push(Ask::At(id, ops::list_roles()));
        }
        match answer {
            Ok(()) => {
                todo.extend(self.done(id, Sentence::Phrase(Phrase::RoleDeleted)));
            }
            Err(refused) if !asking => {
                todo.extend(self.tell(id, Telling::of(design::Status::Danger, words::failure::said(refused))));
            }
            Err(_) => {}
        }
        todo
    }

    /// The server's answer to handing ownership on: once the dialog closes, the list is asked for again.
    pub(super) fn transferred(&mut self, id: PlaceId, answer: &Result<(), LinkError>, at: Moment) -> Vec<Ask> {
        let answered = |asking: &mut Asking| match asking {
            Asking::Transfer(transferring) => Some(transferring.answered(answer)),
            _ => None,
        };
        let Some(mut todo) = self.answered(id, answered, at) else { return Vec::new() };
        if self.desk.dialog.is_none() {
            todo.extend(self.list_members(id));
        }
        todo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, member, sends, tell, wire};

    #[test]
    fn a_confirmation_quotes_the_first_line_cut_at_its_bound() {
        let line = |text: &str| first_line(&chat::Body::plain(text));
        assert_eq!(line("\n  hi all \nsecond").as_deref(), Some("hi all"));
        assert_eq!(line("  \n"), None);
        let long = "x".repeat(QUOTED_CHARS + 1);
        assert_eq!(line(&long), Some(format!("{}…", "x".repeat(QUOTED_CHARS - 1))));
        assert_eq!(line(&"x".repeat(QUOTED_CHARS)).map(|line| line.chars().count()), Some(QUOTED_CHARS));
    }

    #[test]
    fn a_confirmation_quotes_a_styled_message_without_its_markers() {
        for (written, shown) in [("**yes** now", "yes now"), ("`cargo run`", "cargo run"), ("so ||the twist||", "so")] {
            assert_eq!(first_line(&chat::Body::plain(written)).as_deref(), Some(shown), "{written}");
        }
    }

    /// Ada in a server that lists its people, Bo's profile open and read.
    fn bo_open(clock: &Clock) -> (Window, PlaceId) {
        let (mut window, owls) = crate::harness::chatting(clock);
        crate::harness::people_listed(&mut window, clock, owls);
        let todo = window.update(Message::Profile(owls, member("bo")), clock.at());
        assert!(matches!(&todo[..], [Ask::At(_, ask)] if crate::harness::is(ask, crate::harness::Op::GetProfile)));
        let read = place::PeopleMessage::Profile { user_id: member("bo"), answer: Ok(wire::Profile::default()) };
        tell(&mut window, clock, owls, place::Message::People(read));
        (window, owls)
    }

    fn profile(window: &mut Window, clock: &Clock, said: ProfileMessage) -> Vec<Ask> {
        window.update(Message::Dialog(DialogMessage::Profile(said)), clock.at())
    }

    fn noted(window: &Window) -> String {
        window.profile_dialog().map(|view| view.note).unwrap_or_default()
    }

    #[test]
    fn a_note_is_set_on_blur_only_when_changed() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = bo_open(&clock);
        assert!(profile(&mut window, &clock, ProfileMessage::Blurred).is_empty(), "nothing changed");
        assert!(profile(&mut window, &clock, ProfileMessage::Typed("  met at game night ".into())).is_empty());
        let todo = profile(&mut window, &clock, ProfileMessage::Blurred);
        let set = wire::SetNote { user_id: "bo".into(), note: Some("met at game night".into()) };
        assert!(matches!(&todo[..], [Ask::At(at, ask)] if *at == owls && sends(ask, set)), "{todo:?}");
        let kept = place::PeopleMessage::NoteSet { user_id: member("bo"), answer: Ok(()) };
        tell(&mut window, &clock, owls, place::Message::People(kept));
        assert!(profile(&mut window, &clock, ProfileMessage::Blurred).is_empty(), "kept as it is written");
        profile(&mut window, &clock, ProfileMessage::Typed("   ".into()));
        let todo = profile(&mut window, &clock, ProfileMessage::Blurred);
        let cleared = wire::SetNote { user_id: "bo".into(), note: None };
        assert!(matches!(&todo[..], [Ask::At(_, ask)] if sends(ask, cleared)), "an empty note clears: {todo:?}");
        let refused = place::PeopleMessage::NoteSet {
            user_id: member("bo"),
            answer: Err(crate::harness::refused(proto::chatkord_v1::ErrorCode::NotAuthorized)),
        };
        tell(&mut window, &clock, owls, place::Message::People(refused));
        assert!(window.profile_dialog().is_some_and(|view| view.refused.is_some()), "the dialog says why not");
        profile(&mut window, &clock, ProfileMessage::Typed("x".into()));
        assert!(window.profile_dialog().is_some_and(|view| view.refused.is_none()), "typing clears it");
    }

    #[test]
    fn a_note_past_its_bound_is_refused_not_cut() {
        let clock = Clock(Instant::now());
        let (mut window, _) = bo_open(&clock);
        profile(&mut window, &clock, ProfileMessage::Typed("kept".into()));
        let most = proto::rules::MAX_NOTE_CHARS;
        profile(&mut window, &clock, ProfileMessage::Typed("x".repeat(most + 1)));
        assert_eq!(noted(&window), "kept", "257 characters are not taken");
        profile(&mut window, &clock, ProfileMessage::Typed("x".repeat(most)));
        assert_eq!(noted(&window).chars().count(), most, "the bound itself is");
    }

    #[test]
    fn a_note_told_from_another_device_replaces_one_not_being_edited() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = bo_open(&clock);
        let told = |note: &str| {
            place::Message::People(place::PeopleMessage::Note { user_id: member("bo"), note: Some(note.into()) })
        };
        tell(&mut window, &clock, owls, told("from the phone"));
        assert_eq!(noted(&window), "from the phone");
        profile(&mut window, &clock, ProfileMessage::Typed("half written".into()));
        tell(&mut window, &clock, owls, told("from the other device"));
        assert_eq!(noted(&window), "half written", "what is being written stays");
    }

    #[test]
    fn copy_user_id_in_the_more_menu_copies_the_id_and_closes_the_menu() {
        let clock = Clock(Instant::now());
        let (mut window, _) = bo_open(&clock);
        profile(&mut window, &clock, ProfileMessage::More);
        assert!(window.profile_dialog().is_some_and(|view| view.more), "the menu is open");
        profile(&mut window, &clock, ProfileMessage::CopyUserId);
        assert_eq!(window.copying(), Some("bo"));
        assert!(window.profile_dialog().is_some_and(|view| !view.more), "the menu closed");
    }

    #[test]
    fn each_accepted_role_save_create_and_delete_toasts_its_words() {
        use crate::place::{Form, PageMessage};
        use words::{Phrase, Sentence};
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        let said = |window: &Window| window.toast().map(|toast| toast.said().clone());
        let success = |phrase| Some(Sentence::Phrase(phrase));
        tell(&mut window, &clock, owls, place::Message::Page(PageMessage::Saved { form: Form::Roles, answer: Ok(()) }));
        assert_eq!(said(&window), success(Phrase::RolesUpdated));
        tell(&mut window, &clock, owls, place::Message::Page(PageMessage::RoleCreated(Ok(Vec::new()))));
        assert_eq!(said(&window), success(Phrase::RoleCreated));
        tell(&mut window, &clock, owls, place::Message::Page(PageMessage::RoleDeleted(Ok(()))));
        assert_eq!(said(&window), success(Phrase::RoleDeleted));
    }

    #[test]
    fn the_profile_width_follows_the_window() {
        let width = |width, height| profile_width(Room { width, height });
        assert!((width(1280.0, 800.0) - 578.484).abs() < 0.01);
        assert_eq!(width(2560.0, 1440.0), 640.0);
        assert_eq!(width(500.0, 2000.0), 452.0);
    }

    #[test]
    fn the_profile_dialog_scales_its_parts_by_its_width_over_600() {
        let (window, _) = bo_open(&Clock(Instant::now()));
        let shown = window.profile_dialog().expect("open");
        let view = |width| ProfileView { width, ..shown.clone() };
        assert!((view(640.0).scale() - 1.0667).abs() < 0.0001);
        assert_eq!(view(600.0).scale(), 1.0);
        assert_eq!(view(450.0).scale(), 0.75);
    }
}
