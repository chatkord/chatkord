//! The forms a server's menu and its settings open over the window: inviting people, making a channel and the set-up
//! a server's owner sees first. Each is drawn from the model's `Asking`, every word the model's.

use crate::bind::Held;
use crate::bind::place_held::rgb;
use crate::bind::said::{phrase, said};
use crate::bind::settings::access::{Lists, Naming, access_card, add_menu};
use crate::bind::settings::shared_picture_row;
use crate::picture::Painted;
use crate::{
    AddFor, AppWindow, AvatarView, FiguredView, InviteDid, InviteForm, InviteFormView, MakeChannelDid, MakeChannelForm,
    MakeChannelFormView, MenuChoice, NoteTone, NoteView, Send, SetUpDid, SetUpForm, SetUpFormView,
};
use choices::PresetOrCustom;
use proto::rules::Kind;
use screens::channel_settings::AccessView;
use screens::picture_row::Message as RowMessage;
use screens::{
    Access, Asking, Days, DialogMessage, InviteMessage, InviteProblem, Inviting, Lobby, Making, MakingMessage, Place,
    SetUp, SetUpMessage, Uses, UsesMessage, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use terms::{CategoryId, RoleId};
use words::{Phrase, Sentence, Words};

/// What the forms keep between shows: their lists' models and what picking each row asks for.
pub(super) struct Models {
    uses: Rc<VecModel<MenuChoice>>,
    days: Rc<VecModel<MenuChoice>>,
    roles: Rc<VecModel<MenuChoice>>,
    role_ids: RefCell<Vec<Option<RoleId>>>,
    kinds: Rc<VecModel<MenuChoice>>,
    categories: Rc<VecModel<MenuChoice>>,
    category_ids: RefCell<Vec<CategoryId>>,
    lists: Lists,
    adding: Cell<Option<Access>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            uses: Rc::new(VecModel::default()),
            days: Rc::new(VecModel::default()),
            roles: Rc::new(VecModel::default()),
            role_ids: RefCell::new(Vec::new()),
            kinds: Rc::new(VecModel::default()),
            categories: Rc::new(VecModel::default()),
            category_ids: RefCell::new(Vec::new()),
            lists: Lists::new(),
            adding: Cell::new(None),
        }
    }
}

const KINDS: [(Phrase, Kind); 2] = [(Phrase::KindText, Kind::Text), (Phrase::KindVoice, Kind::Voice)];

fn problem_note(problem: Option<InviteProblem>, server: &str, words: &Words) -> NoteView {
    let Some(problem) = problem else { return NoteView { tone: NoteTone::None, said: SharedString::default() } };
    let line = match problem {
        InviteProblem::NoteTooLong => words.say(&Sentence::TextTooLong),
        InviteProblem::NoteCharacters => words.phrase(Phrase::PlainTextOnly).into_owned(),
        InviteProblem::TooMany => words.say(&Sentence::TooManyInvites),
        InviteProblem::TooManyTries => words.phrase(Phrase::TooManyTries).into_owned(),
        InviteProblem::RoleNotGivable => words.phrase(Phrase::InviteRoleRefused).into_owned(),
        InviteProblem::NoAnswer => words.say(&Sentence::NoAnswer(server.to_string())),
    };
    NoteView { tone: NoteTone::Refusal, said: said(line) }
}

/// The invite dialog of `place`, open on `inviting`.
pub(super) fn invite(window: &Window, place: &Place, inviting: &Inviting, models: &Models) -> InviteFormView {
    let words = window.words();
    let server = place.server().shown().to_string();
    if let Some(made) = inviting.made() {
        return InviteFormView {
            made: true,
            send_line: phrase(words, Phrase::SendThisLink),
            link_label: phrase(words, Phrase::InviteLinkLabel),
            link: said(made.link().expose()),
            copy: phrase(words, if made.copied() { Phrase::CopiedMark } else { Phrase::Copy }),
            summary: inviting.summary(words, place.role_list()).map(said).unwrap_or_default(),
            manage: phrase(words, Phrase::ManageInvites),
            done: phrase(words, Phrase::Done),
            ..InviteFormView::default()
        };
    }
    let custom = matches!(inviting.uses(), PresetOrCustom::Custom(_));
    crate::bind::rows(
        &models.uses,
        Uses::PRESETS
            .iter()
            .map(|uses| MenuChoice {
                label: said(words.say(&Sentence::People(uses.count()))),
                chosen: matches!(inviting.uses(), PresetOrCustom::Preset(now) if now == uses),
                ..MenuChoice::default()
            })
            .chain(std::iter::once(MenuChoice {
                label: phrase(words, Phrase::Custom),
                chosen: custom,
                ..MenuChoice::default()
            })),
    );
    crate::bind::rows(
        &models.days,
        Days::ALL.iter().map(|days| MenuChoice {
            label: said(words.say(&Sentence::ForDays(days.count()))),
            chosen: *days == inviting.days(),
            ..MenuChoice::default()
        }),
    );
    let at = f32::from(u16::try_from(inviting.uses().slid_to().count()).unwrap_or(u16::MAX));
    let typed = match inviting.uses() {
        PresetOrCustom::Custom(typed) => said(typed),
        PresetOrCustom::Preset(_) => SharedString::default(),
    };
    let role_options = inviting.role_options(place);
    let mut view = InviteFormView {
        uses_label: phrase(words, Phrase::CanBeUsedBy),
        uses_name: phrase(words, Phrase::UsesLabel),
        uses: ModelRc::from(models.uses.clone()),
        custom,
        uses_slider: FiguredView {
            value: at,
            least: f32::from(u16::try_from(Uses::LEAST.count()).unwrap_or(1)),
            most: f32::from(u16::try_from(Uses::MOST.count()).unwrap_or(u16::MAX)),
            figure: said(inviting.uses().slid_to().count().to_string()),
            enabled: true,
            marks: ModelRc::default(),
        },
        uses_typed: typed,
        uses_note: match inviting.uses_refused() {
            Some(_) => NoteView { tone: NoteTone::Refusal, said: said(words.say(&Sentence::UsesOutOfRange)) },
            None => NoteView { tone: NoteTone::None, said: SharedString::default() },
        },
        days_label: phrase(words, Phrase::WorksFor),
        days: ModelRc::from(models.days.clone()),
        note_label: phrase(words, Phrase::NoteLabel),
        note_aside: phrase(words, Phrase::Optional),
        note: said(inviting.note()),
        note_placeholder: phrase(words, Phrase::WhoIsItFor),
        note_invalid: matches!(inviting.problem(), Some(InviteProblem::NoteTooLong | InviteProblem::NoteCharacters)),
        problem: problem_note(inviting.problem(), &server, words),
        cancel: phrase(words, Phrase::Cancel),
        create: phrase(words, Phrase::CreateInviteLink),
        create_enabled: inviting.ready(),
        asking: inviting.asking(),
        roles: ModelRc::from(models.roles.clone()),
        ..InviteFormView::default()
    };
    if let Some(options) = role_options {
        view.has_role = true;
        view.role_label = phrase(words, Phrase::RoleLabel);
        view.role_shown =
            options.iter().find(|option| option.chosen).map(|option| said(option.name)).unwrap_or_default();
        view.role_open = inviting.role_menu_open();
        if let Some(taken) = options.iter().find(|option| option.chosen) {
            view.role_dotted = true;
            view.role_coloured = taken.colour.is_some();
            view.role_colour = taken.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default();
        }
        crate::bind::rows(
            &models.roles,
            options.iter().map(|option| MenuChoice {
                label: said(option.name),
                chosen: option.chosen,
                dotted: true,
                coloured: option.colour.is_some(),
                colour: option.colour.map(|colour| rgb(screens::colour::rgb(colour))).unwrap_or_default(),
                ..MenuChoice::default()
            }),
        );
        *models.role_ids.borrow_mut() = options.iter().map(|option| option.role.clone()).collect();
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
    crate::bind::rows(
        &models.kinds,
        KINDS.map(|(name, kind)| MenuChoice {
            label: phrase(words, name),
            chosen: kind == making.kind(),
            ..MenuChoice::default()
        }),
    );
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
    let avatar = AvatarView {
        name: said(shown),
        letters: said(screens::initials(shown).chars().take(1).collect::<String>()),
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
        Asking::Invite(_) => Some((crate::DialogOpen::Invite, said(words.say(&Sentence::InviteTo(name))))),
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
                InviteDid::Manage => DialogMessage::Invite(InviteMessage::Manage),
                InviteDid::RoleMenu => DialogMessage::Invite(InviteMessage::RoleMenu),
                InviteDid::CloseRoleMenu => DialogMessage::Invite(InviteMessage::CloseRoleMenu),
                InviteDid::Custom => DialogMessage::Invite(InviteMessage::Uses(UsesMessage::Custom)),
            },
        );
    });
    let sent = send.clone();
    invite.on_uses_picked(move |index| {
        let message = match usize::try_from(index).ok() {
            Some(at) => match Uses::PRESETS.get(at) {
                Some(uses) => UsesMessage::Preset(*uses),
                None => UsesMessage::Custom,
            },
            None => return,
        };
        ask(&sent, DialogMessage::Invite(InviteMessage::Uses(message)));
    });
    let sent = send.clone();
    invite.on_uses_slid(move |count| {
        if let Ok(at) = u16::try_from(count) {
            ask(&sent, DialogMessage::Invite(InviteMessage::Uses(UsesMessage::Slid(at))));
        }
    });
    let sent = send.clone();
    invite.on_uses_typed(move |text| {
        ask(&sent, DialogMessage::Invite(InviteMessage::Uses(UsesMessage::Typed(text.to_string()))));
    });
    let sent = send.clone();
    invite.on_days_picked(move |index| {
        let days = usize::try_from(index).ok().and_then(|at| Days::ALL.get(at).copied());
        if let Some(days) = days {
            ask(&sent, DialogMessage::Invite(InviteMessage::Days(days)));
        }
    });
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
    let sent = send.clone();
    make.on_kind_picked(move |index| {
        let kind = usize::try_from(index).ok().and_then(|at| KINDS.get(at)).map(|(_, kind)| *kind);
        if let Some(kind) = kind {
            ask(&sent, DialogMessage::Making(MakingMessage::Kind(kind)));
        }
    });
    let sent = send.clone();
    make.on_name_edited(move |text| ask(&sent, DialogMessage::Named(text.to_string())));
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
            AddFor::None | AddFor::Advanced => return,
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
