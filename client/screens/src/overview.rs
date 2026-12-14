//! Server settings > Overview, an admin's: the server's picture and banner, name, colour and the switches of what it
//! offers, all one draft saved through the window's bar as one `EditServer`; and, for the owner, who the server is
//! handed on to. Each part follows a change made elsewhere unless it is being edited here.

use crate::colour::{self, Picker};
use crate::door::{CHATKORD, Server};
use crate::draft::{Draft, Editing, Merge};
use crate::picture_row::{self, PictureRow};
use crate::place;
use crate::place::Served;
use crate::place::ops;
use proto::chatkord_v1 as wire;
use proto::files::{FileId, FileKind};
use proto::rules::{Colour, MAX_NAME_CHARS, Place, Switch, TextRefused, text_shape};
use std::sync::Arc;
use terms::MemberId;

/// How many members the transfer offers at most.
pub(crate) const TRANSFER_OFFERS: usize = 10;

/// What the server is, as the form edits it.
#[derive(Clone, Debug, PartialEq)]
pub struct ServerValues {
    /// Its name as typed; empty for none.
    pub name: String,
    /// Its colour; none for Chatkord's.
    pub colour: Option<Colour>,
    /// Its picture.
    pub picture: Option<FileId>,
    /// Its banner.
    pub banner: Option<FileId>,
    /// Each switch the server has and whether it is on, in [`Switch::ALL`]'s order.
    pub switches: Vec<(Switch, bool)>,
}

impl ServerValues {
    fn switches_of(served: &Served) -> Vec<(Switch, bool)> {
        Switch::ALL.into_iter().filter(|switch| served.has(*switch)).map(|switch| (switch, served.on(switch))).collect()
    }
}

impl Merge for ServerValues {
    fn merge(was: &Self, edited: &Self, now: &Self) -> Self {
        let switches = now
            .switches
            .iter()
            .map(|(switch, on)| {
                let of =
                    |values: &ServerValues| values.switches.iter().find(|(one, _)| one == switch).map(|(_, on)| *on);
                let on = if of(edited) == of(was) { *on } else { of(edited).unwrap_or(*on) };
                (*switch, on)
            })
            .collect();
        ServerValues {
            name: if edited.name == was.name { now.name.clone() } else { edited.name.clone() },
            colour: if edited.colour == was.colour { now.colour } else { edited.colour },
            picture: if edited.picture == was.picture { now.picture } else { edited.picture },
            banner: if edited.banner == was.banner { now.banner } else { edited.banner },
            switches,
        }
    }
}

/// Why the name cannot be sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NameProblem {
    /// Over its bound in characters.
    TooLong,
    /// A line break or another control character.
    Characters,
}

/// Who the server is handed on to: the search, and the member picked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Transfer {
    query: String,
    picked: Option<MemberId>,
}

/// What a person does in the transfer.
#[derive(Clone, Debug)]
pub enum TransferMessage {
    /// The search's text after an edit.
    Query(String),
    /// A member picked.
    Pick(MemberId),
    /// The pick taken back.
    Unpick,
    /// The button pressed: the window opens its confirmation for the member picked.
    Ask,
}

/// A member the transfer offers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// Who.
    pub id: MemberId,
    /// The name others see.
    pub name: String,
}

impl Transfer {
    /// The search's text.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The member picked.
    pub fn picked(&self) -> Option<&MemberId> {
        self.picked.as_ref()
    }

    /// The members offered: those of `people` but `me` whose name holds the search, by name, at most
    /// [`TRANSFER_OFFERS`]; none unless `asker` is the owner.
    pub fn candidates<'a>(
        &self,
        people: impl IntoIterator<Item = (&'a MemberId, &'a str)>,
        me: &MemberId,
        asker: Place,
    ) -> Vec<Candidate> {
        if !asker.is_owner() {
            return Vec::new();
        }
        let query = self.query.trim().to_lowercase();
        let mut found: Vec<Candidate> = people
            .into_iter()
            .filter(|(id, name)| *id != me && name.to_lowercase().contains(&query))
            .map(|(id, name)| Candidate { id: id.clone(), name: name.to_owned() })
            .collect();
        found.sort_by(|a, b| {
            a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.id.as_str().cmp(b.id.as_str()))
        });
        found.truncate(TRANSFER_OFFERS);
        found
    }

    fn update(&mut self, message: TransferMessage) {
        match message {
            TransferMessage::Query(query) => self.query = query,
            TransferMessage::Pick(member) => self.picked = Some(member),
            TransferMessage::Unpick => self.picked = None,
            TransferMessage::Ask => {}
        }
    }
}

/// The page, open.
#[derive(Clone, Debug, PartialEq)]
pub struct Overview {
    draft: Draft<ServerValues>,
    picture: PictureRow,
    banner: PictureRow,
    picker: Picker,
    name_problem: Option<NameProblem>,
    transfer: Transfer,
}

/// What a person does on the page.
#[derive(Clone, Debug)]
pub enum Message {
    /// Something done in the picture's row, or the host's answer to its picker or upload.
    Picture(picture_row::Message),
    /// Something done in the banner's row.
    Banner(picture_row::Message),
    /// The name as typed.
    Name(String),
    /// Something done in the colour's picker.
    Colour(colour::Message),
    /// A switch turned on (true) or off.
    Switch(Switch, bool),
    /// Something done in the transfer.
    Transfer(TransferMessage),
}

/// What the page asks of the host: the system's picker, a picture checked and sent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Ask {
    Pick,
    Read(Arc<[u8]>, FileKind),
    Upload(Arc<[u8]>, FileKind, Option<portrait::Crop>),
}

impl From<Ask> for place::Ask {
    fn from(ask: Ask) -> place::Ask {
        match ask {
            Ask::Pick => place::Ask::PickPicture,
            Ask::Read(bytes, kind) => place::Ask::ReadPicture { bytes, kind },
            Ask::Upload(bytes, kind, crop) => place::Ask::UploadPicture { bytes, kind, crop },
        }
    }
}

impl Overview {
    /// Opened on what `server` says of itself now and `served` of what it offers.
    pub(crate) fn new(server: &Server, served: &Served) -> Overview {
        let values = ServerValues {
            name: server.name.clone().unwrap_or_default(),
            colour: server.colour,
            picture: server.picture,
            banner: None,
            switches: ServerValues::switches_of(served),
        };
        Overview {
            picture: PictureRow::new(values.picture),
            banner: PictureRow::of(FileKind::ServerBanner, None),
            picker: Picker::new(values.colour, CHATKORD),
            draft: Draft::new(values),
            name_problem: None,
            transfer: Transfer::default(),
        }
    }

    /// The form: what is saved and what is edited.
    pub fn draft(&self) -> &Draft<ServerValues> {
        &self.draft
    }

    /// The switches as edited, in the order they show.
    pub fn switches(&self) -> &[(Switch, bool)] {
        &self.draft.edited().switches
    }

    /// The row of the server's picture.
    pub fn picture(&self) -> &PictureRow {
        &self.picture
    }

    /// The row of the server's banner.
    pub fn banner(&self) -> &PictureRow {
        &self.banner
    }

    /// The name as typed.
    pub fn name(&self) -> &str {
        &self.draft.edited().name
    }

    /// What is wrong with the name, after a Save that stopped at it.
    pub fn name_problem(&self) -> Option<NameProblem> {
        self.name_problem
    }

    /// The picker of the server's colour, on Chatkord's while it has none.
    pub fn colour(&self) -> &Picker {
        &self.picker
    }

    /// The transfer of ownership.
    pub fn transfer(&self) -> &Transfer {
        &self.transfer
    }

    fn hold(&mut self, ask: picture_row::Ask, banner: bool) -> Option<Ask> {
        let kind = if banner { FileKind::ServerBanner } else { FileKind::ServerPicture };
        match ask {
            picture_row::Ask::Pick => Some(Ask::Pick),
            picture_row::Ask::Read(bytes) => Some(Ask::Read(bytes, kind)),
            picture_row::Ask::Upload(bytes, crop) => Some(Ask::Upload(bytes, kind, crop)),
            picture_row::Ask::Hold(held) => {
                if let Some(values) = self.draft.edit() {
                    if banner { values.banner = held } else { values.picture = held }
                }
                None
            }
        }
    }

    pub(crate) fn update(&mut self, message: Message) -> Option<Ask> {
        match message {
            Message::Picture(message) => {
                let banner = matches!(
                    message,
                    picture_row::Message::Picked(_)
                        | picture_row::Message::Uploaded(_)
                        | picture_row::Message::Read(_)
                        | picture_row::Message::Crop(_)
                ) && self.banner.doing() != picture_row::Doing::Nothing;
                if self.draft.saving() {
                    return None;
                }
                let asked = if banner { self.banner.update(message) } else { self.picture.update(message) }?;
                self.hold(asked, banner)
            }
            Message::Banner(message) => {
                if self.draft.saving() {
                    return None;
                }
                let asked = self.banner.update(message)?;
                self.hold(asked, true)
            }
            Message::Name(typed) => {
                if let Some(values) = self.draft.edit() {
                    values.name = typed;
                    self.name_problem = None;
                }
                None
            }
            Message::Colour(message) => {
                if self.draft.saving() {
                    return None;
                }
                self.picker.update(message);
                if let Some(values) = self.draft.edit() {
                    values.colour = self.picker.current();
                }
                None
            }
            Message::Switch(switch, on) => {
                if let Some(values) = self.draft.edit()
                    && let Some(shown) = values.switches.iter_mut().find(|(one, _)| *one == switch)
                {
                    shown.1 = on;
                }
                None
            }
            Message::Transfer(message) => {
                self.transfer.update(message);
                None
            }
        }
    }

    /// The server's answer to Save.
    pub(crate) fn saved(&mut self, taken: bool) {
        self.draft.answered(taken);
    }

    /// The server said what it offers now, here or on another device: a switch nobody has turned here follows it.
    pub(crate) fn offered(&mut self, served: &Served) {
        let mut now = self.draft.saved().clone();
        now.switches = ServerValues::switches_of(served);
        self.follow_values(now);
    }

    /// The server said what it is now, here or on another device.
    pub(crate) fn follow(&mut self, server: &Server) {
        let mut now = self.draft.saved().clone();
        now.name = server.name.clone().unwrap_or_default();
        now.colour = server.colour;
        now.picture = server.picture;
        self.follow_values(now);
    }

    /// The server's banner, as it greeted or changed it.
    pub(crate) fn follow_banner(&mut self, banner: Option<FileId>) {
        let mut now = self.draft.saved().clone();
        now.banner = banner;
        self.follow_values(now);
    }

    fn follow_values(&mut self, now: ServerValues) {
        self.draft.follow(now);
        self.rest_rows();
    }

    /// The rows and the picker show the form's values again, unless one is busy or open.
    fn rest_rows(&mut self) {
        let edited = self.draft.edited();
        self.picture.follow(edited.picture);
        self.banner.follow(edited.banner);
        if !self.picker.is_open() {
            self.picker = Picker::new(edited.colour, CHATKORD);
        }
    }
}

fn shaped(name: &str) -> Result<Option<String>, NameProblem> {
    match text_shape(name, MAX_NAME_CHARS) {
        Ok(name) => Ok(Some(name.to_string())),
        Err(TextRefused::Empty) => Ok(None),
        Err(TextRefused::TooLong) => Err(NameProblem::TooLong),
        Err(TextRefused::ControlCharacter) => Err(NameProblem::Characters),
    }
}

impl Editing for Overview {
    fn saving(&self) -> bool {
        self.draft.saving()
    }

    fn unsaved(&self) -> bool {
        self.draft.dirty()
    }

    fn reset(&mut self) {
        self.draft.reset();
        self.name_problem = None;
        self.rest_rows();
        self.picker = Picker::new(self.draft.edited().colour, CHATKORD);
    }

    fn save(&mut self) -> Option<place::Ask> {
        if self.draft.saving() || !self.draft.dirty() {
            return None;
        }
        let shaped_name = match shaped(&self.draft.edited().name) {
            Ok(name) => name,
            Err(problem) => {
                self.name_problem = Some(problem);
                return None;
            }
        };
        let (saved, edited) = self.draft.ask()?;
        let kept_name = shaped(&saved.name).ok().flatten();
        let file = |held: Option<FileId>| wire::FileChange { file_id: held.map(|held| held.to_string()) };
        let edit = wire::EditServer {
            name: (shaped_name != kept_name).then_some(wire::TextChange { text: shaped_name }),
            colour: (edited.colour != saved.colour)
                .then(|| wire::ColourChange { colour: edited.colour.map(|colour| colour.to_string()) }),
            picture: (edited.picture != saved.picture).then(|| file(edited.picture)),
            banner: (edited.banner != saved.banner).then(|| file(edited.banner)),
            switches: edited
                .switches
                .iter()
                .filter(|shown| !saved.switches.contains(shown))
                .map(|(switch, on)| wire::SwitchState { switch: switch.wire().into(), on: *on })
                .collect(),
        };
        if edit == wire::EditServer::default() {
            self.draft.answered(true);
            return None;
        }
        Some(ops::edit_server(edit))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{self, sends};
    use proto::chatkord_v1::ErrorCode;

    const OWL: FileId = FileId::from_bytes([7; FileId::LEN]);
    const ELK: FileId = FileId::from_bytes([8; FileId::LEN]);
    const FOX: FileId = FileId::from_bytes([9; FileId::LEN]);

    fn open() -> Overview {
        Overview::new(&harness::server("books.example.invalid", "Book club"), &Served::read(&[]))
    }

    fn pick(page: &mut Overview, banner: bool, held: FileId) {
        let message = |m| if banner { Message::Banner(m) } else { Message::Picture(m) };
        assert_eq!(page.update(message(picture_row::Message::Choose)), Some(Ask::Pick));
        let bytes: Arc<[u8]> = Arc::from(&[1u8, 2, 3][..]);
        let kind = if banner { FileKind::ServerBanner } else { FileKind::ServerPicture };
        assert_eq!(
            page.update(Message::Picture(picture_row::Message::Picked(picture_row::Picked::File(bytes.to_vec())))),
            Some(Ask::Read(bytes.clone(), kind))
        );
        page.update(Message::Picture(picture_row::Message::Read(Ok((4096, 4096)))));
        let saved = page.update(Message::Picture(picture_row::Message::Crop(picture_row::CropMessage::Save)));
        assert!(matches!(saved, Some(Ask::Upload(_, sent, Some(_))) if sent == kind));
        page.update(Message::Picture(picture_row::Message::Uploaded(Ok(held))));
    }

    #[test]
    fn name_colour_icon_banner_and_switches_are_one_edit_server() {
        let mut page = open();
        assert!(!page.unsaved() && page.save().is_none());
        page.update(Message::Name("  Film club ".into()));
        page.update(Message::Colour(colour::Message::Toggle));
        page.update(Message::Colour(colour::Message::Typed("#3d7fd6".into())));
        page.update(Message::Colour(colour::Message::Done));
        pick(&mut page, false, OWL);
        pick(&mut page, true, ELK);
        page.update(Message::Switch(Switch::Threads, false));
        assert!(page.unsaved());
        let ask = page.save().expect("asked");
        let edit = wire::EditServer {
            name: Some(wire::TextChange { text: Some("Film club".into()) }),
            colour: Some(wire::ColourChange { colour: Some(Colour::new(0x3D, 0x7F, 0xD6).to_string()) }),
            picture: Some(wire::FileChange { file_id: Some(OWL.to_string()) }),
            banner: Some(wire::FileChange { file_id: Some(ELK.to_string()) }),
            switches: vec![wire::SwitchState { switch: Switch::Threads.wire().into(), on: false }],
        };
        assert!(sends(&ask, edit), "{ask:?}");
        assert!(page.save().is_none() && page.update(Message::Name("x".into())).is_none());
        assert_eq!(page.name(), "  Film club ", "nothing is typed while a save is out");
        page.saved(false);
        assert!(page.unsaved(), "a refused save keeps the edit");
        assert!(page.save().is_some());
        page.saved(true);
        assert!(!page.unsaved());
    }

    #[test]
    fn an_emptied_name_and_a_removed_picture_are_cleared_and_a_bad_name_stops_save() {
        let server = harness::server("books.example.invalid", "Book club");
        let mut page = Overview::new(&Server { picture: Some(OWL), ..server }, &Served::read(&[]));
        page.update(Message::Name(String::new()));
        page.update(Message::Picture(picture_row::Message::Remove));
        let ask = page.save().expect("asked");
        let edit = wire::EditServer {
            name: Some(wire::TextChange { text: None }),
            picture: Some(wire::FileChange { file_id: None }),
            ..Default::default()
        };
        assert!(sends(&ask, edit), "{ask:?}");
        page.saved(false);
        page.update(Message::Name("n".repeat(MAX_NAME_CHARS + 1)));
        assert!(page.save().is_none() && !page.draft().saving());
        assert_eq!(page.name_problem(), Some(NameProblem::TooLong));
        page.update(Message::Name("a\nb".into()));
        assert!(page.save().is_none());
        assert_eq!(page.name_problem(), Some(NameProblem::Characters));
    }

    #[test]
    fn a_held_icon_is_reset_with_the_form() {
        let mut page = open();
        pick(&mut page, false, OWL);
        assert_eq!(page.picture().held(), Some(OWL));
        page.reset();
        assert_eq!((page.picture().held(), page.draft().edited().picture), (None, None));
        assert!(!page.unsaved());
        page.update(Message::Colour(colour::Message::Toggle));
        page.update(Message::Colour(colour::Message::Typed("#3d7fd6".into())));
        page.reset();
        assert_eq!(page.colour().current(), None);
    }

    #[test]
    fn the_server_changing_reaches_the_parts_not_edited_here() {
        let mut page = open();
        page.update(Message::Name("Mine".into()));
        let server = Server {
            colour: Some(Colour::new(1, 2, 3)),
            name: Some("Theirs".into()),
            ..harness::server("books.example.invalid", "x")
        };
        page.follow(&server);
        assert_eq!((page.name(), page.draft().edited().colour), ("Mine", Some(Colour::new(1, 2, 3))));
        page.follow_banner(Some(FOX));
        assert_eq!((page.banner().held(), page.draft().edited().banner), (Some(FOX), Some(FOX)));
        page.update(Message::Switch(Switch::Search, false));
        page.offered(&Served::read(&[Switch::Threads]));
        let on = |switch| page.switches().iter().find(|(one, _)| *one == switch).map(|(_, on)| *on);
        assert_eq!((on(Switch::Threads), on(Switch::Search)), (Some(false), Some(false)));
        assert_eq!(page.draft().saved().switches.iter().filter(|(_, on)| !*on).count(), 1);
    }

    #[test]
    fn a_switch_shows_only_where_the_server_has_it_so_none_is_sent_that_it_refuses() {
        let names = Switch::FlexibleChannelNames;
        let server = harness::server("books.example.invalid", "Book club");
        let older = Served::read(&[]).offering(&[proto::chatkord_v1::Feature::Favourites]);
        let mut page = Overview::new(&server, &older);
        assert!(page.switches().iter().all(|(switch, _)| *switch != names), "an older server has no such switch");
        assert_eq!(page.switches().len(), Switch::ALL.len() - 1);
        page.update(Message::Switch(names, false));
        assert!(page.save().is_none(), "nothing to send");
        let newer = Served::read(&[names]).offering(&[proto::chatkord_v1::Feature::FlexibleNamesSwitch]);
        let mut page = Overview::new(&server, &newer);
        assert!(page.switches().contains(&(names, false)));
        page.update(Message::Switch(names, true));
        let ask = page.save().expect("a switch the server has is sent");
        let edit = wire::EditServer {
            switches: vec![wire::SwitchState { switch: names.wire().into(), on: true }],
            ..Default::default()
        };
        assert!(sends(&ask, edit), "{ask:?}");
    }

    #[test]
    fn transfer_offers_at_most_ten_members_and_only_to_the_owner() {
        let ids: Vec<MemberId> = (0..14).map(|n| harness::member(&format!("m{n:02}"))).collect();
        let names: Vec<String> = (0..14).map(|n| format!("Member {n:02}")).collect();
        let people: Vec<(&MemberId, &str)> = ids.iter().zip(&names).map(|(id, name)| (id, name.as_str())).collect();
        let me = &ids[0];
        let mut page = open();
        let found = |page: &Overview, asker| page.transfer().candidates(people.iter().copied(), me, asker);
        assert_eq!(found(&page, Place::OWNER).len(), TRANSFER_OFFERS);
        assert!(found(&page, Place::OWNER).iter().all(|candidate| &candidate.id != me));
        assert_eq!(found(&page, Place::OWNER)[0].name, "Member 01", "by name");
        assert!(found(&page, Place::at(3)).is_empty(), "not an owner");
        page.update(Message::Transfer(TransferMessage::Query(" 13 ".into())));
        assert_eq!(found(&page, Place::OWNER).iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), ["Member 13"]);
        page.update(Message::Transfer(TransferMessage::Pick(ids[13].clone())));
        assert_eq!(page.transfer().picked(), Some(&ids[13]));
        page.update(Message::Transfer(TransferMessage::Unpick));
        assert_eq!(page.transfer().picked(), None);
        let _ = ErrorCode::NotFound;
    }
}
