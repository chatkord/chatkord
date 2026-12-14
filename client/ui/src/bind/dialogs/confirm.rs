//! The confirmations a server's menu and its settings open over the window, each as its title and a [`ConfirmView`]:
//! what it asks, what it adds, the fields it holds and its two buttons, every word the model's.

use crate::{ActionView, ConfirmMark, ConfirmView, FieldView, QuoteLook, RunStyle, RunView, SecretView};
use screens::{Asking, BanAsk, ChannelProblem, FolderSettingsView, Page, Proof, Refused, RoleProblem, Window};
use slint::{ModelRc, SharedString, VecModel};
use words::{Phrase, Run, Sentence, Style, Text, Words};

/// The password the open confirmation asks, if it asks one.
pub(super) fn proof(window: &Window) -> Option<&Proof> {
    match window.dialog()?.asking() {
        Asking::Leave(leaving) => Some(leaving.proof()),
        Asking::Transfer(transferring) => Some(transferring.proof()),
        Asking::Ban(banning) => Some(banning.proof()),
        _ => None,
    }
}

/// What the words say of the server the confirmation is about.
struct Said<'a> {
    words: &'a Words,
    server: String,
}

impl Said<'_> {
    fn phrase(&self, phrase: Phrase) -> String {
        self.words.phrase(phrase).into_owned()
    }

    fn say(&self, sentence: &Sentence) -> String {
        self.words.say(sentence)
    }

    /// `sentence` as the runs a confirmation draws.
    fn runs(&self, sentence: &Sentence) -> ModelRc<RunView> {
        let runs: Vec<RunView> = self
            .words
            .runs(sentence)
            .into_iter()
            .map(|Run { style, text }| RunView {
                text: text.into(),
                style: match style {
                    Style::Plain => RunStyle::Plain,
                    Style::Strong => RunStyle::Strong,
                    Style::Danger => RunStyle::Danger,
                },
            })
            .collect();
        ModelRc::new(VecModel::from(runs))
    }

    fn no_answer(&self) -> String {
        self.say(&Sentence::NoAnswer(self.server.clone()))
    }

    /// Why the server refused a password-proved ask: `not_allowed` where the dialog has its own words for it.
    fn refusal(&self, refused: Refused, not_allowed: Option<Sentence>) -> String {
        match refused {
            Refused::WrongPassword => self.phrase(Phrase::PasswordDoesntMatch),
            Refused::TooManyTries => self.phrase(Phrase::TooManyTries),
            Refused::NotAllowed => not_allowed.map_or_else(|| self.no_answer(), |said| self.say(&said)),
            Refused::NoAnswer => self.no_answer(),
        }
    }

    fn role(&self, role: &str, problem: RoleProblem) -> String {
        match problem {
            RoleProblem::Empty => self.phrase(Phrase::RoleNameRequired),
            RoleProblem::TooLong => self.say(&Sentence::TextTooLong),
            RoleProblem::Characters => self.phrase(Phrase::PlainTextOnly),
            RoleProblem::Full => self.say(&Sentence::TooManyRoles),
            RoleProblem::NotAllowed => self.say(&Sentence::CantChangeRole(role.to_string())),
            RoleProblem::TooManyTries => self.phrase(Phrase::TooManyTries),
            RoleProblem::NoAnswer => self.no_answer(),
        }
    }

    fn password(&self, proof: &Proof) -> SecretView {
        let invalid = proof.refused() == Some(Refused::WrongPassword);
        let value = proof.password();
        crate::bind::secret::view(
            self.words,
            Phrase::PasswordLabel,
            SharedString::default(),
            value,
            proof.revealed(),
            invalid,
        )
    }
}

/// A confirmation with only its main button's words and what it does.
fn plain(keep: Option<String>, label: String, enabled: bool, loading: bool, danger: bool) -> ConfirmView {
    ConfirmView {
        keep: keep.unwrap_or_default().into(),
        main: ActionView { shown: true, label: label.into(), enabled, loading },
        danger,
        ..ConfirmView::default()
    }
}

/// A folder's settings: its name, its colour, Delete folder at the foot's start, Cancel and Save.
fn folder(open: &FolderSettingsView<'_>, words: &Words) -> (SharedString, ConfirmView) {
    let phrase = |phrase| SharedString::from(words.phrase(phrase).as_ref());
    let colour = crate::bind::settings::shared_colour_picker(
        phrase(Phrase::FolderColour),
        SharedString::default(),
        open.colour,
        words,
    );
    let name = FieldView {
        label: phrase(Phrase::FolderName),
        text: open.name.into(),
        placeholder: open.placeholder.as_str().into(),
        ..FieldView::default()
    };
    let view = ConfirmView {
        has_name: true,
        name,
        has_colour: true,
        colour,
        remove: phrase(Phrase::DeleteFolder),
        ..plain(
            Some(words.phrase(Phrase::Cancel).into_owned()),
            words.phrase(Phrase::Save).into_owned(),
            true,
            false,
            false,
        )
    };
    (phrase(Phrase::FolderSettings), view)
}

/// The title and view of the confirmation open over `window`, none while there is none or the one open is a form.
pub(super) fn view(window: &Window) -> Option<(SharedString, ConfirmView)> {
    if let Some(open) = window.folder_settings() {
        return Some(folder(&open, window.words()));
    }
    let dialog = window.dialog()?;
    let place = window.places().iter().find(|place| place.id() == dialog.place())?;
    let words = window.words();
    let said = Said { words, server: place.server().shown().to_string() };
    let name = said.server.clone();
    let cancel = || Some(said.phrase(Phrase::Cancel));
    let call = |sentence: fn(String) -> Sentence| dialog.call().map(|channel| said.say(&sentence(channel.to_string())));
    let (title, view) = match dialog.asking() {
        Asking::SignOut => (
            Sentence::Phrase(Phrase::SignOutTitle),
            ConfirmView {
                body: said.phrase(Phrase::SignOutBody).into(),
                ..plain(Some(said.phrase(Phrase::StaySignedIn)), said.phrase(Phrase::SignOutAction), true, false, false)
            },
        ),
        Asking::Quit => (
            Sentence::Phrase(Phrase::QuitTitle),
            ConfirmView {
                note: call(Sentence::QuitLeavesCall).unwrap_or_default().into(),
                ..plain(cancel(), said.phrase(Phrase::QuitAction), true, false, false)
            },
        ),
        Asking::Remove => (
            Sentence::RemoveTitle(name.clone()),
            ConfirmView {
                body: words.text(Text::RemoveBody).as_ref().into(),
                note: call(Sentence::AlsoLeavesCall).unwrap_or_default().into(),
                ..plain(cancel(), said.say(&Sentence::RemoveAction(name.clone())), true, false, true)
            },
        ),
        Asking::OwnerLeaves => (
            Sentence::YouOwn(name.clone()),
            ConfirmView {
                body: said.phrase(Phrase::OwnerLeaveBody).into(),
                ..plain(
                    cancel(),
                    said.phrase(Phrase::ChooseNewOwner),
                    place.pages().contains(&Page::Members),
                    false,
                    false,
                )
            },
        ),
        Asking::Leave(leaving) => {
            let proof = leaving.proof();
            (
                Sentence::LeaveTitle(name.clone()),
                ConfirmView {
                    body: said.say(&Sentence::LeaveBody(name.clone())).into(),
                    note: call(Sentence::AlsoLeavesCall).unwrap_or_default().into(),
                    choice: said.phrase(Phrase::AlsoDeleteMyMessages).into(),
                    choice_note: said.phrase(Phrase::ShownAsDeletedForEveryone).into(),
                    choice_on: leaving.delete_messages(),
                    has_password: true,
                    password: said.password(proof),
                    problem: proof.refused().map(|refused| said.refusal(refused, None)).unwrap_or_default().into(),
                    ..plain(cancel(), said.say(&Sentence::Leave(name.clone())), proof.offered(), proof.asking(), true)
                },
            )
        }
        Asking::Transfer(transferring) => {
            let (who, proof) = (transferring.name().to_string(), transferring.proof());
            let left = transferring.seconds_left(window.now());
            let action = if left == 0 {
                said.phrase(Phrase::TransferOwnership)
            } else {
                said.say(&Sentence::TransferOwnershipCounting(left))
            };
            (
                Sentence::Phrase(Phrase::TransferServerOwnership),
                ConfirmView {
                    body: said.say(&Sentence::TransferOwnershipBody(who.clone())).into(),
                    runs: said.runs(&Sentence::TransferOwnershipBody(who)),
                    warn: true,
                    has_password: true,
                    password: said.password(proof),
                    problem: proof.refused().map(|refused| said.refusal(refused, None)).unwrap_or_default().into(),
                    ..plain(cancel(), action, proof.offered() && left == 0, proof.asking(), true)
                },
            )
        }
        Asking::Ban(banning) => {
            let who = banning.name().to_string();
            let proof = banning.proof();
            let (title, body, action, not_allowed, danger) = match banning.ask() {
                BanAsk::Ban => (
                    Sentence::BanTitle(who.clone()),
                    Sentence::BanBody { name: who.clone(), server: name.clone() },
                    Sentence::BanMember(who.clone()),
                    Sentence::CantBan(who),
                    true,
                ),
                BanAsk::Unban => (
                    Sentence::Phrase(Phrase::RevokeBan),
                    Sentence::RevokeBanBody(who.clone()),
                    Sentence::Phrase(Phrase::RevokeBan),
                    Sentence::CantUnban(who),
                    true,
                ),
            };
            let problem = proof.refused().map(|refused| said.refusal(refused, Some(not_allowed)));
            (
                title,
                ConfirmView {
                    body: said.say(&body).into(),
                    has_password: true,
                    password: said.password(proof),
                    problem: problem.unwrap_or_default().into(),
                    ..plain(cancel(), said.say(&action), proof.offered(), proof.asking(), danger)
                },
            )
        }
        Asking::Kick(kicking) => {
            let who = kicking.name().to_string();
            let problem = kicking.refused().map(|refused| match refused {
                Refused::NotAllowed => said.say(&Sentence::CantKick(who.clone())),
                Refused::TooManyTries => said.phrase(Phrase::TooManyTries),
                Refused::WrongPassword | Refused::NoAnswer => said.no_answer(),
            });
            (
                Sentence::KickTitle(who.clone()),
                ConfirmView {
                    body: said.say(&Sentence::KickBody(who.clone())).into(),
                    problem: problem.unwrap_or_default().into(),
                    ..plain(cancel(), said.say(&Sentence::KickMember(who)), !kicking.asking(), kicking.asking(), true)
                },
            )
        }
        Asking::DeleteRole(deleting) => {
            let role = deleting.name().to_string();
            (
                Sentence::Phrase(Phrase::DeleteRole),
                ConfirmView {
                    body: said.say(&Sentence::DeleteRoleBody(role.clone())).into(),
                    problem: deleting.problem().map(|problem| said.role(&role, problem)).unwrap_or_default().into(),
                    ..plain(cancel(), said.phrase(Phrase::DeleteRole), !deleting.asking(), deleting.asking(), true)
                },
            )
        }
        Asking::DeleteChannel(deleting) => (
            deleting.title(),
            ConfirmView {
                body: said.say(&deleting.body()).into(),
                problem: deleting.problem().map(|problem| said.say(&problem.said(&name))).unwrap_or_default().into(),
                ..plain(cancel(), said.say(&deleting.action()), !deleting.asking(), deleting.asking(), true)
            },
        ),
        Asking::DeleteCategory(deleting) => (
            deleting.title(),
            ConfirmView {
                body: said.say(&deleting.body()).into(),
                problem: deleting.problem().map(|problem| said.say(&problem.said(&name))).unwrap_or_default().into(),
                ..plain(cancel(), said.phrase(Phrase::Delete), !deleting.asking(), deleting.asking(), true)
            },
        ),
        Asking::DeleteEmoji(deleting) => {
            let emoji = deleting.name().to_string();
            (
                Sentence::DeleteEmojiTitle(emoji.clone()),
                ConfirmView {
                    body: said.say(&Sentence::DeleteEmojiBody(emoji)).into(),
                    ..plain(cancel(), said.phrase(Phrase::DeleteEmojiAction), true, false, true)
                },
            )
        }
        Asking::DeleteMessage(deleting) => {
            let author = deleting.author().map_or_else(|| said.phrase(Phrase::FormerMember), str::to_owned);
            (
                Sentence::DeleteMessageTitle(author),
                ConfirmView {
                    quote: deleting
                        .line()
                        .map(|line| said.say(&Sentence::DeleteMessageLine(line.to_owned())))
                        .unwrap_or_default()
                        .into(),
                    body: said.phrase(Phrase::DeleteMessageNote).into(),
                    ..plain(cancel(), said.phrase(Phrase::Delete), true, false, true)
                },
            )
        }
        Asking::Link(opening) => (
            Sentence::Phrase(Phrase::ExternalLinkWarning),
            ConfirmView {
                mark: ConfirmMark::Warning,
                lead: said.phrase(Phrase::LeavingChatkord).into(),
                body: said.phrase(Phrase::ExternalLinksDangerous).into(),
                quote_label: said.phrase(Phrase::DestinationUrl).into(),
                quote: opening.address().into(),
                quote_look: QuoteLook::Address,
                leaves: true,
                ..plain(cancel(), said.phrase(Phrase::VisitSite), true, false, false)
            },
        ),
        Asking::Name(naming) => {
            let problem = naming.problem();
            (
                naming.title(),
                ConfirmView {
                    has_name: true,
                    name: FieldView {
                        label: said.phrase(Phrase::ChannelNameLabel).into(),
                        text: naming.name().into(),
                        placeholder: said.say(&naming.placeholder()).into(),
                        invalid: matches!(problem, Some(ChannelProblem::TooLong | ChannelProblem::Characters)),
                    },
                    problem: problem.map(|problem| said.say(&problem.said(&name))).unwrap_or_default().into(),
                    ..plain(cancel(), said.phrase(naming.action()), naming.ready(), naming.asking(), false)
                },
            )
        }
        Asking::Duplicate(duplicating) => {
            let problem = duplicating.problem();
            (
                Sentence::Phrase(duplicating.title()),
                ConfirmView {
                    has_name: true,
                    name: FieldView {
                        label: said.phrase(duplicating.label()).into(),
                        text: duplicating.name().into(),
                        placeholder: said.phrase(duplicating.placeholder()).into(),
                        invalid: matches!(problem, Some(ChannelProblem::TooLong | ChannelProblem::Characters)),
                    },
                    foot: said.say(&duplicating.note()).into(),
                    problem: problem.map(|problem| said.say(&problem.said(&name))).unwrap_or_default().into(),
                    ..plain(
                        cancel(),
                        said.phrase(duplicating.action()),
                        duplicating.ready(),
                        duplicating.asking(),
                        false,
                    )
                },
            )
        }
        Asking::Favourite(naming) => {
            let problem = naming.problem();
            (
                Sentence::Phrase(naming.title()),
                ConfirmView {
                    has_name: true,
                    name: FieldView {
                        label: said.phrase(naming.label()).into(),
                        text: naming.name().into(),
                        placeholder: said.say(&naming.placeholder()).into(),
                        invalid: problem.is_some(),
                    },
                    problem: problem.map(|problem| said.say(&problem.said(&name))).unwrap_or_default().into(),
                    ..plain(cancel(), said.phrase(naming.action()), naming.ready(), false, false)
                },
            )
        }
        Asking::Reset(resetting) => {
            let who = resetting.name().to_string();
            if let Some(temporary) = resetting.temporary() {
                (
                    Sentence::TemporaryFor(who.clone()),
                    ConfirmView {
                        body: said.say(&Sentence::HandOver(who)).into(),
                        quote: temporary.expose().into(),
                        copy: said.phrase(if resetting.copied() { Phrase::CopiedMark } else { Phrase::Copy }).into(),
                        ..plain(None, said.phrase(Phrase::Done), true, false, false)
                    },
                )
            } else {
                let problem = resetting.refused().map(|refused| match refused {
                    Refused::NotAllowed => said.say(&Sentence::CantReset(who.clone())),
                    Refused::TooManyTries => said.phrase(Phrase::TooManyTries),
                    Refused::WrongPassword | Refused::NoAnswer => said.no_answer(),
                });
                (
                    Sentence::ResetTitle(who.clone()),
                    ConfirmView {
                        body: said.say(&Sentence::ResetBody(who)).into(),
                        problem: problem.unwrap_or_default().into(),
                        ..plain(
                            cancel(),
                            said.phrase(Phrase::ResetPasswordAction),
                            !resetting.asking(),
                            resetting.asking(),
                            false,
                        )
                    },
                )
            }
        }
        // The forms have their own dialogs (`forms`).
        Asking::Invite(_)
        | Asking::MakeChannel(_)
        | Asking::SetUp(_)
        | Asking::Attachment(_)
        | Asking::Profile(_)
        | Asking::CustomStatus(_)
        | Asking::Topic(_)
        | Asking::AddFavourites(_) => return None,
    };
    Some((said.say(&title).into(), view))
}
