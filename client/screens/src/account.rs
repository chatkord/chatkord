//! The person's own pages: Profile, whose display name, pronouns, banner and About me are one draft saved through the
//! window's bar, and whose picture and accent colour are saved at once; and Account, whose password is changed in a
//! dialog that asks the one in force first. Sign out and leave are the window's own confirmations.

use crate::Asked;
use crate::chosen::{self, LengthNote, MatchNote};
use crate::colour::{self, Picker};
use crate::draft::{Draft, Editing, Merge};
use crate::picture_row::{self, PictureRow};
use crate::place::{self, ops};
use crate::tell::FieldSaid;
use crate::window::Edited;
use proto::chatkord_v1::{self as wire, ErrorCode};
use proto::files::{FileId, FileKind};
use proto::rules::{
    Colour, MAX_BIO_CHARS, MAX_DISPLAY_NAME_CHARS, MAX_PRONOUNS_CHARS, TextRefused, lines_shape, text_shape,
};
use terms::{ErrorKind, LinkError, Secret};
use words::{Phrase, Sentence};

/// One of the three fields of a password change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    /// The password in force.
    Current,
    /// The new password.
    New,
    /// The new password typed again.
    Again,
}

impl Field {
    const fn at(self) -> usize {
        match self {
            Field::Current => 0,
            Field::New => 1,
            Field::Again => 2,
        }
    }
}

/// Why a change was refused, said under the field it is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The current password does not match; it is cleared.
    Wrong,
    /// The server refused: too many tries too soon.
    TooManyTries,
    /// The server will not take the new password although the form did.
    NotAccepted,
    /// The server could not be reached, or did not answer.
    NoAnswer,
}

impl Problem {
    /// The field the refusal is about, which says it under its name; none for one about the server.
    pub fn field(&self) -> Option<Field> {
        match self {
            Problem::Wrong | Problem::TooManyTries => Some(Field::Current),
            Problem::NotAccepted | Problem::NoAnswer => None,
        }
    }

    /// The refusal as a line: `server` is the server's name, for the one that names it.
    pub fn said(&self, server: &str) -> FieldSaid {
        FieldSaid::refusal(match self {
            Problem::Wrong => Sentence::Phrase(Phrase::PasswordDoesntMatch),
            Problem::TooManyTries => Sentence::Phrase(Phrase::TooManyTries),
            Problem::NotAccepted => Sentence::Phrase(Phrase::PasswordNotAccepted),
            Problem::NoAnswer => Sentence::NoAnswer(server.to_owned()),
        })
    }
}

/// The line under the new password when it is the one in force.
pub fn same_as_now() -> FieldSaid {
    FieldSaid::refusal(Sentence::Phrase(Phrase::SameAsNow))
}

/// The form: the password in force and the new one, typed twice.
#[derive(Debug)]
pub struct ChangingPassword {
    current: Secret,
    new: Secret,
    again: Secret,
    revealed: [bool; 3],
    asked: Asked<Problem>,
}

impl Default for ChangingPassword {
    fn default() -> Self {
        let empty = || Secret::new(String::new());
        ChangingPassword { current: empty(), new: empty(), again: empty(), revealed: [false; 3], asked: Asked::Idle }
    }
}

impl ChangingPassword {
    /// What is typed in `field`; empty until something is.
    pub fn field(&self, field: Field) -> &Secret {
        match field {
            Field::Current => &self.current,
            Field::New => &self.new,
            Field::Again => &self.again,
        }
    }

    /// Whether `field` shows what is typed instead of dots.
    pub fn revealed(&self, field: Field) -> bool {
        self.revealed[field.at()]
    }

    /// Why the last change was refused; none while asking, and once the current password is typed again.
    pub fn problem(&self) -> Option<Problem> {
        self.asked.refused()
    }

    /// The server is being asked.
    pub fn asking(&self) -> bool {
        self.asked.asking()
    }

    /// The note under the new password; none while it is empty.
    pub fn length_note(&self) -> Option<LengthNote> {
        chosen::length_note(&self.new)
    }

    /// The note under the new password typed again; none while that field is empty.
    pub fn match_note(&self) -> Option<MatchNote> {
        chosen::match_note(&self.new, &self.again)
    }

    /// The new password is the one in force: a change that changes nothing is not asked.
    pub fn same_as_now(&self) -> bool {
        !self.new.is_empty() && self.new == self.current
    }

    /// Nothing is typed in any field, so closing the dialog loses nothing.
    pub fn is_untouched(&self) -> bool {
        self.current.is_empty() && self.new.is_empty() && self.again.is_empty()
    }

    /// Whether Save does something now.
    pub fn ready(&self) -> bool {
        !self.asking() && !self.current.is_empty() && !self.same_as_now() && chosen::ready(&self.new, &self.again)
    }

    fn typed(&mut self, field: Field, typed: Secret) {
        if self.asking() {
            return;
        }
        match field {
            Field::Current => self.current = typed,
            Field::New => self.new = typed,
            Field::Again => self.again = typed,
        }
        if field == Field::Current {
            self.asked.forget();
        }
    }

    /// The server is asked with what was typed, unless it cannot be now.
    fn ask(&mut self) -> Option<(Secret, Secret)> {
        if !self.ready() {
            return None;
        }
        self.asked.ask();
        Some((self.current.clone(), self.new.clone()))
    }

    /// The server's answer; whether the password was saved. A wrong current password is cleared, and the new ones stay.
    fn answered(&mut self, answer: &Result<(), LinkError>) -> bool {
        let Err(refused) = answer else {
            self.asked.answered(None);
            return true;
        };
        let problem = match refused.kind() {
            ErrorKind::Refused(ErrorCode::Unauthenticated) => Problem::Wrong,
            ErrorKind::Refused(ErrorCode::RateLimited) => Problem::TooManyTries,
            ErrorKind::Refused(ErrorCode::InvalidRequest) => Problem::NotAccepted,
            ErrorKind::Refused(_) | ErrorKind::Lasting | ErrorKind::Unreached => Problem::NoAnswer,
        };
        self.asked.answered(Some(problem));
        if problem == Problem::Wrong {
            self.current = Secret::new(String::new());
        }
        false
    }
}

/// What a person does with the password dialog.
#[derive(Clone, Debug)]
pub enum Message {
    /// "Change password": the dialog opens.
    Change,
    /// Cancel on the dialog, its ✕ or Escape.
    Cancel,
    /// A press outside the dialog: it closes only while nothing is typed or asked.
    Outside,
    /// A field's whole text after a key in it.
    Typed(Field, Secret),
    /// The eye beside a field: its text shown, or hidden again.
    Reveal(Field),
    /// Save password, or Enter.
    Save,
}

/// Which of the open server's two account pages is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AccountPage {
    /// The profile: the name others see, the picture and the colour.
    Profile,
    /// The account: its sign-in and its deletion.
    #[default]
    Account,
}

impl AccountPage {
    /// The settings page it is.
    pub fn target(self) -> crate::SettingsTarget {
        match self {
            AccountPage::Profile => crate::SettingsTarget::Profile,
            AccountPage::Account => crate::SettingsTarget::Account,
        }
    }
}

/// What the profile form edits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProfileValues {
    /// The name others see as typed; empty for the username.
    pub display_name: String,
    /// The pronouns as typed; empty for none.
    pub pronouns: String,
    /// About me as typed; empty for none.
    pub bio: String,
    /// The banner; none for none.
    pub banner: Option<FileId>,
}

impl Merge for ProfileValues {
    fn merge(was: &Self, edited: &Self, now: &Self) -> Self {
        let text =
            |was: &String, edited: &String, now: &String| if edited == was { now.clone() } else { edited.clone() };
        ProfileValues {
            display_name: text(&was.display_name, &edited.display_name, &now.display_name),
            pronouns: text(&was.pronouns, &edited.pronouns, &now.pronouns),
            bio: text(&was.bio, &edited.bio, &now.bio),
            banner: if edited.banner == was.banner { now.banner } else { edited.banner },
        }
    }
}

/// Which text field of the profile a problem is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileField {
    /// The display name.
    DisplayName,
    /// The pronouns.
    Pronouns,
    /// About me.
    AboutMe,
}

/// Why the profile cannot be sent, said under the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProfileProblem {
    /// The display name is over its bound in characters.
    DisplayNameTooLong,
    /// The pronouns are over their bound in characters.
    PronounsTooLong,
    /// About me is over its bound in characters.
    AboutMeTooLong,
    /// The field holds a control or text-direction character (a line break, in the one-line fields).
    Characters(ProfileField),
}

/// What a person does in the profile form.
#[derive(Clone, Debug)]
pub enum ProfileMessage {
    /// The display name as typed.
    DisplayName(String),
    /// The pronouns as typed.
    Pronouns(String),
    /// About me as typed.
    Bio(String),
    /// Something done in the banner's row, or the host's answer to its picker or upload.
    Banner(picture_row::Message),
}

/// The account's pages, open.
#[derive(Debug)]
pub struct Account {
    /// Which of the two pages shows.
    page: AccountPage,
    draft: Draft<ProfileValues>,
    /// The row of the picture others see, saved at once.
    avatar: PictureRow,
    /// The row of the banner, held until Save.
    banner: PictureRow,
    /// The colour others see, at a server that keeps one, saved at once.
    colour: Option<Picker>,
    /// The password dialog, while it is open.
    password: Option<ChangingPassword>,
    problem: Option<ProfileProblem>,
}

impl Account {
    /// Opened on the name others see now (`shown`) for the account called `username`, and its colour's picker where
    /// the server keeps one.
    pub(crate) fn new(username: &str, shown: Option<&str>, colour: Option<Picker>) -> Account {
        let values = ProfileValues {
            display_name: chosen_name(username, shown),
            pronouns: String::new(),
            bio: String::new(),
            banner: None,
        };
        Account {
            page: AccountPage::default(),
            draft: Draft::new(values),
            avatar: PictureRow::profile(None),
            banner: PictureRow::of(FileKind::ProfileBanner, None),
            colour,
            password: None,
            problem: None,
        }
    }

    /// Opened before the server has said who this is: no name, no colour.
    pub(crate) fn unknown() -> Account {
        Account::new("", None, None)
    }

    /// The same account opened on `page`.
    pub(crate) fn on(mut self, page: AccountPage) -> Account {
        self.page = page;
        self
    }

    /// Which of the two pages shows.
    pub fn page(&self) -> AccountPage {
        self.page
    }

    /// Shows `page`, leaving what is typed and picked as it is.
    pub(crate) fn show(&mut self, page: AccountPage) {
        self.page = page;
    }

    /// Whether the profile has a change not yet saved, which leaving it would lose.
    pub fn unsaved(&self) -> bool {
        self.page == AccountPage::Profile && self.draft.dirty()
    }

    /// The same page with its picture row holding `held`.
    pub(crate) fn holding(mut self, held: Option<FileId>) -> Account {
        self.avatar = PictureRow::profile(held);
        self
    }

    /// The form: what the server last said and what is edited.
    pub fn draft(&self) -> &Draft<ProfileValues> {
        &self.draft
    }

    /// The display name as typed; empty while it is the username.
    pub fn display_name(&self) -> &str {
        &self.draft.edited().display_name
    }

    /// The pronouns as typed.
    pub fn pronouns(&self) -> &str {
        &self.draft.edited().pronouns
    }

    /// About me as typed.
    pub fn bio(&self) -> &str {
        &self.draft.edited().bio
    }

    /// The profile as the form holds it now, which the card beside it shows before Save.
    pub(crate) fn edited(&self) -> Edited {
        let values = self.draft.edited();
        Edited {
            display_name: values.display_name.clone(),
            pronouns: values.pronouns.clone(),
            bio: values.bio.clone(),
            banner: values.banner,
            accent: self.colour.as_ref().filter(|picker| !picker.is_fallback()).map(Picker::picked),
        }
    }

    /// How many characters About me may still take; negative once it is over.
    pub fn bio_left(&self) -> i64 {
        let used = i64::try_from(self.bio().chars().count()).unwrap_or(i64::MAX);
        i64::try_from(MAX_BIO_CHARS).unwrap_or(i64::MAX).saturating_sub(used)
    }

    /// What is wrong with a field, after a Save that stopped at it; gone once a field is typed in again.
    pub fn problem(&self) -> Option<ProfileProblem> {
        self.problem
    }

    /// The row of the picture others see.
    pub fn picture(&self) -> &PictureRow {
        &self.avatar
    }

    /// The row of the banner.
    pub fn banner(&self) -> &PictureRow {
        &self.banner
    }

    /// What a row asks, as the host or the server is asked for it.
    fn row_ask(&mut self, asked: picture_row::Ask, banner: bool) -> Option<place::Ask> {
        let kind = if banner { FileKind::ProfileBanner } else { FileKind::ProfilePicture };
        match asked {
            picture_row::Ask::Pick => Some(place::Ask::PickPicture),
            picture_row::Ask::Read(bytes) => Some(place::Ask::ReadPicture { bytes, kind }),
            picture_row::Ask::Upload(bytes, crop) => Some(place::Ask::UploadPicture { bytes, kind, crop }),
            picture_row::Ask::Hold(held) if banner => {
                self.draft.edit()?.banner = held;
                None
            }
            picture_row::Ask::Hold(held) => Some(ops::edit_profile_picture(held)),
        }
    }

    /// The host's answer to a picker or an upload: the row waiting on it takes it.
    pub(crate) fn update_picture(&mut self, message: picture_row::Message) -> Option<place::Ask> {
        let banner = self.banner.doing() != picture_row::Doing::Nothing;
        let asked = if banner { self.banner.update(message) } else { self.avatar.update(message) }?;
        self.row_ask(asked, banner)
    }

    /// Something done in the avatar's row.
    pub(crate) fn update_avatar(&mut self, message: picture_row::Message) -> Option<place::Ask> {
        let asked = self.avatar.update(message)?;
        self.row_ask(asked, false)
    }

    /// Something done in the profile form.
    pub(crate) fn update_profile(&mut self, message: ProfileMessage) -> Option<place::Ask> {
        if let ProfileMessage::Banner(message) = message {
            if self.draft.saving() {
                return None;
            }
            let asked = self.banner.update(message)?;
            return self.row_ask(asked, true);
        }
        let values = self.draft.edit()?;
        match message {
            ProfileMessage::DisplayName(typed) => values.display_name = typed,
            ProfileMessage::Pronouns(typed) => values.pronouns = typed,
            ProfileMessage::Bio(typed) => values.bio = typed,
            ProfileMessage::Banner(_) => {}
        }
        self.problem = None;
        None
    }

    /// The server's answer to Save.
    pub(crate) fn saved(&mut self, taken: bool) {
        self.draft.answered(taken);
    }

    /// The server's answer to reading this account's profile: what it holds reaches every field nobody is editing.
    pub(crate) fn profile_read(&mut self, answer: Result<wire::Profile, LinkError>) {
        if let Ok(profile) = answer {
            let banner = profile.banner.as_deref().and_then(|id| FileId::parse(id).ok());
            self.profile_followed(profile.pronouns, profile.bio, banner);
        }
    }

    /// The server said the pronouns, About me or banner changed, here or on another device.
    pub(crate) fn profile_followed(&mut self, pronouns: Option<String>, bio: Option<String>, banner: Option<FileId>) {
        let mut now = self.draft.saved().clone();
        now.pronouns = pronouns.unwrap_or_default();
        now.bio = bio.unwrap_or_default();
        now.banner = banner;
        self.follow_values(now);
    }

    fn follow_values(&mut self, now: ProfileValues) {
        self.draft.follow(now);
        self.banner.follow(self.draft.edited().banner);
    }

    /// The server said the name others see changed, here or on another device: a field nobody is editing follows it.
    pub(crate) fn renamed(&mut self, username: &str, shown: &str) {
        let mut now = self.draft.saved().clone();
        now.display_name = chosen_name(username, Some(shown));
        self.follow_values(now);
    }

    /// The server said the picture changed, here or on another device: a row that is not busy follows it.
    pub(crate) fn pictured(&mut self, picture: Option<FileId>) {
        self.avatar.follow(picture);
    }

    /// The server refused to set what the row held: the row says so and shows `server`'s again.
    pub(crate) fn picture_not_set(&mut self, server: Option<FileId>, failed: LinkError) {
        self.avatar.not_set(server, failed);
    }

    /// The password dialog, while it is open.
    pub fn password(&self) -> Option<&ChangingPassword> {
        self.password.as_ref()
    }

    /// The colour's picker; none at a server that keeps no colour.
    pub fn colour(&self) -> Option<&Picker> {
        self.colour.as_ref()
    }

    /// The colour to save, when the picker keeps a change: none for no colour picked.
    pub(crate) fn update_colour(&mut self, message: colour::Message) -> Option<Option<Colour>> {
        self.colour.as_mut().and_then(|picker| picker.update(message))
    }

    /// What leaving the page saves of the colour: what the open picker holds.
    pub(crate) fn left_colour(&mut self) -> Option<Option<Colour>> {
        self.colour.as_mut().filter(|picker| picker.is_open()).and_then(|picker| picker.update(colour::Message::Done))
    }

    /// The server said the colour changed, here or on another device: a closed picker follows it.
    pub(crate) fn recoloured(&mut self, colour: Option<Colour>) {
        if let Some(picker) = self.colour.as_mut() {
            picker.follow(colour);
        }
    }

    /// The server's answer to saving the colour: a refusal puts the picker back on the colour it had.
    pub(crate) fn colour_answered(&mut self, answer: &Result<(), LinkError>) {
        if let Some(picker) = self.colour.as_mut() {
            picker.answered(answer);
        }
    }

    /// The password to change and the new one, when the dialog asks the server now.
    pub(crate) fn update(&mut self, message: Message) -> Option<(Secret, Secret)> {
        match (message, &mut self.password) {
            (Message::Change, None) => self.password = Some(ChangingPassword::default()),
            (Message::Cancel, Some(form)) if !form.asking() => self.password = None,
            (Message::Outside, Some(form)) if form.is_untouched() && !form.asking() => self.password = None,
            (Message::Typed(field, typed), Some(form)) => form.typed(field, typed),
            (Message::Reveal(field), Some(form)) => form.revealed[field.at()] = !form.revealed[field.at()],
            (Message::Save, Some(form)) => return form.ask(),
            (
                Message::Change
                | Message::Cancel
                | Message::Outside
                | Message::Typed(..)
                | Message::Reveal(_)
                | Message::Save,
                _,
            ) => {}
        }
        None
    }

    /// The server's answer to the change: the dialog closes when it was saved. Whether it was.
    pub(crate) fn answered(&mut self, answer: &Result<(), LinkError>) -> bool {
        let Some(form) = self.password.as_mut() else { return false };
        let saved = form.answered(answer);
        if saved {
            self.password = None;
        }
        saved
    }
}

/// A text field as it is sent: none when it is as saved, else the trimmed text or its clearing.
fn changed(
    typed: &str,
    saved: &str,
    shape: impl Fn(&str) -> Result<&str, TextRefused>,
    problem: impl Fn(TextRefused) -> ProfileProblem,
) -> Result<Option<wire::TextChange>, ProfileProblem> {
    let sent = match shape(typed) {
        Ok(text) => Some(text.to_owned()),
        Err(TextRefused::Empty) => None,
        Err(refused) => return Err(problem(refused)),
    };
    let was = shape(saved).ok().map(str::to_owned);
    Ok((sent != was).then_some(wire::TextChange { text: sent }))
}

fn problem_of(field: ProfileField, refused: TextRefused) -> ProfileProblem {
    match (refused, field) {
        (TextRefused::TooLong, ProfileField::DisplayName) => ProfileProblem::DisplayNameTooLong,
        (TextRefused::TooLong, ProfileField::Pronouns) => ProfileProblem::PronounsTooLong,
        (TextRefused::TooLong, ProfileField::AboutMe) => ProfileProblem::AboutMeTooLong,
        (TextRefused::Empty | TextRefused::ControlCharacter, field) => ProfileProblem::Characters(field),
    }
}

impl Editing for Account {
    fn saving(&self) -> bool {
        self.draft.saving()
    }

    fn unsaved(&self) -> bool {
        self.unsaved()
    }

    fn reset(&mut self) {
        self.draft.reset();
        self.banner.follow(self.draft.edited().banner);
        self.problem = None;
    }

    fn save(&mut self) -> Option<place::Ask> {
        if self.draft.saving() || !self.draft.dirty() {
            return None;
        }
        let (saved, edited) = (self.draft.saved(), self.draft.edited());
        let edit = (|| {
            Ok(wire::EditProfile {
                display_name: changed(
                    &edited.display_name,
                    &saved.display_name,
                    |t| text_shape(t, MAX_DISPLAY_NAME_CHARS),
                    |r| problem_of(ProfileField::DisplayName, r),
                )?,
                pronouns: changed(
                    &edited.pronouns,
                    &saved.pronouns,
                    |t| text_shape(t, MAX_PRONOUNS_CHARS),
                    |r| problem_of(ProfileField::Pronouns, r),
                )?,
                bio: changed(
                    &edited.bio,
                    &saved.bio,
                    |t| lines_shape(t, MAX_BIO_CHARS),
                    |r| problem_of(ProfileField::AboutMe, r),
                )?,
                banner: (edited.banner != saved.banner)
                    .then(|| wire::FileChange { file_id: edited.banner.map(|id| id.to_string()) }),
                ..Default::default()
            })
        })();
        match edit {
            Err(problem) => {
                self.problem = Some(problem);
                None
            }
            Ok(edit) => {
                self.draft.ask()?;
                self.problem = None;
                Some(ops::edit_profile(edit))
            }
        }
    }
}

/// The name a person chose: what the server shows unless that is the username.
fn chosen_name(username: &str, shown: Option<&str>) -> String {
    shown.filter(|shown| *shown != username).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::sends;
    use crate::harness::{ADA, Clock, id, in_call, refused, tell, two_signed_in};
    use crate::place::{self, Panel, PlaceId};
    use crate::settings::Page;
    use crate::window::{Asking, Dialog, DialogMessage, Pick, Window};
    use crate::{Ask, WindowMessage};
    use proto::chatkord_v1::{ErrorCode, StandingChanged};
    use proto::rules::Grant;
    use std::time::Instant;
    use terms::{LinkError, Secret};

    const NOW: &str = "evening games with friends";
    const NEW: &str = "another correct phrase entirely";

    fn secret(text: &str) -> Secret {
        Secret::new(text.to_string())
    }

    fn typed(account: &mut Account, current: &str, new: &str, again: &str) {
        account.update(Message::Change);
        account.update(Message::Typed(Field::Current, secret(current)));
        account.update(Message::Typed(Field::New, secret(new)));
        account.update(Message::Typed(Field::Again, secret(again)));
    }

    #[test]
    fn save_waits_for_the_current_password_a_long_new_one_and_the_same_again() {
        let mut account = Account::unknown();
        assert!(account.password().is_none());
        account.update(Message::Change);
        assert!(!account.password().unwrap().ready());
        account.update(Message::Typed(Field::Current, secret(NOW)));
        account.update(Message::Typed(Field::New, secret("short")));
        account.update(Message::Typed(Field::Again, secret("short")));
        assert!(!account.password().unwrap().ready(), "too short");
        account.update(Message::Typed(Field::New, secret(NEW)));
        assert!(!account.password().unwrap().ready(), "the second differs");
        account.update(Message::Typed(Field::Again, secret(NEW)));
        assert!(account.password().unwrap().ready());
        account.update(Message::Typed(Field::Current, secret("")));
        assert!(!account.password().unwrap().ready(), "the password in force is part of the ask");
    }

    #[test]
    fn a_new_password_that_is_the_one_in_force_is_never_asked() {
        let mut account = Account::unknown();
        typed(&mut account, NEW, NEW, NEW);
        let form = account.password().unwrap();
        assert!(form.same_as_now() && !form.ready());
        assert!(account.update(Message::Save).is_none(), "a change that changes nothing makes no ask");
    }

    #[test]
    fn save_asks_once_and_a_form_being_asked_changes_nothing() {
        let mut account = Account::unknown();
        typed(&mut account, NOW, NEW, NEW);
        let (current, new) = account.update(Message::Save).expect("asked");
        assert_eq!((current.expose(), new.expose()), (NOW, NEW));
        assert!(account.update(Message::Save).is_none(), "asked once");
        account.update(Message::Typed(Field::New, secret("changed under it")));
        account.update(Message::Cancel);
        let form = account.password().expect("not thrown away while asked");
        assert_eq!(form.field(Field::New).expose(), NEW);
        assert!(form.asking());
    }

    #[test]
    fn a_wrong_current_password_is_cleared_and_the_new_ones_stay() {
        let mut account = Account::unknown();
        typed(&mut account, "not it", NEW, NEW);
        account.update(Message::Save);
        assert!(!account.answered(&Err(refused(ErrorCode::Unauthenticated))));
        let form = account.password().unwrap();
        assert_eq!(form.problem(), Some(Problem::Wrong));
        assert!(form.field(Field::Current).is_empty());
        assert_eq!((form.field(Field::New).expose(), form.field(Field::Again).expose()), (NEW, NEW));
        account.update(Message::Typed(Field::Current, secret(NOW)));
        assert_eq!(account.password().unwrap().problem(), None, "typing again takes the note away");
    }

    #[test]
    fn each_refusal_is_said_under_the_form() {
        for (answer, said) in [
            (refused(ErrorCode::RateLimited), Problem::TooManyTries),
            (refused(ErrorCode::InvalidRequest), Problem::NotAccepted),
            (LinkError::Timeout, Problem::NoAnswer),
            (LinkError::Connect, Problem::NoAnswer),
        ] {
            let mut account = Account::unknown();
            typed(&mut account, NOW, NEW, NEW);
            account.update(Message::Save);
            assert!(!account.answered(&Err(answer)));
            let form = account.password().unwrap();
            assert_eq!(form.problem(), Some(said));
            assert_eq!(form.field(Field::Current).expose(), NOW, "only a wrong password is cleared");
            assert!(form.ready(), "and the form can be sent again");
        }
    }

    #[test]
    fn a_saved_password_closes_the_form() {
        let mut account = Account::unknown();
        typed(&mut account, NOW, NEW, NEW);
        account.update(Message::Save);
        assert!(account.answered(&Ok(())));
        assert!(account.password().is_none());
        assert!(!account.answered(&Ok(())), "a late answer finds no form");
    }

    #[test]
    fn each_field_is_shown_or_hidden_on_its_own() {
        let mut account = Account::unknown();
        account.update(Message::Change);
        account.update(Message::Reveal(Field::New));
        let form = account.password().unwrap();
        assert!(form.revealed(Field::New) && !form.revealed(Field::Current) && !form.revealed(Field::Again));
        account.update(Message::Reveal(Field::New));
        assert!(!account.password().unwrap().revealed(Field::New));
    }

    /// The window's first server, signed in, with its account page open.
    fn on_the_account_page(clock: &Clock) -> (Window, PlaceId) {
        let mut window = two_signed_in(clock);
        let owls_id = id(&window, 0);
        tell(
            &mut window,
            clock,
            owls_id,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        (window, owls_id)
    }

    fn account(window: &mut Window, clock: &Clock, id: PlaceId, message: crate::account::Message) -> Vec<Ask> {
        tell(window, clock, id, place::Message::Page(place::PageMessage::Account(message)))
    }

    #[test]
    fn the_account_page_and_the_servers_settings_replace_each_other_and_a_call_goes_on_under_both() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls_id = id(&window, 0);
        in_call(&mut window, &clock, owls_id);
        assert_eq!(window.open().unwrap().panel(), Panel::Call);
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.open().unwrap().panel(), Panel::Account);
        assert!(window.open().unwrap().call().is_some(), "the call is not left by looking at settings");
        tell(&mut window, &clock, owls_id, place::Message::Page(place::PageMessage::CloseAccount));
        assert_eq!(window.open().unwrap().panel(), Panel::Call);
        let owner = StandingChanged {
            place: proto::rules::Place::OWNER.wire(),
            grants: Grant::ALL.map(|word| word.word().to_string()).into(),
        };
        tell(&mut window, &clock, owls_id, place::Message::standing(&owner));
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        tell(&mut window, &clock, owls_id, place::Message::Page(place::PageMessage::Settings(Page::Invites)));
        assert_eq!(window.open().unwrap().panel(), Panel::Settings, "the server's pages open over it");
        assert!(window.open().unwrap().account().is_none());
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.open().unwrap().panel(), Panel::Account);
        assert!(window.open().unwrap().settings().is_none());
    }

    #[test]
    fn a_password_is_changed_with_the_one_in_force_and_said_in_a_toast() {
        use crate::account::{Field, Message as Change};
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = on_the_account_page(&clock);
        let typed = |field, text: &str| Change::Typed(field, Secret::new(text.into()));
        account(&mut window, &clock, owls_id, Change::Change);
        account(&mut window, &clock, owls_id, typed(Field::Current, "evening games with friends"));
        account(&mut window, &clock, owls_id, typed(Field::New, "another correct phrase entirely"));
        assert!(account(&mut window, &clock, owls_id, Change::Save).is_empty(), "not typed twice yet: no ask");
        account(&mut window, &clock, owls_id, typed(Field::Again, "another correct phrase entirely"));
        let todo = account(&mut window, &clock, owls_id, Change::Save);
        assert!(
            matches!(&todo[..], [Ask::At(at, ask)]
            if *at == owls_id
                && sends(
                    ask,
                    wire::ChangePassword {
                        password: "another correct phrase entirely".into(),
                        current: "evening games with friends".into()
                    }
                )),
            "{todo:?}"
        );
        let wrong = LinkError::Refused(ErrorCode::Unauthenticated);
        tell(&mut window, &clock, owls_id, place::Message::Page(place::PageMessage::PasswordChanged(Err(wrong))));
        assert!(
            window.toast().map(|toast| toast.said().in_english()).as_deref().is_none(),
            "a refusal is said under the form"
        );
        assert!(window.open().unwrap().account().unwrap().password().is_some());
        account(&mut window, &clock, owls_id, typed(Field::Current, "evening games with friends"));
        account(&mut window, &clock, owls_id, Change::Save);
        tell(&mut window, &clock, owls_id, place::Message::Page(place::PageMessage::PasswordChanged(Ok(()))));
        assert_eq!(
            window.toast().map(|toast| toast.said().in_english()).as_deref(),
            Some("Password changed. Your other devices are signed out.")
        );
        let page = window.open().unwrap().account().unwrap();
        assert!(page.password().is_none(), "the form closes, the page stays");
    }

    #[test]
    fn a_press_outside_the_password_dialog_closes_it_only_while_nothing_is_typed() {
        let mut account = Account::unknown();
        account.update(Message::Change);
        account.update(Message::Outside);
        assert!(account.password().is_none(), "nothing typed: closed");
        account.update(Message::Change);
        account.update(Message::Typed(Field::New, secret("a")));
        account.update(Message::Outside);
        assert!(account.password().is_some(), "something typed: kept");
        account.update(Message::Cancel);
        assert!(account.password().is_none(), "Cancel always closes");
    }

    const OWL: FileId = FileId::from_bytes([7; FileId::LEN]);
    const ELK: FileId = FileId::from_bytes([8; FileId::LEN]);

    fn profile() -> Account {
        Account::new(ADA, None, None).on(AccountPage::Profile)
    }

    fn typed_text(page: &mut Account, name: &str, pronouns: &str, bio: &str) {
        page.update_profile(ProfileMessage::DisplayName(name.into()));
        page.update_profile(ProfileMessage::Pronouns(pronouns.into()));
        page.update_profile(ProfileMessage::Bio(bio.into()));
    }

    #[test]
    fn the_avatars_row_is_the_accounts_own_and_follows_the_server_while_idle() {
        use crate::picture_row::Message as Pick;
        let mut page = Account::new(ADA, None, None).holding(None);
        assert_eq!((page.picture().kind(), page.banner().kind()), (FileKind::ProfilePicture, FileKind::ProfileBanner));
        assert!(matches!(page.update_avatar(Pick::Choose), Some(place::Ask::PickPicture)));
        let picked = Pick::Picked(picture_row::Picked::File(vec![1]));
        assert!(matches!(
            page.update_picture(picked),
            Some(place::Ask::ReadPicture { kind: FileKind::ProfilePicture, .. })
        ));
        assert!(page.update_picture(Pick::Read(Ok((512, 512)))).is_none());
        let save = Pick::Crop(picture_row::CropMessage::Save);
        assert!(matches!(
            page.update_picture(save),
            Some(place::Ask::UploadPicture { kind: FileKind::ProfilePicture, crop: Some(_), .. })
        ));
        assert!(page.update_picture(Pick::Uploaded(Ok(OWL))).is_some(), "the avatar is saved at once");
        assert!(!page.unsaved());
        page.picture_not_set(None, LinkError::Timeout);
        assert_eq!(page.picture().held(), None);
        page.pictured(Some(OWL));
        assert_eq!(page.picture().held(), Some(OWL));
    }

    #[test]
    fn profile_reads_its_pronouns_bio_and_banner_on_opening() {
        let mut page = profile();
        page.profile_read(Ok(wire::Profile {
            bio: Some("Hello".into()),
            pronouns: Some("she/her".into()),
            banner: Some(ELK.to_string()),
            ..Default::default()
        }));
        assert_eq!((page.pronouns(), page.bio(), page.banner().held()), ("she/her", "Hello", Some(ELK)));
        assert!(!page.unsaved());
    }

    #[test]
    fn a_typed_pronoun_and_about_me_are_one_edit_on_save() {
        let mut page = Account::new(ADA, Some("Countess"), None).on(AccountPage::Profile);
        assert!(page.save().is_none());
        typed_text(&mut page, "Countess", " she/her ", "Hi\nthere ");
        let ask = page.save().expect("asked");
        let edit = wire::EditProfile {
            pronouns: Some(wire::TextChange { text: Some("she/her".into()) }),
            bio: Some(wire::TextChange { text: Some("Hi\nthere".into()) }),
            ..Default::default()
        };
        assert!(sends(&ask, edit), "{ask:?}");
        assert!(page.save().is_none());
        page.saved(true);
        assert!(!page.unsaved());
    }

    #[test]
    fn an_emptied_name_is_cleared_and_a_refused_save_keeps_the_edit() {
        let mut page = Account::new(ADA, Some("Countess"), None).on(AccountPage::Profile);
        typed_text(&mut page, "  ", "", "");
        let ask = page.save().expect("asked");
        let edit = wire::EditProfile { display_name: Some(wire::TextChange { text: None }), ..Default::default() };
        assert!(sends(&ask, edit), "{ask:?}");
        page.saved(false);
        assert!(page.unsaved());
    }

    #[test]
    fn a_banner_is_held_until_save_and_reset_lets_it_go() {
        use crate::picture_row::Message as Pick;
        let mut page = profile();
        assert!(matches!(page.update_profile(ProfileMessage::Banner(Pick::Choose)), Some(place::Ask::PickPicture)));
        let picked = Pick::Picked(picture_row::Picked::File(vec![1]));
        assert!(matches!(
            page.update_picture(picked),
            Some(place::Ask::ReadPicture { kind: FileKind::ProfileBanner, .. })
        ));
        assert!(page.update_picture(Pick::Read(Ok((1360, 480)))).is_none());
        let save = Pick::Crop(picture_row::CropMessage::Save);
        assert!(matches!(
            page.update_picture(save),
            Some(place::Ask::UploadPicture { kind: FileKind::ProfileBanner, crop: Some(_), .. })
        ));
        assert!(page.update_picture(Pick::Uploaded(Ok(ELK))).is_none(), "nothing is sent yet");
        assert!(page.unsaved());
        let ask = page.save().expect("asked");
        let edit = wire::EditProfile {
            banner: Some(wire::FileChange { file_id: Some(ELK.to_string()) }),
            ..Default::default()
        };
        assert!(sends(&ask, edit), "{ask:?}");
        page.saved(false);
        page.reset();
        assert_eq!((page.banner().held(), page.unsaved()), (None, false));
    }

    #[test]
    fn a_change_from_another_device_reaches_a_field_not_being_edited() {
        let mut page = profile();
        page.update_profile(ProfileMessage::Bio("Mine".into()));
        page.profile_followed(Some("they/them".into()), Some("Theirs".into()), Some(ELK));
        assert_eq!((page.pronouns(), page.bio(), page.banner().held()), ("they/them", "Mine", Some(ELK)));
        page.renamed(ADA, "Countess");
        assert_eq!(page.display_name(), "Countess");
    }

    #[test]
    fn about_me_past_320_is_not_sent_and_says_so() {
        let mut page = profile();
        typed_text(&mut page, "", "", &"a".repeat(MAX_BIO_CHARS + 1));
        assert_eq!(page.bio_left(), -1);
        assert!(page.save().is_none() && !page.draft().saving());
        assert_eq!(page.problem(), Some(ProfileProblem::AboutMeTooLong));
        page.update_profile(ProfileMessage::Pronouns("p".repeat(41)));
        page.update_profile(ProfileMessage::Bio(String::new()));
        assert!(page.save().is_none());
        assert_eq!(page.problem(), Some(ProfileProblem::PronounsTooLong));
        page.update_profile(ProfileMessage::Pronouns("a\nb".into()));
        assert!(page.save().is_none());
        assert_eq!(page.problem(), Some(ProfileProblem::Characters(ProfileField::Pronouns)));
    }

    #[test]
    fn a_pronoun_of_41_characters_is_refused_not_cut_and_40_is_taken() {
        let mut page = profile();
        page.update_profile(ProfileMessage::Pronouns("p".repeat(MAX_PRONOUNS_CHARS + 1)));
        assert!(page.save().is_none() && !page.draft().saving());
        assert_eq!(page.problem(), Some(ProfileProblem::PronounsTooLong));
        assert_eq!(page.pronouns().chars().count(), MAX_PRONOUNS_CHARS + 1, "what was typed is not cut");
        page.update_profile(ProfileMessage::Pronouns("p".repeat(MAX_PRONOUNS_CHARS)));
        let ask = page.save().expect("asked");
        let edit = wire::EditProfile {
            pronouns: Some(wire::TextChange { text: Some("p".repeat(MAX_PRONOUNS_CHARS)) }),
            ..Default::default()
        };
        assert!(sends(&ask, edit), "{ask:?}");
        assert_eq!(page.problem(), None);
    }

    #[test]
    fn a_colour_saves_when_its_picker_closes_or_the_page_is_left_and_follows_elsewhere() {
        let blue = Colour::parse("#3D7FD6").expect("blue");
        let swatch = Colour::parse("#A43BF5").expect("a swatch");
        let mut page = Account::new(ADA, None, Some(Picker::new(None, swatch)));
        page.update_colour(colour::Message::Toggle);
        page.update_colour(colour::Message::Typed("#3D7FD6".into()));
        assert_eq!(page.update_colour(colour::Message::Done), Some(Some(blue)));
        page.update_colour(colour::Message::Toggle);
        page.update_colour(colour::Message::Reset);
        assert_eq!(page.left_colour(), Some(None));
        page.recoloured(Some(blue));
        assert_eq!(page.colour().map(Picker::picked), Some(blue));
        assert_eq!(Account::new(ADA, None, None).left_colour(), None);
    }

    #[test]
    fn the_preview_follows_the_draft_and_the_picker_before_save_and_cancel_brings_back_the_saved_one() {
        let blue = Colour::parse("#3D7FD6").expect("blue");
        let swatch = Colour::parse("#A43BF5").expect("a swatch");
        let mut page = Account::new(ADA, Some("Countess"), Some(Picker::new(None, swatch))).on(AccountPage::Profile);
        let saved = page.edited();
        assert_eq!((saved.display_name.as_str(), saved.bio.as_str(), saved.accent), ("Countess", "", None));
        typed_text(&mut page, "Lady", "she/her", "Writes engines");
        page.update_colour(colour::Message::Toggle);
        page.update_colour(colour::Message::Typed("#3D7FD6".into()));
        let edited = page.edited();
        assert_eq!(
            (edited.display_name.as_str(), edited.pronouns.as_str(), edited.bio.as_str(), edited.accent),
            ("Lady", "she/her", "Writes engines", Some(blue)),
            "the edits show before Save"
        );
        assert!(page.unsaved());
        Editing::reset(&mut page);
        let back = page.edited();
        assert_eq!((back.display_name.as_str(), back.pronouns.as_str(), back.bio.as_str()), ("Countess", "", ""));
    }

    #[test]
    fn the_window_draws_the_preview_card_from_the_form_with_the_account_s_own_part() {
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = on_the_account_page(&clock);
        tell(
            &mut window,
            &clock,
            owls_id,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Profile)),
        );
        let page = |message| place::Message::Page(place::PageMessage::Profile(message));
        tell(&mut window, &clock, owls_id, page(ProfileMessage::DisplayName("Lady".into())));
        tell(&mut window, &clock, owls_id, page(ProfileMessage::Bio("Writes engines".into())));
        let card = window.profile_preview().expect("the preview");
        assert!(card.own && card.name == "Lady");
        assert_eq!(card.form, crate::CardForm::Preview);
        assert!(card.roles.is_some() && card.username.is_none(), "the preview keeps the roles and says no username");
        assert_eq!(card.foot, Some(crate::CardFoot::MessageWithheld), "one's own preview offers no message to press");
        assert!(matches!(&card.profile, crate::CardProfile::Shown { bio: Some(bio), .. } if bio == "Writes engines"));
    }

    #[test]
    fn sign_out_and_leave_on_the_account_page_are_the_menus_confirmations() {
        let clock = Clock(Instant::now());
        let (mut window, owls_id) = on_the_account_page(&clock);
        window.update(WindowMessage::Pick(owls_id, Pick::SignOut), clock.at());
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::SignOut)));
        window.update(WindowMessage::Dialog(DialogMessage::Cancel), clock.at());
        window.update(WindowMessage::Pick(owls_id, Pick::Leave), clock.at());
        assert!(matches!(window.dialog().map(Dialog::asking), Some(Asking::Leave(_))));
        window.update(WindowMessage::Dialog(DialogMessage::Cancel), clock.at());
        window.update(WindowMessage::Pick(owls_id, Pick::SignOut), clock.at());
        window.update(WindowMessage::Dialog(DialogMessage::Confirm), clock.at());
        assert_eq!(window.open().unwrap().panel(), Panel::SignedOut, "the page goes with the session");
        assert!(window.open().unwrap().account().is_none());
    }
}
