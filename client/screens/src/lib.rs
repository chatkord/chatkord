//! What a screen decides, apart from how it looks and how it reaches the world. Each model is plain data: an input
//! goes in, the model changes, and the effects the host must carry out come back.
#![forbid(unsafe_code)]

mod about;
mod account;
mod asked;
mod call;
pub mod channel_settings;
pub mod channel_window;
mod channels;
mod chime;
mod chosen;
mod client_report;
mod closed;
pub mod colour;
mod custom_status;
mod discussion;
mod door;
pub(crate) mod draft;
mod shortcut;
/// The channel model the front end draws from: its messages, rows and their days.
pub use chat;
mod duplicate;
pub mod frame;
#[cfg(any(test, fuzzing))]
pub mod fuzz;
#[cfg(any(test, fuzzing, feature = "testing"))]
pub mod harness;
pub mod hosting;
mod invite;
mod link_channels;
mod loaded;
mod look;
mod members;
pub mod notice;
mod order;
mod overview;
mod paged;
mod people;
pub mod picker;
pub mod picture_row;
mod place;
pub mod popover_place;
mod proof;
pub mod quick;
mod reading;
mod reconnect;
mod roles;
mod selecting;
mod server_about;
mod server_report;
mod settings;
pub mod settings_catalogue;
mod setup;
mod shortened;
mod sign_in;
mod startup;
mod status;
mod tell;
pub mod tip_place;
mod update;
pub mod viewport;
pub mod webhooks;
mod window;

pub use about::{About, Line, LineKind, Note, encoder_row, protocol_said};
pub use account::{
    Account, AccountPage, ChangingPassword, Field, Message as AccountMessage, Problem as PasswordProblem, ProfileField,
    ProfileMessage, ProfileProblem, ProfileValues, same_as_now,
};
pub use asked::Asked;
pub use call::camera::{CameraSent, CanCamera, ListedCamera, OwnCamera};
pub use call::fit::{Placed, fit, whole_pixels};
pub use call::floating::{FloatAt, FloatMessage, Floating};
pub use call::health::{
    CallFigures, CallLooks, Flow, Graph, Health, KEPT, KEPT_CALLS, KEPT_LOOKS, LOOK_EVERY, MeasuredOn, Minute,
    Outgoing, OwnVideo, OwnWatch, Point, Reading, Reduced, Reduction, RoundTrip, RoundTrips, Spread, Tally,
};
pub use call::lens::{COVERED_AT_LEAST, Lens, Seen};
pub use call::quality::{Counts, Quality, Signal, SignalLevel};
pub use call::room::{End, Event as RoomEvent, Lane, Person, Room, Take, Track, Why};
pub use call::share::{Can, Route, ShareCard, ShareState, Shared, SoundApp, SoundSaid, Watched};
pub use call::sound::{DeviceOption, DeviceState, Keep, Listed, Sound};
pub use call::sources::{
    Card as SourceCard, Chooser, Painting, Source, SourceKey, SourceKind, Sources, Tab as SourcesTab,
};
pub use call::voice::{
    CameraSeen, Card, Connection, DeafenedBy, Grid, MutedBy, Pinned, Preview, SeatMark, Stage, Tile, grid,
};
pub use call::voice_settings::{CameraTest, ProbeAsk, ProbeHeard, VoiceProbe};
pub use call::{CallCard, CardState, MediaButton};
pub use channel_window::access::{
    AccessEditor, AccessGroup, AccessPage, AccessSet, Message as AccessMessage, OverrideRow, RowKind as AccessRowKind,
    Step as AccessStep, WordStateView,
};
pub use channel_window::overview::{
    ChannelOverview, ChannelValues, Message as ChannelOverviewMessage, OverviewKind, OverviewProblem,
};
pub use channel_window::{ChannelPage, ChannelWindow};
pub use channels::{
    ChannelAction, ChannelProblem, Deleting, DeletingCategory, Making, MakingMessage, Named as NameFor, Naming,
    folded_name,
};
pub use chime::Chime;
pub use chosen::{LengthNote, MatchNote};
pub use client_report::{
    Download, LISTED_LOG_LINES, Listing as ReportListing, Logs as ReportLogs, Machine, ReportMessage, Saved,
    Shown as ReportShown,
};
pub use custom_status::{ClearAfter, CustomDraft, CustomMessage, picked_emoji};
pub use door::{
    Admitted, Arrival, Ask as DoorAsk, Door, Errand, Found, Heard, Invite, Message, NameNote, Opening, Problem, Server,
    Shown, Step, Unvouched, Work, route_warning,
};
pub use draft::{Draft, Merge};
pub use duplicate::Duplicating;
pub use invite::{
    Expiry, GivenRole, InviteDates, InviteMenu, InviteMessage, InviteProblem, InviteTerms, Inviting, ListedInvite,
    Made, MostUses, RoleOption, Stage as InviteStage,
};
pub use loaded::Loaded;
pub use look::{PreviewMessage, preview, theme_phrase};
pub use members::{
    BanAsk, BanFinding, BanMessage, Banning, Finding, Kicking, ListedMember, MemberAction, MemberMenu,
    Message as MembersMessage, NoBans, Offered, Resetting, Transferring, counts as member_counts,
};
pub use net::Jitter;
pub use notice::{Notice, Subject};
pub use order::Moved;
pub use overview::{
    Candidate, Message as OverviewMessage, NameProblem, Overview, ServerValues, Transfer, TransferMessage,
};
pub use paged::{Cursor, Paged};
pub use people::{Stand, colour_of, presence_phrase};
pub use place::{
    Access, Answer as PlaceAnswer, Ask as PlaceAsk, Asked as PlaceAsked, Asks, Call, CallMessage, CallReturn, CardTool,
    Category, Caught, Channel, ChannelChange, ChannelList, ChannelStanding, CodeIn, Composing, Control, CountMove,
    Directory, Discussion, DiscussionMessage, Early, EditStage, Editing, EndCard, Faces, Fold, Form, FullScreen,
    History, LinkChannel, ListEntry, ListKey, ListMove, Lobby, LobbyMessage, Marked, Message as PlaceMessage,
    Moderation, Moment, Named, NoticeMessage, Occupant, Offers, OperatorNotice, Out, OutSound, Over, PageMessage,
    PaneRow, PaneStand, Panel, PeopleMessage, PeoplePage, PinnedScreen, PinnedShare, Place, PlaceId, Placement,
    RailState, Received, Reconnecting, Roster, RosterGroup, RosterLine, RosterMessage, RosterRow, Row, Sending,
    ServerMessage, ServerNotice, SessionMessage, Sight, SignedIn, Spot, Status, Strip, TextChannel, Unsent, VoiceCount,
    WayBack, Whom, listed, person_of, read_message, wire_colour,
};
pub use place::{
    AttachState, Attaching, CHOICES_SHOWN, ChannelLevel, Choice, Choosing, Compose, EmojiList, EmojiMessage, EmojiPage,
    MARK_EVERY, MuteFor, NoPicker, NotifyDialog, NotifyMessage, Notifying, Pane, Pins, Quoted, RateMessage, Replying,
    SaveAnswer, ServerEmoji, Slot, Toolbar, ToolbarBell, ToolbarStar, Typers, Upload, Uploaded, Viewing, level_phrase,
};
pub use place::{AuthorShown, Headcount, Opened, TimelineLine};
pub use place::{Banner, MemberProfile, ProfileState, Profiles, Seen as PresenceSeen};
pub use place::{
    Brief, ComposerGone, Conversation, ConversationRow, DeviceUse, FollowedThread, Idleness, Owner, PlaceUnread,
    PreviewLine, Readings, Roll, Root, Rows, Served, Talk, TalkMessage, ThreadRow, TimelineStanding, Title, Unread,
    With,
};
pub use place::{
    Edit as FavouriteEdit, Favourite, FavouriteGroup, FavouriteKind, FavouriteList, FavouriteRow, FavouritesMessage,
    Folder, Kept, Refused as FavouriteRefused, Starred, Target as FavouriteTarget,
};
pub use place::{EditAnswer, ListView, MenuOf, ReadMessage, ViewMessage};
pub use place::{Fetched, PickFor, PickerMessage, PickerSection, Picking};
pub use place::{
    FoundFile, FoundIn, LinkPreviewShown, PREVIEW_PAUSE, PreviewMade, PreviewPicture, SEARCH_PAUSE, Search,
    SearchMessage, SearchStage, Walk,
};
pub use place::{
    ROSTER_BOTTOM, ROSTER_BUTTON, ROSTER_HEADING, ROSTER_HEADING_ABOVE, ROSTER_HEADING_BELOW, ROSTER_ROW, ROSTER_SIDE,
    ROSTER_SPACING, ROSTER_TOP,
};
pub use proof::{Leaving, Proof, Refused};
pub use proto::rules::Place as RolePlace;
pub use report::Side as ReportSide;
pub use roles::{
    DeletingRole, ListedRole, Message as RolesMessage, RoleEditorView, RoleKind, RoleList, RoleOrder, RoleProblem,
    RoleRow, RoleValues, Roles, RolesView, WORD_GROUPS, WordGroupView, WordRowView, grant_words,
};
pub use server_about::{
    Message as ServerAboutMessage, NoticeField, NoticeForm, NoticeMessage as NoticeFormMessage, ServerAbout,
};
pub use server_report::{ReportLine, ServerReport};
pub use settings::{Measure, OverridePanel, PAGES, Page, PageGroup, ServerPageEntry, ServerSettings};
pub use setup::{Message as SetUpMessage, SetUp};
pub use shortcut::{Cap, Key, Press, Shortcut};
pub use sign_in::{Effect, Input, Refusal, Report, SignIn, Standing, Target};
pub use startup::{TrayItem, TrayMenu, TrayPick};
pub use status::{StatusDot, StatusFor, StatusMenu, StatusMessage, StatusRow, StatusWord};
pub use tell::{
    Action, Callout, ConnectionBar, Device, Faults, FieldSaid, FieldTone, Mark, Offer, Reach, Slate, StateLine,
    Telling, Toast,
};
pub use update::{
    CHECK_EVERY, CLOCK_EVERY, FIRST_CHECK, InVoice, Percent, RestartOffer, SendsVideo, Unfinished, UpdateAsk,
    UpdateButton, UpdateCard, UpdateFound, UpdateMessage, UpdateNotice, UpdateStage, Updates, clock_in, is_due,
};
pub use window::{
    AddMessage, AddRow, AddView, AddingFavourites, FavouriteDrop, FavouriteMenu, FavouriteMenuItem, FavouriteMenuView,
    FavouriteNamed, FavouriteNaming, FavouriteOn, FavouritePick, FavouriteSub,
};
pub use window::{
    Adding, AdminPart, AppAbout, ArrivalNote, Ask, Asking, Build, CallBadge, CardFoot, CardForm, CardProfile, Carried,
    ClearOption, Clicked, ConversationFrom, ConversationItem, ConversationMenu, ConversationMenuView, ConversationPick,
    ConversationTile, CropFor, CropView, CustomLine, CustomRow, CustomStatusView, DetailsMessage, DetailsOpen,
    DetailsSubject, DetailsTab, DetailsView, DevicePage, Dialog, DialogMessage, DropTarget, Edge, EdgePills, Entry,
    EntryIcon, FavouriteFailure, FavouriteItem, FavouriteSection, FavouritesView, FolderEntry, FolderMenuView,
    FolderPick, FolderSettings, FolderSettingsView, FolderTile, FullView, Hit, HomeEntry, HomePick, HomeRow, HomeView,
    LanguageSaid, LastOpen, ListButton, ListGlyph, ListItem, ListMenu, ListMenuView, ListPick, Mentions, Menu,
    MenuFrom, Message as WindowMessage, MobilePage, MoreItem, MoreMenu, MoreMenuView, MutedUntil, NewPill, NotCopied,
    NoteSheetMessage, NoteSheetView, Origin, PanelLine, PersonCard, PersonCardPick, PersonFrom, PersonMenu,
    PersonMenuPick, PersonOpen, Pick, Pill, PoppedOut, ProfileFocus, ProfileMessage as ProfileDialogMessage,
    ProfileView, Profiling, RailDrag, RailModel, RailPart, RailRow, RailSaid, RailTile, RailTip, ReportDialog,
    Revision, RoamMessage, Roamed, RoleBadge, RoleShown, RowItem, RowMenu, RowMenuView, RowPick, SearchSheetView,
    SettingsRow, Showing, SkeletonCategory, Stated, Tab, Tabs, TileLook, TileShape, TileState, TipFace, TipKind,
    UserPanelView, VoiceActivity, VoiceTip, Window, favourites_skeleton, rail_drop, whole_seconds,
};
pub use window::{
    Awake, Badge, BadgeShown, IDLE_AFTER, IdleRun, IdleWatch, POPUP_BODY_MAX, POPUP_ID_MAX, POPUP_TITLE_MAX, PopupId,
};
mod emoji_settings;
pub use emoji_settings::{
    Doing as EmojiDoing, EmojiSettings, Message as EmojiPageMessage, Named as EmojiNamed, Naming as EmojiNaming,
};
pub use settings_catalogue::{
    CATALOGUE, Choice as RowChoice, Control as RowControl, Group as SettingsGrouping, Kind, Needs, Note as RowNote,
    PageEntry, PageIcon, PageName, RowDid, RowEntry, RowId, Said, SectionEntry, SectionId, SectionLook, SelectWidth,
    Step as RowStep, SubEntry,
};
pub use window::{
    AttachmentEdit, DeletingEmoji, DeletingMessage, EditingAttachment, OpenTopic, OpeningLink, Passage, PassageMessage,
    TopicView, profile_width,
};
pub use window::{
    Found as SettingsFound, FoundItem, LinkItem, Os, OverrideList, Overrides, PageFound, ProfileCard, ProjectLink,
    ScrollTo, SearchMessage as SettingsSearchMessage, Searching, SectionItem, SectionTree, SettingsFoot, SettingsGroup,
    SettingsHeading, SettingsItem, SettingsList, SettingsTarget, SettingsTitle, SpyMessage, SystemSaid, TitleKind,
    Unsaved, UnsavedMessage,
};
pub use window::{ListSub, ServerSub, SubItem, SubMenu};
