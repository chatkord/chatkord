//! The doors: the welcome window's steps, the same steps in the add dialog, and the open server's own panel, each
//! a `screens::Door` said in the window's words. A password never reaches Slint: each key comes here, is added to the
//! `Secret` the door holds, and the whole of it goes back as the door's message; Slint is told only its length, and
//! its text only while it is revealed.

use super::Held;
use super::said::{callout, note, phrase, rgb, said, say};
use crate::picture::{Painted, Pictures};
use crate::{
    ActionView, AppWindow, AvatarView, DoorDid, DoorFoot, DoorSlot, DoorStep, DoorView, FieldView, FooterView, KeyView,
    MenuChoice, ReportLine, SecretView, SecretWhich, Send, ServerCardView,
};
use screens::{
    Callout, Invite, LanguageSaid, MatchNote, NameNote, Panel, PlaceId, PlaceMessage, Problem, ReportMessage,
    SessionMessage, Shown, Step, Window, WindowMessage, Work, route_warning,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::Secret;
use words::{Phrase, Sentence, Text, Words};

/// What one door holds that Slint may not: the server it is for, and its passwords as typed.
struct Kept {
    /// The server the door is for; none while that door is not shown.
    id: Option<PlaceId>,
    /// The password field's text.
    password: Secret,
    /// The repeat field's text.
    again: Secret,
}

impl Kept {
    fn new() -> Kept {
        Kept { id: None, password: Secret::new(String::new()), again: Secret::new(String::new()) }
    }

    /// What `door` holds now, for the keys that come before the next show.
    fn hold(&mut self, id: PlaceId, door: &screens::Door) {
        self.id = Some(id);
        if self.password != *door.password() {
            self.password = door.password().clone();
        }
        if self.again != *door.again() {
            self.again = door.again().clone();
        }
    }

    /// The door is not shown: nothing of it is held.
    fn drop_all(&mut self) {
        *self = Kept::new();
    }

    fn secret(&mut self, which: SecretWhich) -> &mut Secret {
        match which {
            SecretWhich::Password => &mut self.password,
            SecretWhich::Again => &mut self.again,
        }
    }
}

/// Every door's [`Kept`], and the Language field's choices, a model whose rows change one by one.
pub(super) struct Doors {
    welcome: Kept,
    adding: Kept,
    panel: Kept,
    languages: Rc<VecModel<MenuChoice>>,
}

impl Doors {
    pub(super) fn new() -> Doors {
        Doors { welcome: Kept::new(), adding: Kept::new(), panel: Kept::new(), languages: Rc::new(VecModel::default()) }
    }

    fn at(&mut self, slot: DoorSlot) -> &mut Kept {
        match slot {
            DoorSlot::Welcome => &mut self.welcome,
            DoorSlot::Adding => &mut self.adding,
            DoorSlot::Panel => &mut self.panel,
        }
    }
}

/// The server's name for a sentence: its own, else its address.
fn shown(door: &screens::Door) -> String {
    door.server().map(|server| server.shown().to_string()).unwrap_or_default()
}

/// A server's picture: its own where it has one, else its first letter on its colour, as a rounded square.
fn avatar(
    name: &str,
    colour: design::Rgb,
    picture: Option<&proto::files::FileId>,
    pictures: &mut Pictures,
) -> AvatarView {
    let slot = picture.map(|picture| {
        pictures.slot(&Painted::Picture { picture: *picture, radius: design::RAIL_RADIUS, faint: false })
    });
    let (glyph, letters, letters_share) = super::place_held::standing(screens::Stand::server(name));
    AvatarView {
        name: said(name),
        letters,
        letters_share,
        glyph,
        fill: rgb(colour),
        ink: rgb(design::readable_on(colour)),
        square: true,
        faint: 1.0,
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    }
}

/// The door's server, as its card shows it.
fn server_card(door: &screens::Door, words: &Words, pictures: &mut Pictures) -> ServerCardView {
    let change = phrase(words, Phrase::NotThisOne);
    match door.server() {
        Some(server) => ServerCardView {
            avatar: avatar(server.shown(), server.colour(), server.picture.as_ref(), pictures),
            name: said(server.shown()),
            // A server with no name of its own is shown by its address already.
            host: if server.name.is_some() { said(server.host()) } else { SharedString::default() },
            warning: route_warning(&server.url).map(|word| phrase(words, word)).unwrap_or_default(),
            change,
        },
        None => ServerCardView { change, ..ServerCardView::default() },
    }
}

/// A password field of `door`: the repeat field when `again`, with the rule as its placeholder where a new password
/// is `chosen`.
fn secret(door: &screens::Door, name: Phrase, again: bool, chosen: bool, invalid: bool, words: &Words) -> SecretView {
    let (value, revealed) =
        if again { (door.again(), door.revealed_again()) } else { (door.password(), door.revealed()) };
    let placeholder = if chosen && !again { say(words, &Sentence::AtLeast) } else { SharedString::default() };
    super::secret::view(words, name, placeholder, value, revealed, invalid)
}

/// The username field.
fn username(door: &screens::Door, invalid: bool, words: &Words) -> FieldView {
    FieldView {
        label: phrase(words, Phrase::UsernameLabel),
        text: said(door.username()),
        placeholder: SharedString::default(),
        invalid,
    }
}

/// The step's main button: pressed only when it does something.
fn main(door: &screens::Door, name: Phrase, words: &Words) -> ActionView {
    ActionView { shown: true, label: phrase(words, name), enabled: door.ready(), loading: false }
}

/// A problem under the field it is about, or one about the server in a box of its own.
fn problem(door: &screens::Door, view: &mut DoorView, words: &Words) {
    match door.problem().map(Problem::shown) {
        Some(Shown::Field(line)) => view.problem = note(Some(&line), words),
        Some(Shown::Callout(boxed)) => view.problem_box = callout(&boxed, words),
        None => {}
    }
}

/// A server's key, under its name.
fn key(name: Phrase, pin: &proto::pin::KeyPin, words: &Words) -> KeyView {
    KeyView { label: phrase(words, name), rows: said(pin.rows().collect::<Vec<_>>().join("\n")) }
}

/// The steps of a door on the welcome window or in the add dialog, which offers Cancel on its first.
fn steps(door: &screens::Door, in_dialog: bool, words: &Words, pictures: &mut Pictures) -> DoorView {
    let name = shown(door);
    let mut view = DoorView {
        back: phrase(words, Phrase::Back),
        cancel: phrase(words, Phrase::Cancel),
        server: server_card(door, words, pictures),
        ..DoorView::default()
    };
    match door.step() {
        Step::Add | Step::Finding => {
            view.step = DoorStep::Add;
            view.heading = phrase(words, Phrase::AddTitle);
            view.body = phrase(words, Phrase::AddBody);
            view.address = FieldView {
                label: phrase(words, Phrase::WhereLabel),
                text: said(door.text()),
                placeholder: phrase(words, Phrase::WherePlaceholder),
                invalid: door.problem().is_some_and(|problem| matches!(problem.shown(), Shown::Field(_))),
            };
            view.paste = phrase(words, Phrase::Paste);
            view.pasting = door.pasting();
            view.main = ActionView {
                shown: true,
                label: phrase(words, Phrase::Continue),
                enabled: door.ready(),
                loading: door.step() == Step::Finding,
            };
            view.cancellable = in_dialog;
            problem(door, &mut view, words);
        }
        Step::Trust => {
            view.step = DoorStep::Trust;
            view.heading = phrase(words, Phrase::PreviewTitle);
            if let Some(asked) = door.unvouched() {
                view.server.avatar = avatar(&asked.host, asked.colour(), None, pictures);
                view.server.name = said(&asked.host);
                view.key = key(Phrase::Fingerprint, &asked.pin, words);
            }
            let warning = Callout::new(Sentence::Text(Text::SelfSignedBody))
                .titled(Sentence::Phrase(Phrase::SelfSigned))
                .of(design::Status::Warning);
            view.warning = callout(&warning, words);
            if !door.invited() {
                view.line = phrase(words, Phrase::SignInThere);
            }
            view.trust = phrase(words, Phrase::TrustServer);
        }
        Step::Preview => {
            view.step = DoorStep::Preview;
            view.heading = phrase(words, Phrase::PreviewTitle);
            match door.invite() {
                Some(Invite::Works { owner: true, .. }) => {
                    let owner = Callout::new(Sentence::YoullOwn(name)).titled(Sentence::Phrase(Phrase::OwnerInvite));
                    view.invite_box = callout(&owner, words);
                }
                Some(Invite::Works { until, owner: false, .. }) => {
                    view.invite_works = phrase(words, Phrase::InviteWorks);
                    if let Some(until) = until {
                        view.invite_until = say(words, &Sentence::Until(until));
                    }
                }
                Some(Invite::Refused) => {
                    let refused = Callout::new(Sentence::Text(Text::InviteRefused)).of(design::Status::Danger);
                    view.invite_box = callout(&refused, words);
                    view.other = ActionView {
                        shown: true,
                        label: phrase(words, Phrase::HaveAccount),
                        enabled: true,
                        loading: false,
                    };
                    view.other_shown = true;
                }
                None => view.line = phrase(words, Phrase::SignInThere),
            }
            view.main = main(door, Phrase::Continue, words);
        }
        Step::Create => {
            view.step = DoorStep::Create;
            view.heading = say(words, &Sentence::CreateTitle(name.clone()));
            let name_note = door.name_note();
            view.username = username(door, !matches!(name_note, NameNote::Hint), words);
            view.name_note = note(Some(&name_note.said(&name, door.username())), words);
            if name_note == NameNote::Taken {
                view.taken_link = phrase(words, Phrase::SignInInstead);
            }
            view.password = secret(door, Phrase::PasswordLabel, false, true, false, words);
            view.again = secret(
                door,
                Phrase::PasswordAgainLabel,
                true,
                true,
                door.match_note() == Some(MatchNote::Differs),
                words,
            );
            view.length_note = note(door.length_note().map(|line| line.said()).as_ref(), words);
            view.match_note = note(door.match_note().map(|line| line.said()).as_ref(), words);
            problem(door, &mut view, words);
            view.main = main(door, Phrase::CreateAction, words);
            view.footer = FooterView {
                lead: say(words, &Sentence::AlreadyHave(name)),
                link: phrase(words, Phrase::SignInAction),
                did: DoorDid::ToSignIn,
            };
        }
        Step::SignIn => {
            view.step = DoorStep::SignIn;
            sign_in(door, &mut view, words);
            view.main = main(door, Phrase::SignInAction, words);
            view.footer = if door.can_create() {
                FooterView {
                    lead: phrase(words, Phrase::NewHere),
                    link: phrase(words, Phrase::CreateAnAccount),
                    did: DoorDid::ToCreate,
                }
            } else {
                FooterView {
                    lead: phrase(words, Phrase::NeedInvite),
                    link: phrase(words, Phrase::PasteOne),
                    did: DoorDid::StartOver,
                }
            };
        }
        Step::Working => {
            view.step = DoorStep::Working;
            view.server.avatar =
                avatar(&name, door.server_colour(), door.server().and_then(|server| server.picture.as_ref()), pictures);
            view.doing = match door.work() {
                Some(Work::Creating) => say(words, &Sentence::Creating(name)),
                Some(Work::SavingPassword) => phrase(words, Phrase::SavingPassword),
                Some(Work::SigningIn) | None => say(words, &Sentence::SigningIn(name)),
            };
            view.cancellable = true;
        }
        Step::NewPassword => new_password(door, &mut view, words),
        Step::Opening | Step::Done => {
            view.step = DoorStep::Waiting;
            view.server.avatar =
                avatar(&name, door.server_colour(), door.server().and_then(|server| server.picture.as_ref()), pictures);
            view.doing = say(words, &Sentence::Connecting(name));
        }
        Step::Retrying => {
            view.step = DoorStep::Retrying;
            view.server.avatar =
                avatar(&name, door.server_colour(), door.server().and_then(|server| server.picture.as_ref()), pictures);
            view.doing = say(words, &Sentence::NoAnswer(name));
            view.notice = door.notice().map(|notice| phrase(words, notice)).unwrap_or_default();
            view.retry = phrase(words, Phrase::TryAgain);
        }
    }
    view
}

/// What Sign in and a server's own sign-in share: the title, why it is asked, the fields, and the forgotten
/// password's note.
fn sign_in(door: &screens::Door, view: &mut DoorView, words: &Words) {
    let name = shown(door);
    let wrong = matches!(door.problem(), Some(Problem::Wrong { .. }));
    view.heading = say(words, &Sentence::SignInTitle(name.clone()));
    if let Some(why) = door.why() {
        view.why = callout(&Callout::new(why.clone()), words);
    }
    view.username = username(door, false, words);
    view.password = secret(door, Phrase::PasswordLabel, false, false, wrong, words);
    problem(door, view, words);
    view.forgot_link = phrase(words, Phrase::ForgotPassword);
    if door.forgot_open() {
        view.forgot = callout(&Callout::new(Sentence::Forgot(name)).dismissable(), words);
    }
}

/// A temporary password to replace.
fn new_password(door: &screens::Door, view: &mut DoorView, words: &Words) {
    view.step = DoorStep::NewPassword;
    view.heading = phrase(words, Phrase::NewPasswordTitle);
    view.body = say(words, &Sentence::NewPasswordBody(shown(door)));
    view.password = secret(door, Phrase::NewPasswordLabel, false, true, false, words);
    view.again =
        secret(door, Phrase::NewPasswordAgainLabel, true, true, door.match_note() == Some(MatchNote::Differs), words);
    view.length_note = note(door.length_note().map(|line| line.said()).as_ref(), words);
    view.match_note = note(door.match_note().map(|line| line.said()).as_ref(), words);
    problem(door, view, words);
    view.main = ActionView {
        shown: true,
        label: phrase(words, Phrase::SaveAndContinue),
        enabled: door.ready(),
        loading: door.work() == Some(Work::SavingPassword),
    };
}

/// A server's own panel in the app window, at `panel`: signed out, a temporary password to replace, a deleted
/// account with only its reason and Remove, or a changed key. No way back and no other server: the rail is the way
/// to those.
fn panel(door: &screens::Door, panel: Panel, words: &Words, pictures: &mut Pictures) -> DoorView {
    let name = shown(door);
    let mut view = DoorView { server: server_card(door, words, pictures), ..DoorView::default() };
    let renewing = panel == Panel::NewPassword || door.work() == Some(Work::SavingPassword);
    match panel {
        Panel::KeyChanged => {
            view.step = DoorStep::KeyChanged;
            view.heading = say(words, &Sentence::IdentityChanged(name));
            let warning = Callout::new(Sentence::Phrase(Phrase::KeyChangedWhy))
                .titled(Sentence::Phrase(Phrase::KeyChanged))
                .of(design::Status::Warning);
            view.warning = callout(&warning, words);
            view.key_body = said(words.text(Text::KeyChangedBody));
            if let Some(Problem::KeyChanged { trusted, presented }) = door.problem() {
                view.previous = key(Phrase::PreviousFingerprint, trusted, words);
                view.presented = key(Phrase::NewFingerprint, presented, words);
            }
            view.remove = phrase(words, Phrase::RemoveHere);
            view.trust_new = phrase(words, Phrase::TrustNewCertificate);
        }
        Panel::Deleted => {
            view.step = DoorStep::Deleted;
            view.heading = say(words, &Sentence::NoLongerOn(name.clone()));
            if let Some(why) = door.why() {
                view.why = callout(&Callout::new(why.clone()), words);
            }
            view.way_out = say(words, &Sentence::RemoveFromHere(name));
            view.way_out_shown = true;
        }
        _ if renewing => {
            new_password(door, &mut view, words);
            view.way_out = phrase(words, Phrase::SignOutInstead);
            view.way_out_shown = true;
        }
        _ => {
            view.step = DoorStep::SignedOut;
            sign_in(door, &mut view, words);
            if !door.username().is_empty() {
                view.other_account = phrase(words, Phrase::NotYou);
            }
            view.main = if door.step() == Step::Working {
                ActionView { shown: true, label: phrase(words, Phrase::SigningInNow), enabled: false, loading: true }
            } else {
                main(door, Phrase::SignInAction, words)
            };
        }
    }
    view
}

/// The welcome window's side and foot: the Language field, and what became of the debug report.
fn foot(window: &Window, languages: &Rc<VecModel<MenuChoice>>) -> DoorFoot {
    let words = window.words();
    let language_shown = super::said::language_choices(window, languages);
    let (report, line, link) = match (window.report_refused(), window.downloaded()) {
        (true, _) => (ReportLine::Refused, phrase(words, Phrase::ReportNotMade), SharedString::default()),
        (false, Some(file)) => {
            (ReportLine::Downloaded, say(words, &Sentence::ReportDownloaded(file.to_string())), SharedString::default())
        }
        (false, None) => (ReportLine::Ask, phrase(words, Phrase::ReportAsk), phrase(words, Phrase::ReportAskLink)),
    };
    DoorFoot {
        wordmark: phrase(words, Phrase::Wordmark),
        tagline: phrase(words, Phrase::Tagline),
        language: phrase(words, Phrase::LanguageLabel),
        language_shown,
        languages: ModelRc::from(languages.clone()),
        language_open: window.language_menu_open(),
        report,
        said: line,
        link,
    }
}

/// The panel the open server shows, when it is a door's.
fn open_panel(window: &Window) -> Option<(PlaceId, &screens::Door, Panel)> {
    if super::frame::content(window) != crate::ContentShows::DoorPanel {
        return None;
    }
    let place = window.open()?;
    Some((place.id(), place.door()?, place.panel()))
}

/// Sets every door `window` shows; a door not shown keeps nothing.
pub(super) fn show(window: &Window, ui: &AppWindow, room: screens::frame::Room, held: &Held) {
    let words = window.words();
    let global = ui.global::<crate::Door<'_>>();
    let mut doors = held.doors.borrow_mut();
    let mut pictures = held.pictures.borrow_mut();
    match window.welcome_door() {
        Some(adding) => {
            doors.welcome.hold(adding.id(), adding.door());
            let view = steps(adding.door(), false, words, &mut pictures);
            // The side shows beside the steps of adding a server, never while a remembered account opens.
            let side = matches!(
                view.step,
                DoorStep::Add
                    | DoorStep::Trust
                    | DoorStep::Preview
                    | DoorStep::Create
                    | DoorStep::SignIn
                    | DoorStep::Working
            ) && screens::frame::door_side_by_side(room.width);
            super::update(&global.get_side(), side, |now| global.set_side(now));
            super::update(&global.get_welcome(), view, |now| global.set_welcome(now));
            let languages = doors.languages.clone();
            super::update(&global.get_foot(), foot(window, &languages), |now| global.set_foot(now));
        }
        None => doors.welcome.drop_all(),
    }
    match window.add_dialog() {
        Some(adding) => {
            doors.adding.hold(adding.id(), adding.door());
            let view = steps(adding.door(), true, words, &mut pictures);
            super::update(&global.get_adding(), view, |now| global.set_adding(now));
        }
        None => doors.adding.drop_all(),
    }
    match open_panel(window) {
        Some((id, door, shown)) => {
            doors.panel.hold(id, door);
            let view = panel(door, shown, words, &mut pictures);
            super::update(&global.get_panel(), view, |now| global.set_panel(now));
        }
        None => doors.panel.drop_all(),
    }
}

/// `said` as the window's message for the door in `slot`, while that door is shown.
fn door_message(held: &Held, slot: DoorSlot, said: screens::Message) -> Option<WindowMessage> {
    let id = held.doors.borrow_mut().at(slot).id?;
    Some(WindowMessage::At(id, PlaceMessage::Session(SessionMessage::Door(said))))
}

/// What `did` on the door in `slot` is, as the window's message.
fn did(held: &Held, slot: DoorSlot, did: DoorDid) -> Option<WindowMessage> {
    use screens::Message as Said;
    let id = held.doors.borrow_mut().at(slot).id?;
    let said = match did {
        DoorDid::Submit => Said::Submit,
        DoorDid::Back => Said::Back,
        DoorDid::Cancel => Said::Cancel,
        DoorDid::Paste => Said::Paste,
        DoorDid::ToCreate => Said::ToCreate,
        DoorDid::ToSignIn => Said::ToSignIn,
        DoorDid::Trust => Said::Trust,
        DoorDid::StartOver => Said::StartOver,
        DoorDid::Forgot => Said::Forgot,
        DoorDid::OtherAccount => Said::OtherAccount,
        DoorDid::OpenListed => Said::OpenListed,
        DoorDid::Retry => Said::Retry,
        DoorDid::Remove => return Some(WindowMessage::Remove(id)),
        DoorDid::TrustNewKey => return Some(WindowMessage::At(id, PlaceMessage::Session(SessionMessage::TrustNewKey))),
        DoorDid::SignOutInstead => {
            return Some(WindowMessage::At(id, PlaceMessage::Session(SessionMessage::SignOutInstead)));
        }
    };
    Some(WindowMessage::At(id, PlaceMessage::Session(SessionMessage::Door(said))))
}

/// The password field `which` of `slot` changed to `now`: held at once, for a key before the next show, and sent.
fn secret_changed(held: &Held, send: &Send, slot: DoorSlot, which: SecretWhich, now: Secret) {
    let message = match which {
        SecretWhich::Password => screens::Message::Password(now.clone()),
        SecretWhich::Again => screens::Message::Again(now.clone()),
    };
    *held.doors.borrow_mut().at(slot).secret(which) = now;
    if let Some(message) = door_message(held, slot, message) {
        send(message);
    }
}

/// Every door's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<crate::Door<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |slot, done| {
        if let Some(message) = did(&kept, slot, done) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_address_edited(move |slot, text| {
        if let Some(message) = door_message(&kept, slot, screens::Message::Where(text.to_string())) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pasted(move |slot, text| {
        let heard = screens::Heard::Pasted(text.to_string());
        if let Some(message) = door_message(&kept, slot, screens::Message::Reported(heard)) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_username_edited(move |slot, text| {
        if let Some(message) = door_message(&kept, slot, screens::Message::Username(text.to_string())) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_typed(move |slot, which, text| {
        let now = super::secret::typed(kept.doors.borrow_mut().at(slot).secret(which), &text);
        let Some(now) = now else { return false };
        secret_changed(&kept, &sent, slot, which, now);
        true
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_erased(move |slot, which, whole| {
        let now = super::secret::erased(kept.doors.borrow_mut().at(slot).secret(which), whole);
        secret_changed(&kept, &sent, slot, which, now);
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_reveal(move |slot, which| {
        let said = match which {
            SecretWhich::Password => screens::Message::Reveal,
            SecretWhich::Again => screens::Message::RevealAgain,
        };
        if let Some(message) = door_message(&kept, slot, said) {
            sent(message);
        }
    });
    let sent = send.clone();
    global.on_report(move || sent(WindowMessage::Report(ReportMessage::Open)));
    let sent = send.clone();
    global.on_language_toggle(move || sent(LanguageSaid::Toggle.into()));
    let sent = send.clone();
    global.on_language_dismissed(move || sent(LanguageSaid::Close.into()));
    let sent = send.clone();
    global.on_language_chose(move |index| {
        if let Some(message) = super::said::language_chose(index) {
            sent(message);
        }
    });
}
