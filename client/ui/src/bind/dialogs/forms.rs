//! The forms a server's menu and its settings open over the window: inviting people, making a channel and the set-up
//! a server's owner sees first. Each is drawn from the model's `Asking`, every word the model's.

use crate::bind::Held;
use crate::bind::place_held::rgb;
use crate::bind::said::{phrase, said};
use crate::bind::settings::access::{Lists, Naming, access_card, add_menu, walk};
use crate::bind::settings::shared_picture_row;
use crate::picture::Painted;
use crate::{
    AddFor, AppWindow, AvatarView, InviteDid, InviteForm, InviteFormView, InviteShows, MakeChannelDid, MakeChannelForm,
    MakeChannelFormView, MenuChoice, NoteTone, NoteView, Send, SetUpDid, SetUpForm, SetUpFormView,
};
use proto::rules::{Kind, MAX_INVITE_SECONDS, MAX_INVITE_USES};
use screens::channel_settings::AccessView;
use screens::picture_row::Message as RowMessage;
use screens::{
    Access, Asking, DialogMessage, Expiry, InviteMenu, InviteMessage, InviteProblem, InviteStage, Inviting, Lobby,
    Making, MakingMessage, MostUses, Place, SetUp, SetUpMessage, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use terms::{CategoryId, RoleId};
use words::{Phrase, Sentence, Words};

/// What the forms keep between shows: their lists' models and what picking each row asks for.
pub(super) struct Models {
    expiries: Rc<VecModel<MenuChoice>>,
    uses: Rc<VecModel<MenuChoice>>,
    roles: Rc<VecModel<MenuChoice>>,
    role_ids: RefCell<Vec<Option<RoleId>>>,
    kinds: Rc<VecModel<MenuChoice>>,
    kind_ids: RefCell<Vec<Kind>>,
    categories: Rc<VecModel<MenuChoice>>,
    category_ids: RefCell<Vec<CategoryId>>,
    lists: Lists,
    adding: Cell<Option<Access>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            expiries: Rc::new(VecModel::default()),
            uses: Rc::new(VecModel::default()),
            roles: Rc::new(VecModel::default()),
            role_ids: RefCell::new(Vec::new()),
            kinds: Rc::new(VecModel::default()),
            kind_ids: RefCell::new(Vec::new()),
            categories: Rc::new(VecModel::default()),
            category_ids: RefCell::new(Vec::new()),
            lists: Lists::new(),
            adding: Cell::new(None),
        }
    }
}

/// A kind's name in the create dialog's track.
const fn kind_name(kind: Kind) -> Phrase {
    match kind {
        Kind::Text => Phrase::KindText,
        Kind::Voice => Phrase::KindVoice,
        Kind::Link => Phrase::KindLink,
    }
}

/// What the server's refusal or the note's fault says under the field it belongs to; the custom numbers say theirs
/// under themselves.
fn problem_note(problem: Option<InviteProblem>, server: &str, words: &Words) -> NoteView {
    let line = match problem {
        None | Some(InviteProblem::ExpiryOutOfRange | InviteProblem::UsesOutOfRange) => {
            return NoteView { tone: NoteTone::None, said: SharedString::default() };
        }
        Some(InviteProblem::NoteTooLong) => words.say(&Sentence::TextTooLong),
        Some(InviteProblem::NoteCharacters) => words.phrase(Phrase::PlainTextOnly).into_owned(),
        Some(InviteProblem::TooMany) => words.say(&Sentence::TooManyInvites),
        Some(InviteProblem::TooManyTries) => words.phrase(Phrase::TooManyTries).into_owned(),
        Some(InviteProblem::RoleNotGivable) => words.phrase(Phrase::InviteRoleRefused).into_owned(),
        Some(InviteProblem::NoAnswer) => words.say(&Sentence::NoAnswer(server.to_string())),
    };
    NoteView { tone: NoteTone::Refusal, said: said(line) }
}

/// The line under a custom number: its rule, in the danger colour once the number typed breaks it.
fn custom_note(sentence: &Sentence, broken: bool, words: &Words) -> NoteView {
    NoteView { tone: if broken { NoteTone::Refusal } else { NoteTone::Help }, said: said(words.say(sentence)) }
}

fn expiry_phrase(expiry: Expiry) -> Phrase {
    match expiry {
        Expiry::Never => Phrase::Never,
        Expiry::Minutes30 => Phrase::ThirtyMinutes,
        Expiry::Hour1 => Phrase::OneHour,
        Expiry::Hours6 => Phrase::SixHours,
        Expiry::Hours12 => Phrase::TwelveHours,
        Expiry::Day1 => Phrase::OneDay,
        Expiry::Days7 => Phrase::SevenDays,
        Expiry::Custom => Phrase::CustomChoice,
    }
}

fn uses_said(most: MostUses, words: &Words) -> SharedString {
    match most.count() {
        Some(count) => said(words.say(&Sentence::UsesOption(count))),
        None if most == MostUses::NoLimit => phrase(words, Phrase::NoLimit),
        None => phrase(words, Phrase::CustomChoice),
    }
}

/// The invite dialog of `place`, open on `inviting`.
pub(super) fn invite(window: &Window, place: &Place, inviting: &Inviting, models: &Models) -> InviteFormView {
    let words = window.words();
    let server = place.server().shown().to_string();
    if !matches!(inviting.stage(), InviteStage::Settings) {
        let (channel, glyph) = crate::bind::channel_glyph::channel_named(place, inviting.channel()).unwrap_or_default();
        let (link, copied) = match inviting.made() {
            Some(made) => (said(made.link().expose()), inviting.copied(window.now())),
            None => (phrase(words, Phrase::InviteLinkLabel), false),
        };
        return InviteFormView {
            shows: InviteShows::Link,
            to_label: phrase(words, Phrase::RecipientsTakenTo),
            channel: said(channel),
            channel_glyph: glyph,
            send_line: phrase(words, Phrase::SendInviteLink),
            link_label: phrase(words, Phrase::InviteLinkLabel),
            link,
            copy: phrase(words, if copied { Phrase::CopiedShort } else { Phrase::Copy }),
            expiry_line: if inviting.made().is_some() {
                said(words.say(&inviting.expiry_line()))
            } else {
                SharedString::default()
            },
            edit_link: phrase(words, Phrase::EditInviteLink),
            problem: problem_note(inviting.problem(), &server, words),
            ..InviteFormView::default()
        };
    }
    let editing = inviting.editing();
    let problem = inviting.problem();
    crate::bind::rows(
        &models.expiries,
        Expiry::ALL.map(|expiry| MenuChoice {
            label: phrase(words, expiry_phrase(expiry)),
            chosen: expiry == editing.expiry(),
            ..MenuChoice::default()
        }),
    );
    crate::bind::rows(
        &models.uses,
        MostUses::ALL.map(|most| MenuChoice {
            label: uses_said(most, words),
            chosen: most == editing.most(),
            ..MenuChoice::default()
        }),
    );
    let role_options = inviting.role_options(place);
    let mut view = InviteFormView {
        shows: InviteShows::Settings,
        expire_label: phrase(words, Phrase::ExpireAfter),
        expiries: ModelRc::from(models.expiries.clone()),
        expiry_shown: phrase(words, expiry_phrase(editing.expiry())),
        expiry_open: inviting.menu_open(InviteMenu::Expiry),
        expiry_custom: editing.expiry() == Expiry::Custom,
        seconds_label: phrase(words, Phrase::CustomExpiration),
        seconds: said(editing.custom_seconds()),
        seconds_note: custom_note(
            &Sentence::CustomExpirationNote(MAX_INVITE_SECONDS),
            problem == Some(InviteProblem::ExpiryOutOfRange),
            words,
        ),
        uses_label: phrase(words, Phrase::MaxUses),
        uses: ModelRc::from(models.uses.clone()),
        uses_shown: uses_said(editing.most(), words),
        uses_open: inviting.menu_open(InviteMenu::Uses),
        uses_custom: editing.most() == MostUses::Custom,
        most_label: phrase(words, Phrase::CustomMaxUses),
        most: said(editing.custom_uses()),
        most_note: custom_note(
            &Sentence::CustomMaxUsesNote(MAX_INVITE_USES),
            problem == Some(InviteProblem::UsesOutOfRange),
            words,
        ),
        note_label: phrase(words, Phrase::NoteLabel),
        note: said(editing.note_typed()),
        note_placeholder: phrase(words, Phrase::WhoIsItFor),
        note_invalid: matches!(problem, Some(InviteProblem::NoteTooLong | InviteProblem::NoteCharacters)),
        note_problem: problem_note(problem, &server, words),
        cancel: phrase(words, Phrase::Cancel),
        create: phrase(words, Phrase::CreateNewLink),
        create_enabled: inviting.ready(),
        asking: inviting.asking(),
        roles: ModelRc::from(models.roles.clone()),
        ..InviteFormView::default()
    };
    if let Some(options) = role_options {
        view.has_role = true;
        view.role_label = phrase(words, Phrase::RoleLabel);
        let name = |role: Option<&screens::GivenRole<'_>>| {
            role.map_or_else(|| phrase(words, Phrase::RoleNone), |role| said(role.name))
        };
        let colour = |role: &screens::GivenRole<'_>| {
            role.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default()
        };
        let taken = options.iter().find(|option| option.chosen).and_then(|option| option.role.as_ref());
        view.role_shown = name(taken);
        view.role_open = inviting.menu_open(InviteMenu::Role);
        if let Some(taken) = taken {
            view.role_dotted = true;
            view.role_coloured = taken.colour.is_some();
            view.role_colour = colour(taken);
        }
        crate::bind::rows(
            &models.roles,
            options.iter().map(|option| MenuChoice {
                label: name(option.role.as_ref()),
                chosen: option.chosen,
                dotted: option.role.is_some(),
                coloured: option.role.as_ref().is_some_and(|role| role.colour.is_some()),
                colour: option.role.as_ref().map(colour).unwrap_or_default(),
                ..MenuChoice::default()
            }),
        );
        *models.role_ids.borrow_mut() = options.iter().map(screens::RoleOption::id).collect();
    }
    view
}

fn making_access(place: &Place, making: &Making, access: Access) -> Option<AccessView> {
    place.making_access(making, access)
}

/// The make-a-channel dialog of `place`, open on `making`.
pub(super) fn make_channel(
    window: &Window,
    place: &Place,
    making: &Making,
    models: &Models,
    held: &Held,
) -> MakeChannelFormView {
    let words = window.words();
    let server = place.server().shown().to_string();
    let kinds = making.kinds();
    crate::bind::rows(
        &models.kinds,
        kinds.iter().map(|kind| MenuChoice {
            label: phrase(words, kind_name(*kind)),
            chosen: *kind == making.kind(),
            ..MenuChoice::default()
        }),
    );
    *models.kind_ids.borrow_mut() = kinds;
    let problem = making.problem();
    let categories = match place.lobby() {
        Some(Lobby::Ready(listed)) => listed.categories.as_slice(),
        Some(Lobby::Loading | Lobby::Failed(_)) | None => &[],
    };
    crate::bind::rows(
        &models.categories,
        categories.iter().map(|category| MenuChoice {
            label: said(&category.name),
            chosen: category.id == *making.category(),
            ..MenuChoice::default()
        }),
    );
    *models.category_ids.borrow_mut() = categories.iter().map(|category| category.id.clone()).collect();
    let mut view = MakeChannelFormView {
        kind_label: phrase(words, Phrase::ChannelKind),
        kind_name: phrase(words, Phrase::KindOfChannel),
        kinds: ModelRc::from(models.kinds.clone()),
        name_label: phrase(words, Phrase::ChannelNameLabel),
        name: said(making.name()),
        name_placeholder: phrase(words, making.placeholder()),
        name_invalid: matches!(problem, Some(screens::ChannelProblem::TooLong | screens::ChannelProblem::Characters)),
        name_note: match problem {
            Some(problem) => NoteView { tone: NoteTone::Refusal, said: said(words.say(&problem.said(&server))) },
            None => match screens::folded_name(making.kind(), making.name(), place.served()) {
                Some(folded) => NoteView { tone: NoteTone::Help, said: said(words.say(&folded)) },
                None => NoteView { tone: NoteTone::None, said: SharedString::default() },
            },
        },
        has_url: making.kind() == Kind::Link,
        url_label: phrase(words, Phrase::UrlLabel),
        url: said(making.url()),
        url_placeholder: phrase(words, Phrase::UrlExample),
        url_invalid: making.url_problem().is_some(),
        url_note: match making.url_problem() {
            Some(problem) => NoteView { tone: NoteTone::Refusal, said: said(words.say(&problem.said(&server))) },
            None => NoteView { tone: NoteTone::None, said: SharedString::default() },
        },
        category_label: phrase(words, Phrase::CategoryLabel),
        category_shown: categories
            .iter()
            .find(|category| category.id == *making.category())
            .map(|category| said(&category.name))
            .unwrap_or_default(),
        categories: ModelRc::from(models.categories.clone()),
        category_open: making.category_menu_open(),
        cancel: phrase(words, Phrase::Cancel),
        create: phrase(words, Phrase::CreateChannel),
        create_enabled: making.ready(),
        asking: making.asking(),
        menu: models.lists.closed(words),
        ..MakeChannelFormView::default()
    };
    let sight = making_access(place, making, Access::Private);
    let writing = making_access(place, making, Access::ReadOnly);
    if sight.is_none() && writing.is_none() {
        return view;
    }
    let naming = Naming::of(place, words, held);
    view.has_access = true;
    let mut listed = [Vec::new(), Vec::new()];
    let mut open = None;
    if let Some(access) = &sight {
        let (card, whom) = access_card(access, &naming, &models.lists.sight);
        view.sight_card = card;
        listed[0] = whom;
        if let Some(menu) = &access.adding {
            open = Some((menu, AddFor::Sight, Access::Private));
        }
    }
    if let Some(access) = &writing {
        let (card, whom) = access_card(access, &naming, &models.lists.writing);
        view.has_writing = true;
        view.writing_card = card;
        listed[1] = whom;
        if let Some(menu) = &access.adding {
            open = Some((menu, AddFor::Writing, Access::ReadOnly));
        }
    }
    *models.lists.listed.borrow_mut() = listed;
    models.adding.set(open.as_ref().map(|(_, _, access)| *access));
    if let Some((menu, which, _)) = open {
        view.adding = which;
        view.menu = add_menu(menu, Phrase::AddRoleOrMember, making.query(), &naming, &models.lists);
    }
    view
}

/// The set-up dialog of `place`, open on `first`.
pub(super) fn set_up(window: &Window, place: &Place, first: &SetUp, held: &Held) -> SetUpFormView {
    let words = window.words();
    let name = place.server().shown();
    let picked = screens::colour::rgb(first.colour().picked());
    let shown = if first.typed().trim().is_empty() { name } else { first.typed() };
    let busy = first.picture().doing() != screens::picture_row::Doing::Nothing;
    let slot = first.picture().held().map(|picture| {
        held.pictures.borrow_mut().slot(&Painted::Picture { picture, radius: design::RAIL_RADIUS, faint: busy })
    });
    let (glyph, letters, letters_share) = crate::bind::place_held::standing(screens::Stand::server(shown));
    let avatar = AvatarView {
        name: said(shown),
        letters,
        letters_share,
        glyph,
        fill: rgb(picked),
        ink: rgb(design::readable_on(picked)),
        square: true,
        faint: 1.0,
        pictured: slot.is_some(),
        picture: slot.unwrap_or_default(),
    };
    SetUpFormView {
        body: phrase(words, Phrase::SetUpBody),
        picture: shared_picture_row(first.picture(), avatar, words),
        name_label: phrase(words, Phrase::ServerName),
        name: said(first.typed()),
        name_placeholder: said(name),
        colour: crate::bind::settings::shared_colour_picker(
            phrase(words, Phrase::ColourLabel),
            SharedString::default(),
            first.colour(),
            words,
        ),
        skip: phrase(words, Phrase::SkipForNow),
        save: phrase(words, Phrase::Save),
        save_enabled: first.ready(),
    }
}

/// The dialog's open form, as its title and which it is; none for any other.
pub(super) fn open(window: &Window, words: &Words) -> Option<(crate::DialogOpen, SharedString)> {
    let dialog = window.dialog()?;
    let place = window.places().iter().find(|place| place.id() == dialog.place())?;
    let name = place.server().shown().to_string();
    match dialog.asking() {
        Asking::Invite(inviting) => {
            let title = match inviting.stage() {
                InviteStage::Settings => phrase(words, Phrase::InviteLinkSettings),
                InviteStage::Making | InviteStage::Link(_) | InviteStage::Refused(_) => {
                    said(words.say(&Sentence::InviteFriendsTo(name)))
                }
            };
            Some((crate::DialogOpen::Invite, title))
        }
        Asking::MakeChannel(_) => Some((crate::DialogOpen::MakeChannel, phrase(words, Phrase::CreateChannelTitle))),
        Asking::SetUp(_) => Some((crate::DialogOpen::SetUp, said(words.say(&Sentence::SetUp(name))))),
        _ => None,
    }
}

/// Sets the form open over `window`, on its own global.
pub(super) fn show(window: &Window, ui: &AppWindow, models: &Models, held: &Held) {
    let Some(dialog) = window.dialog() else { return };
    let Some(place) = window.places().iter().find(|place| place.id() == dialog.place()) else { return };
    match dialog.asking() {
        Asking::Invite(inviting) => {
            let global = ui.global::<InviteForm<'_>>();
            crate::bind::update(&global.get_view(), invite(window, place, inviting, models), |now| {
                global.set_view(now)
            });
        }
        Asking::MakeChannel(making) => {
            let global = ui.global::<MakeChannelForm<'_>>();
            let now = make_channel(window, place, making, models, held);
            crate::bind::update(&global.get_view(), now, |now| global.set_view(now));
        }
        Asking::SetUp(first) => {
            let global = ui.global::<SetUpForm<'_>>();
            crate::bind::update(&global.get_view(), set_up(window, place, first, held), |now| global.set_view(now));
        }
        _ => {}
    }
}

fn ask(send: &Send, message: DialogMessage) {
    send(WindowMessage::Dialog(message));
}

/// The forms' callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let invite = ui.global::<InviteForm<'_>>();
    let sent = send.clone();
    invite.on_did(move |did| {
        ask(
            &sent,
            match did {
                InviteDid::Confirm => DialogMessage::Confirm,
                InviteDid::Cancel => DialogMessage::Cancel,
                InviteDid::CopyLink => DialogMessage::Invite(InviteMessage::CopyLink),
                InviteDid::Edit => DialogMessage::Invite(InviteMessage::Edit),
                InviteDid::Back => DialogMessage::Invite(InviteMessage::Back),
                InviteDid::ExpiryMenu => DialogMessage::Invite(InviteMessage::Menu(InviteMenu::Expiry)),
                InviteDid::UsesMenu => DialogMessage::Invite(InviteMessage::Menu(InviteMenu::Uses)),
                InviteDid::RoleMenu => DialogMessage::Invite(InviteMessage::Menu(InviteMenu::Role)),
                InviteDid::CloseMenu => DialogMessage::Invite(InviteMessage::CloseMenu),
            },
        );
    });
    let sent = send.clone();
    invite.on_expiry_picked(move |index| {
        let expiry = usize::try_from(index).ok().and_then(|at| Expiry::ALL.get(at).copied());
        if let Some(expiry) = expiry {
            ask(&sent, DialogMessage::Invite(InviteMessage::Expiry(expiry)));
        }
    });
    let sent = send.clone();
    invite.on_uses_picked(move |index| {
        let most = usize::try_from(index).ok().and_then(|at| MostUses::ALL.get(at).copied());
        if let Some(most) = most {
            ask(&sent, DialogMessage::Invite(InviteMessage::MostUses(most)));
        }
    });
    let sent = send.clone();
    invite.on_seconds_typed(move |text| {
        ask(&sent, DialogMessage::Invite(InviteMessage::CustomSeconds(text.to_string())));
    });
    let sent = send.clone();
    invite.on_most_typed(move |text| ask(&sent, DialogMessage::Invite(InviteMessage::CustomUses(text.to_string()))));
    let (sent, kept) = (send.clone(), held.clone());
    invite.on_role_chose(move |index| {
        let role =
            usize::try_from(index).ok().and_then(|at| kept.dialogs.borrow().forms.role_ids.borrow().get(at).cloned());
        if let Some(role) = role {
            ask(&sent, DialogMessage::Invite(InviteMessage::Role(role)));
        }
    });
    let sent = send.clone();
    invite.on_note_edited(move |text| ask(&sent, DialogMessage::Invite(InviteMessage::Note(text.to_string()))));

    let make = ui.global::<MakeChannelForm<'_>>();
    let sent = send.clone();
    make.on_did(move |did| {
        ask(
            &sent,
            match did {
                MakeChannelDid::Confirm => DialogMessage::Confirm,
                MakeChannelDid::Cancel => DialogMessage::Cancel,
                MakeChannelDid::CategoryMenu => DialogMessage::Making(MakingMessage::CategoryMenu),
                MakeChannelDid::CloseCategoryMenu => DialogMessage::Making(MakingMessage::CloseCategoryMenu),
                MakeChannelDid::SightSwitch => DialogMessage::Making(MakingMessage::Switch(Access::Private)),
                MakeChannelDid::WritingSwitch => DialogMessage::Making(MakingMessage::Switch(Access::ReadOnly)),
            },
        );
    });
    let (sent, kept) = (send.clone(), held.clone());
    make.on_kind_picked(move |index| {
        let kind =
            usize::try_from(index).ok().and_then(|at| kept.dialogs.borrow().forms.kind_ids.borrow().get(at).copied());
        if let Some(kind) = kind {
            ask(&sent, DialogMessage::Making(MakingMessage::Kind(kind)));
        }
    });
    let sent = send.clone();
    make.on_name_edited(move |text| ask(&sent, DialogMessage::Named(text.to_string())));
    let sent = send.clone();
    make.on_url_edited(move |text| ask(&sent, DialogMessage::Making(MakingMessage::Url(text.to_string()))));
    let (sent, kept) = (send.clone(), held.clone());
    make.on_category_chose(move |index| {
        let id = usize::try_from(index)
            .ok()
            .and_then(|at| kept.dialogs.borrow().forms.category_ids.borrow().get(at).cloned());
        if let Some(id) = id {
            ask(&sent, DialogMessage::Making(MakingMessage::Category(id)));
        }
    });
    let sent = send.clone();
    make.on_add_toggled(move |target| {
        let access = match target {
            AddFor::Sight => Access::Private,
            AddFor::Writing => Access::ReadOnly,
            AddFor::None => return,
        };
        ask(&sent, DialogMessage::Making(MakingMessage::Adding(access)));
    });
    let (sent, kept) = (send.clone(), held.clone());
    make.on_add_dismissed(move || {
        if let Some(access) = kept.dialogs.borrow().forms.adding.get() {
            ask(&sent, DialogMessage::Making(MakingMessage::Adding(access)));
        }
    });
    let sent = send.clone();
    make.on_add_searched(move |text| ask(&sent, DialogMessage::Making(MakingMessage::Query(text.to_string()))));
    let (sent, kept) = (send.clone(), held.clone());
    make.on_add_picked(move |role, index| {
        let forms = &kept.dialogs.borrow().forms;
        let (whom, access) = (forms.lists.offer(role, index), forms.adding.get());
        if let (Some(whom), Some(access)) = (whom, access) {
            ask(&sent, DialogMessage::Making(MakingMessage::Allow(access, whom)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    make.on_add_keyed(move |key| {
        let forms = &kept.dialogs.borrow().forms;
        match walk(key) {
            Some(key) => ask(&sent, DialogMessage::Making(MakingMessage::Move(key, forms.lists.rows()))),
            None => {
                if let (Some(whom), Some(access)) = (forms.lists.active(), forms.adding.get()) {
                    ask(&sent, DialogMessage::Making(MakingMessage::Allow(access, whom)));
                }
            }
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    make.on_removed(move |writing, index| {
        let access = if writing { Access::ReadOnly } else { Access::Private };
        let whom = kept.dialogs.borrow().forms.lists.row(writing, index);
        if let Some(whom) = whom {
            ask(&sent, DialogMessage::Making(MakingMessage::Remove(access, whom)));
        }
    });

    let set_up = ui.global::<SetUpForm<'_>>();
    let sent = send.clone();
    set_up.on_did(move |did| {
        ask(
            &sent,
            match did {
                SetUpDid::Confirm => DialogMessage::Confirm,
                SetUpDid::Skip => DialogMessage::Cancel,
                SetUpDid::PictureChoose => DialogMessage::SetUp(SetUpMessage::Picture(RowMessage::Choose)),
                SetUpDid::PictureRemove => DialogMessage::SetUp(SetUpMessage::Picture(RowMessage::Remove)),
            },
        );
    });
    let sent = send.clone();
    set_up.on_name_edited(move |text| ask(&sent, DialogMessage::SetUp(SetUpMessage::Name(text.to_string()))));
    let sent = send.clone();
    set_up.on_colour(move |act, x, y, text| {
        let message = crate::bind::settings::shared_pick(act, x, y, &text);
        ask(&sent, DialogMessage::SetUp(SetUpMessage::Colour(message)));
    });
}
