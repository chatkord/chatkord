//! What is done in a discussion, and what is reported for it.

use super::*;

/// Where a message with a code block stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeIn {
    /// The timeline.
    Timeline,
    /// The panel of pinned messages.
    Pins,
}

/// What a person does in a text channel, and what the host reports about it.
#[derive(Clone, Debug)]
pub enum DiscussionMessage {
    /// A text channel picked in the list, by its id.
    Open(ChannelId),
    /// A page of history read at an end, or the first (`end` none), or why not.
    Page {
        /// The timeline it is of.
        timeline: TimelineId,
        /// The end it extends; none for the first page.
        end: Option<End>,
        /// The page.
        page: Result<chat::Page, LinkError>,
    },
    /// A message the server told, as it is now.
    Told {
        /// The timeline it is in.
        timeline: TimelineId,
        /// The message.
        message: Box<chat::Message>,
    },
    /// A writer's messages the server deleted at once.
    Withdrawn {
        /// The timeline they are in.
        timeline: TimelineId,
        /// Which, and at what revision.
        withdrawn: chat::Withdrawn,
    },
    /// What changed since the revision the timeline had read, or why not.
    CaughtUp {
        /// The timeline.
        timeline: TimelineId,
        /// The changes, whether to read the channel again instead, and its revision now.
        changes: Result<Caught, LinkError>,
    },
    /// Where the list is: the view's bottom `from_end` pixels above the end of the rows, in a view `viewport` tall.
    Scrolled {
        /// Pixels under the view's bottom.
        from_end: f32,
        /// The view's height.
        viewport: f32,
    },
    /// A row was laid out at this height, which the list builds only the rows near its view by.
    Measured {
        /// The row.
        row: RowKey,
        /// Its height in pixels.
        height: f32,
    },
    /// The person moved the list.
    Flicked,
    /// "Jump to present": the newest page read again.
    JumpToPresent,
    /// The first page asked for again after it failed.
    Retry,
    /// The composer's text changed.
    Draft(String),
    /// A markup key pressed over the composer's selection: its markers wrapped round it or taken out of it, the
    /// selection's ends in bytes of the text the field shows.
    Markup {
        /// The markup the key stands for.
        kind: chat::Markup,
        /// Where the selection was started from.
        anchor: usize,
        /// Where the caret is, before the anchor for a selection taken backwards.
        focus: usize,
    },
    /// Send what the composer holds.
    Send,
    /// A send was answered, or why not.
    Sent {
        /// The timeline it went to.
        timeline: TimelineId,
        /// The root of the thread it began, as it was asked.
        thread_of: Option<MessageId>,
        /// The send it answers.
        nonce: terms::Nonce,
        /// The message as stored.
        sent: Result<Box<chat::Message>, LinkError>,
    },
    /// A press on a message's text, at `spot`: the caret, the word or the paragraph, by how many came in a row.
    Pressed {
        /// The message's row.
        row: RowKey,
        /// Where in its text.
        spot: Spot,
    },
    /// The pointer moved with the press held, to `spot` in the pressed message's text.
    Dragged(Spot),
    /// The press was let go.
    Released,
    /// Copy the selected text.
    CopySelection,
    /// A message's menu opened, on a right press or from the keyboard.
    Menu(MessageId),
    /// The menu put away.
    CloseMenu,
    /// Copy a message's text.
    Copy(MessageId),
    /// The copy button of a message's code block, the `block`th from its words' start, pressed.
    CopyCode {
        /// The message.
        message: MessageId,
        /// Which of its code blocks.
        block: usize,
        /// Where the message stands: the timeline, or the pins.
        from: CodeIn,
    },
    /// Edit one's own message in place.
    Edit(MessageId),
    /// The edited text changed.
    EditDraft(String),
    /// Save the edit.
    SaveEdit,
    /// Leave the message as it was.
    CancelEdit,
    /// An edit or a delete was answered with the message as it is now, or why not.
    Changed(Result<Box<chat::Message>, LinkError>),
    /// Delete on a message: the window asks first, for one's own message or, with the word, another's.
    Delete(MessageId),
    /// The window's confirmation of a delete: sent while the message is still one this account may delete.
    DeleteConfirmed(MessageId),
    /// The composer's cursor moved, to this many scalars in.
    Caret(usize),
    /// Down in an open chooser.
    ChooseNext,
    /// Up in an open chooser.
    ChoosePrevious,
    /// A choice of the open chooser pressed, by its place; none for the selected one, by Enter or Tab.
    Choose(Option<usize>),
    /// Escape in the composer: the chooser goes, else the reply.
    Escape,
    /// Reply to a message, from its hover bar or menu.
    Reply(MessageId),
    /// The reply bar's "@ On" pressed: the reply mentions its author, or no longer.
    MentionAuthor,
    /// The reply bar's ✕.
    CancelReply,
    /// The composer's attach button: the system's picker opens.
    Attach,
    /// What the picker gave for a composer, or that this system has none.
    Picked {
        /// The composer it was for.
        compose: Compose,
        /// The files picked; none when the picker was closed.
        picked: Result<Vec<std::path::PathBuf>, NoPicker>,
    },
    /// Files dropped on the open channel.
    Dropped(Vec<std::path::PathBuf>),
    /// What an upload said of itself.
    Upload {
        /// The composer that holds it.
        compose: Compose,
        /// The upload.
        upload: Upload,
        /// How far it is, or the server's file, or why it was refused.
        said: Result<Uploaded, terms::FileError>,
    },
    /// A file's Cancel or Remove in the strip.
    RemoveFile(Upload),
    /// A file's more button in the strip: its menu opens, or shuts.
    FileMenu(Upload),
    /// The file menu put away.
    CloseFileMenu,
    /// A file's "Spoiler attachment" or "Remove spoiler" in its menu.
    SpoilerFile(Upload),
    /// A covered file of the strip pressed.
    UncoverFile(Upload),
    /// A file's "Edit attachment" in its menu: its dialog opens over the window.
    EditFile(Upload),
    /// What the Edit attachment dialog saved for a file of the strip.
    Describe {
        /// The file.
        upload: Upload,
        /// What it shows, in words; none for none.
        alt: Option<proto::rules::AltText>,
        /// How a reader is first shown it.
        cover: proto::rules::Cover,
    },
    /// A sent picture pressed with the right button: its menu opens where its author may describe it, else its
    /// message's.
    PictureMenu {
        /// The message it was sent with.
        message: MessageId,
        /// The picture.
        file: FileId,
    },
    /// A sent picture's "Edit alt text" in its menu: the dialog opens over the window.
    EditAlt {
        /// The message it was sent with.
        message: MessageId,
        /// The picture.
        file: FileId,
    },
    /// The server's answer to an edit of a picture's alt text: the message as it is now, or why not. The Edit alt text
    /// dialog waiting for it reads it first.
    AltChanged(Result<Box<chat::Message>, LinkError>),
    /// An emoji picked for a message in the picker: this account reacts with it.
    React(MessageId, chat::ReactionEmoji),
    /// A reaction's chip pressed: this account reacts with it, or takes its reaction back.
    Reaction(MessageId, chat::ReactionEmoji),
    /// The server's answer to a reaction.
    Reacted(Result<(), LinkError>),
    /// This account's own reactions on a message, as the server tells them to its sockets.
    ReactionsOfYours {
        /// The timeline.
        timeline: TimelineId,
        /// The message.
        message: MessageId,
        /// The message's revision they are of.
        revision: u64,
        /// The emoji, whole.
        mine: Vec<chat::ReactionEmoji>,
    },
    /// Pin a message, from its menu.
    Pin(MessageId),
    /// Unpin a message, from its menu or the pins panel.
    Unpin(MessageId),
    /// The server's answer to a pin or an unpin.
    Pinned(Result<(), LinkError>),
    /// "Pinned messages" in the header: the panel opens, or closes.
    TogglePins,
    /// The panel's list came near its end: the next page is read.
    MorePins,
    /// A page of pins, or why not.
    Pins {
        /// The timeline.
        timeline: TimelineId,
        /// The page.
        page: Result<chat::Page, LinkError>,
    },
    /// What the host made of a draft's first link, or none when it could not.
    Previewed {
        /// The composer that holds the draft.
        compose: Compose,
        /// The link it was made of.
        link: String,
        /// The preview.
        made: Option<PreviewMade>,
    },
    /// The composer's card for a link: taken out.
    RemovePreview,
    /// The message a reply quotes, read alone, or why not.
    Quoted {
        /// The timeline.
        timeline: TimelineId,
        /// The quoted message's place.
        place: u64,
        /// A page of at most it.
        page: Result<chat::Page, LinkError>,
    },
    /// A reply's quoted line or a pin's Jump: the list goes to the message at this place.
    Jump(u64),
    /// A spoiler pressed: shown.
    Reveal(MessageId, chat::SpoilerId),
    /// A covered file of a message pressed: shown to this viewer.
    Uncover(MessageId, FileId),
    /// A picture pressed: shown over the window at its size.
    View {
        /// The message it was sent with.
        message: MessageId,
        /// The picture.
        file: FileId,
    },
    /// The viewer's Close, or Escape.
    CloseViewer,
    /// The viewer stepped to the message's previous or next picture, by its arrow or its key.
    StepViewer(Step),
    /// A file's Save: the person is asked where.
    Save {
        /// The file.
        file: FileId,
        /// The name it was sent with.
        name: proto::files::AttachmentName,
    },
    /// What came of a save.
    Saved {
        /// The file.
        file: FileId,
        /// The name it was saved as.
        name: proto::files::AttachmentName,
        /// Where it went, or why not.
        saved: Result<SaveAnswer, terms::FileError>,
    },
    /// A web link could not be opened.
    NotOpened,
    /// In the emoji picker.
    Picker(PickerMessage),
    /// Who is writing in a timeline, as the server tells it whole.
    Typing {
        /// The timeline.
        timeline: TimelineId,
        /// Who, by id.
        users: Vec<MemberId>,
    },
}

/// A catch-up's answer, read.
#[derive(Clone, Debug, PartialEq)]
pub struct Caught {
    /// The messages changed, in revision order.
    pub changed: Vec<chat::Message>,
    /// Too much changed: the timeline is read again.
    pub reload: bool,
    /// The timeline's revision now.
    pub revision: u64,
}

impl From<&proto::chatkord_v1::Changes> for Caught {
    fn from(changes: &proto::chatkord_v1::Changes) -> Caught {
        Caught {
            changed: changes.changed.iter().filter_map(|message| chat::Message::try_from(message).ok()).collect(),
            reload: changes.reload,
            revision: changes.revision,
        }
    }
}
