//! What opens over the window beside what opened it: a server's menu, a channel's or category's, a message's, a
//! person's popover and an app's About. The model holds which is open; where it hangs is the opener's.

use super::Held;
use super::person_card;
use super::place_held::{Colouring, face, palette, person_avatar, phrase, said, shown_name};
use crate::{
    AppAboutView, AppWindow, CustomRowKind, HomeEntryView, HomeMenuView, MenuOrigin, MenuSpot, Menus, NoteSheetView,
    PersonMenuView, PersonView, RoleMemberView, RoleView, Send, SheetGlyph, SheetItemView, SheetSubView, SheetView,
    StatusMark, StatusRowView,
};
use proto::status::Choice;
use screens::{
    CardForm, Clicked, ConversationFrom, ConversationPick, CustomRow, DiscussionMessage, EntryIcon, FavouriteOn,
    FavouritePick, FolderPick, HomePick, ListGlyph, ListKey, ListPick, MenuFrom, MenuOf, Moderation, NoteSheetMessage,
    Owner, Pane, PersonCardPick, PersonFrom, PersonMenuPick, Pick, PickFor, PickerMessage, PlaceId, PlaceMessage,
    RowPick, SettingsRow, Slot, StatusFor, StatusMessage, TalkMessage, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::ConversationId;
use words::Phrase;

/// What an item of the open menu does.
#[derive(Clone, Debug)]
enum Does {
    /// A server's item.
    Server(PlaceId, Pick),
    /// A channel's or category's item.
    List(PlaceId, ListKey, ListPick),
    /// A settings row's item.
    Row(PlaceId, SettingsRow, RowPick),
    /// A conversation's item.
    Conversation(PlaceId, ConversationId, ConversationPick),
    /// A Favourites menu's item.
    Favourite(FavouritePick),
    /// An entry of a header's More options.
    More(PlaceId, Pane, Slot),
    /// A message's item, in a pane.
    Message(PlaceId, Pane, DiscussionMessage),
    /// A message's item that is the place's, not the discussion's.
    Talk(PlaceId, TalkMessage),
}

/// What closes what is open.
#[derive(Clone, Copy, Debug)]
enum Closes {
    /// The window's menu, popover or About.
    Window,
    /// The window's role card.
    Role,
    /// A message's menu in a pane.
    Message(PlaceId, Pane),
    /// Nothing is open.
    Nothing,
}

/// What the menus hold that Slint may not.
pub(super) struct Kept {
    /// What each item of the sheet does.
    items: Vec<Does>,
    /// What closes what is open.
    closes: Closes,
    /// The sheet's items.
    sheet: Rc<VecModel<SheetItemView>>,
    /// The items of the sheet's open submenu.
    sub: Rc<VecModel<SheetSubView>>,
    /// Where the sheet's Down and Up go from each of its places.
    down: Rc<VecModel<i32>>,
    up: Rc<VecModel<i32>>,
    /// The server the popover's person is at, where a link in their bio opens.
    person: Option<PlaceId>,
    /// The member menu's person, and what each of its items does, in the order its arrows walk them.
    menu: Option<(PlaceId, terms::MemberId)>,
    picks: Vec<PersonMenuPick>,
    /// What the card's lists are kept in.
    card: person_card::Models,
    /// The role card's server and who it lists, in its order.
    role: Option<(PlaceId, Vec<terms::MemberId>)>,
    /// The people the role card lists.
    role_members: Rc<VecModel<RoleMemberView>>,
    /// The administrator's mute and take out.
    admin: Option<screens::AdminPart>,
    /// The status rows' choices.
    choices: Vec<Choice>,
    /// The durations of the status being chosen.
    durations: Vec<StatusFor>,
    /// The status rows the popover lists.
    status: Rc<VecModel<StatusRowView>>,
    /// The durations the popover lists.
    duration_rows: Rc<VecModel<SharedString>>,
    /// What each entry of Home's menu, or of a folder's in its place, does, and the entries it lists.
    home: Vec<RailPick>,
    home_rows: Rc<VecModel<HomeEntryView>>,
}

impl Kept {
    /// Nothing open.
    pub(super) fn new() -> Kept {
        Kept {
            items: Vec::new(),
            closes: Closes::Nothing,
            sheet: Rc::new(VecModel::default()),
            sub: Rc::new(VecModel::default()),
            down: Rc::new(VecModel::default()),
            up: Rc::new(VecModel::default()),
            person: None,
            menu: None,
            picks: Vec::new(),
            card: person_card::Models::new(),
            role: None,
            role_members: Rc::new(VecModel::default()),
            admin: None,
            choices: Vec::new(),
            durations: Vec::new(),
            status: Rc::new(VecModel::default()),
            duration_rows: Rc::new(VecModel::default()),
            home: Vec::new(),
            home_rows: Rc::new(VecModel::default()),
        }
    }
}

/// The glyph at the end of a popout's item.
fn entry_glyph(icon: EntryIcon) -> SheetGlyph {
    match icon {
        EntryIcon::Invite => SheetGlyph::UserPlus,
        EntryIcon::Settings => SheetGlyph::Gear,
        EntryIcon::CreateChannel => SheetGlyph::PlusCircle,
        EntryIcon::CreateCategory => SheetGlyph::FolderPlus,
        EntryIcon::Notifications => SheetGlyph::Notifications,
        EntryIcon::Leave => SheetGlyph::SignOut,
    }
}

/// An item of a sheet with nothing but its words.
fn item(label: SharedString) -> SheetItemView {
    SheetItemView {
        label,
        opens: false,
        chosen: false,
        danger: false,
        boxed: false,
        rule_before: false,
        place: 0,
        glyph: SheetGlyph::None,
        sub: ModelRc::default(),
        hint: SharedString::default(),
        disabled: false,
    }
}

/// `items` numbered by their order, where each item is one place.
fn numbered(items: Vec<SheetItemView>) -> Vec<SheetItemView> {
    items
        .into_iter()
        .enumerate()
        .map(|(at, item)| SheetItemView { place: i32::try_from(at).unwrap_or(i32::MAX), ..item })
        .collect()
}

/// The sheet of actions open now.
struct Sheet {
    /// Whether one is open.
    open: bool,
    /// Its name.
    title: SharedString,
    /// Its items.
    items: Vec<SheetItemView>,
    /// The items of its open submenu, and the item it hangs from.
    sub: Vec<SheetSubView>,
    sub_from: Option<usize>,
    /// What each does.
    does: Vec<Does>,
    /// What closes it.
    closes: Closes,
    /// It is the mobile form, a sheet from the window's foot.
    mobile: bool,
    /// It is a server header's popout: wider and roomier.
    popout: bool,
}

impl Sheet {
    /// No sheet.
    fn none() -> Sheet {
        Sheet {
            open: false,
            title: SharedString::default(),
            items: Vec::new(),
            sub: Vec::new(),
            sub_from: None,
            does: Vec::new(),
            closes: Closes::Nothing,
            mobile: false,
            popout: false,
        }
    }
}

/// The glyph at the end of a More options entry: the button's own mark, filled.
fn tool_glyph(slot: Slot) -> SheetGlyph {
    match slot {
        Slot::Threads => SheetGlyph::Threads,
        Slot::Pins => SheetGlyph::Pins,
        Slot::Bell => SheetGlyph::Bell,
        Slot::Members => SheetGlyph::Members,
        Slot::Star => SheetGlyph::Star,
    }
}

/// An item of a submenu as the sheet draws it, at `place` among the sheet's items: one for every menu's submenu.
fn sub_view<P>(words: &words::Words, under: &screens::SubItem<P>, place: usize) -> SheetSubView {
    SheetSubView {
        label: said(words.say(&under.said)),
        note: under.note.map(|note| phrase(words, note)).unwrap_or_default(),
        chosen: under.chosen.unwrap_or(false),
        place: i32::try_from(place).unwrap_or(i32::MAX),
    }
}

/// The sheet of actions open now.
fn sheet(window: &Window) -> Sheet {
    let words = window.words();
    if let Some((menu, entries)) = window.menu() {
        let title = window
            .places()
            .iter()
            .find(|place| place.id() == menu.place)
            .map(|place| said(place.server().shown()))
            .unwrap_or_default();
        let sub_menu = window.menu_sub();
        let (mut items, mut sub, mut sub_from, mut does) = (Vec::new(), Vec::new(), None, Vec::new());
        for (at, entry) in entries.iter().enumerate() {
            items.push(SheetItemView {
                danger: entry.danger,
                rule_before: entry.rule_before,
                opens: entry.opens,
                boxed: entry.checked.is_some(),
                glyph: entry.icon.map_or(SheetGlyph::None, entry_glyph),
                chosen: entry.checked == Some(true),
                hint: entry.hint.as_ref().map(|hint| said(words.say(hint))).unwrap_or_default(),
                place: i32::try_from(does.len()).unwrap_or(i32::MAX),
                ..item(said(words.say(&entry.said)))
            });
            does.push(Does::Server(menu.place, entry.pick));
            if let Some(open) = sub_menu.as_ref().filter(|open| open.from == at) {
                sub_from = Some(at);
                for under in &open.items {
                    sub.push(sub_view(words, under, does.len()));
                    does.push(Does::Server(menu.place, under.pick));
                }
            }
        }
        return Sheet {
            open: true,
            title,
            items,
            sub,
            sub_from,
            does,
            closes: Closes::Window,
            mobile: false,
            popout: menu.from == MenuFrom::Popout,
        };
    }
    if let Some(open) = window.more_menu() {
        let (place, pane) = (open.menu.place, open.menu.pane);
        let (items, does): (Vec<_>, Vec<_>) = open
            .items
            .iter()
            .map(|listed| {
                let shown = SheetItemView { glyph: tool_glyph(listed.slot), ..item(phrase(words, listed.said)) };
                (shown, Does::More(place, pane, listed.slot))
            })
            .unzip();
        return Sheet {
            open: true,
            title: phrase(words, open.title),
            items: numbered(items),
            sub: Vec::new(),
            sub_from: None,
            does,
            closes: Closes::Window,
            mobile: false,
            popout: false,
        };
    }
    if let Some(open) = window.favourites_menu() {
        let (mut items, mut sub, mut sub_from, mut does) = (Vec::new(), Vec::new(), None, Vec::new());
        for (at, listed) in open.items.iter().enumerate() {
            items.push(SheetItemView {
                danger: listed.danger,
                rule_before: listed.rule_before,
                opens: listed.opens,
                boxed: listed.checked.is_some(),
                glyph: listed.icon.map_or(SheetGlyph::None, entry_glyph),
                chosen: listed.checked == Some(true),
                place: i32::try_from(does.len()).unwrap_or(i32::MAX),
                ..item(said(words.say(&listed.said)))
            });
            does.push(Does::Favourite(listed.pick.clone()));
            if let Some(under) = open.sub.as_ref().filter(|under| under.from == at) {
                sub_from = Some(at);
                for listed in &under.items {
                    sub.push(sub_view(words, listed, does.len()));
                    does.push(Does::Favourite(listed.pick.clone()));
                }
            }
        }
        return Sheet {
            open: true,
            title: said(&open.title),
            items,
            sub,
            sub_from,
            does,
            closes: Closes::Window,
            mobile: window.mobile(),
            popout: open.menu.on == FavouriteOn::Header,
        };
    }
    if let Some(open) = window.list_menu() {
        let (place, key) = (open.menu.place, open.menu.key.clone());
        let (mut items, mut sub, mut sub_from, mut does) = (Vec::new(), Vec::new(), None, Vec::new());
        for (at, listed) in open.items.iter().enumerate() {
            items.push(SheetItemView {
                danger: listed.danger,
                rule_before: listed.rule_before,
                opens: listed.opens,
                glyph: match listed.glyph {
                    Some(ListGlyph::CaretDown) => SheetGlyph::CaretDown,
                    Some(ListGlyph::CaretIn) => SheetGlyph::CaretIn,
                    None => SheetGlyph::None,
                },
                disabled: listed.disabled,
                hint: listed.hint.as_ref().map(|hint| said(words.say(hint))).unwrap_or_default(),
                place: i32::try_from(does.len()).unwrap_or(i32::MAX),
                ..item(phrase(words, listed.said))
            });
            does.push(Does::List(place, key.clone(), listed.pick));
            if let Some(open_sub) = open.sub.as_ref().filter(|sub| sub.from == at) {
                sub_from = Some(at);
                for under in &open_sub.items {
                    sub.push(sub_view(words, under, does.len()));
                    does.push(Does::List(place, key.clone(), under.pick));
                }
            }
        }
        return Sheet {
            open: true,
            title: said(&open.title),
            items,
            sub,
            sub_from,
            does,
            closes: Closes::Window,
            mobile: window.mobile(),
            popout: false,
        };
    }
    if let Some(open) = window.conversation_menu() {
        let (place, conversation) = (open.menu.place, open.menu.conversation.clone());
        let (items, does): (Vec<_>, Vec<_>) = open
            .items
            .iter()
            .map(|listed| {
                let shown = SheetItemView {
                    danger: listed.danger,
                    rule_before: listed.rule_before,
                    ..item(phrase(words, listed.said))
                };
                (shown, Does::Conversation(place, conversation.clone(), listed.pick))
            })
            .unzip();
        return Sheet {
            open: true,
            title: said(&open.title),
            items: numbered(items),
            sub: Vec::new(),
            sub_from: None,
            does,
            closes: Closes::Window,
            mobile: window.mobile(),
            popout: false,
        };
    }
    if let Some(open) = window.row_menu() {
        let (place, row) = (open.menu.place, open.menu.row.clone());
        let (items, does): (Vec<_>, Vec<_>) = open
            .items
            .iter()
            .map(|listed| {
                let shown = SheetItemView { danger: listed.danger, ..item(phrase(words, listed.said)) };
                (shown, Does::Row(place, row.clone(), listed.pick))
            })
            .unzip();
        return Sheet {
            open: true,
            title: said(&open.title),
            items: numbered(items),
            sub: Vec::new(),
            sub_from: None,
            does,
            closes: Closes::Window,
            mobile: false,
            popout: false,
        };
    }
    let Some(place) = window.open() else { return Sheet::none() };
    for pane in [Pane::Content, Pane::CallChat, Pane::Thread] {
        let Some(open) = place.in_pane(pane) else { continue };
        let Some(menu) = open.menu.as_ref() else { continue };
        let Some(message) = open.timeline().and_then(|timeline| timeline.get(menu.message())) else { continue };
        if let MenuOf::Picture(id, file) = menu {
            let Some(picture) = message.attachments.iter().find(|held| held.file == *file) else { continue };
            let edit = DiscussionMessage::EditAlt { message: id.clone(), file: *file };
            return Sheet {
                open: true,
                title: said(picture.name.as_str()),
                items: numbered(vec![item(phrase(words, Phrase::EditAltText))]),
                sub: Vec::new(),
                sub_from: None,
                does: vec![Does::Message(place.id(), pane, edit)],
                closes: Closes::Message(place.id(), pane),
                mobile: window.mobile(),
                popout: false,
            };
        }
        let id = &message.id;
        let (mut items, mut does) = (Vec::new(), Vec::new());
        let mut add = |shown: SheetItemView, what: Does| {
            items.push(shown);
            does.push(what);
        };
        let at = |message: DiscussionMessage| Does::Message(place.id(), pane, message);
        if place.may_send(pane) {
            add(item(phrase(words, Phrase::Reply)), at(DiscussionMessage::Reply(id.clone())));
        }
        if place.offers_threads()
            && pane == Pane::Content
            && place.may_send(pane)
            && matches!(open.owner, Owner::Channel(_))
            && !message.deleted()
        {
            add(
                item(phrase(words, Phrase::ReplyInThread)),
                Does::Talk(place.id(), TalkMessage::StartThread(id.clone())),
            );
        }
        if place.may_react(pane) {
            let picker = DiscussionMessage::Picker(PickerMessage::Open(PickFor::Message(id.clone())));
            add(item(phrase(words, Phrase::React)), at(picker));
        }
        add(item(phrase(words, Phrase::CopyText)), at(DiscussionMessage::Copy(id.clone())));
        if place.may_edit(pane, message) {
            let shown = SheetItemView { rule_before: true, ..item(phrase(words, Phrase::Edit)) };
            add(shown, at(DiscussionMessage::Edit(id.clone())));
        }
        if place.may_pin(pane, message) {
            let (said_as, what) = match message.pinned_at {
                Some(_) => (Phrase::UnpinMessage, DiscussionMessage::Unpin(id.clone())),
                None => (Phrase::PinMessage, DiscussionMessage::Pin(id.clone())),
            };
            add(SheetItemView { rule_before: true, ..item(phrase(words, said_as)) }, at(what));
        }
        if place.may_delete(pane, message) {
            let shown = SheetItemView { rule_before: true, danger: true, ..item(phrase(words, Phrase::Delete)) };
            add(shown, at(DiscussionMessage::Delete(id.clone())));
        }
        let title = said(shown_name(&place.author(open, &message.author), words));
        return Sheet {
            open: true,
            title,
            items: numbered(items),
            sub: Vec::new(),
            sub_from: None,
            does,
            closes: Closes::Message(place.id(), pane),
            mobile: false,
            popout: false,
        };
    }
    Sheet::none()
}

/// The popover of the person open now.
fn person(window: &Window, held: &Held, kept: &mut Kept) -> PersonView {
    let words = window.words();
    let Some(card) = window.person() else {
        kept.person = None;
        kept.admin = None;
        kept.choices.clear();
        kept.durations.clear();
        super::rows(&kept.status, std::iter::empty());
        super::rows(&kept.duration_rows, std::iter::empty());
        return PersonView::default();
    };
    let Some(place) = window.places().iter().find(|place| place.id() == card.open.place) else {
        return PersonView::default();
    };
    let mut shown = person_card::view(window, place, held, &card, "card", &kept.card);
    shown.custom_row = match &card.custom_row {
        Some(CustomRow::Set(_)) => CustomRowKind::Set,
        Some(CustomRow::Offer) => CustomRowKind::Offer,
        None => CustomRowKind::None,
    };
    shown.custom_offer = phrase(words, Phrase::SetCustomStatus);
    let (mut choices, mut durations) = (Vec::new(), Vec::new());
    let mut has_status = false;
    let mut rows = Vec::new();
    let mut length = Vec::new();
    let mut picking = 0;
    let mut now = (SharedString::default(), StatusMark::Online);
    if let Some(menu) = card.status.as_ref() {
        has_status = true;
        for (place, row) in menu.rows.iter().enumerate() {
            choices.push(row.choice);
            let mark = row.word.dot().map_or(StatusMark::Online, super::place_held::mark);
            if row.chosen {
                now = (phrase(words, row.word.phrase()), mark);
            }
            rows.push(StatusRowView {
                label: phrase(words, row.word.phrase()),
                dot: row.word.dot().is_some(),
                mark,
                chosen: row.chosen,
                until: row.until.as_ref().map(|until| said(words.say(until))).unwrap_or_default(),
                note: row.note.map(|note| phrase(words, note)).unwrap_or_default(),
                opens: row.opens,
                picking: row.picking,
            });
            if row.picking {
                picking = i32::try_from(place).unwrap_or(i32::MAX);
                for duration in &menu.durations {
                    durations.push(*duration);
                    length.push(phrase(words, duration.phrase()));
                }
            }
        }
    }
    super::rows(&kept.status, rows);
    super::rows(&kept.duration_rows, length);
    kept.person = Some(card.open.place);
    kept.admin = card.admin;
    kept.choices = choices;
    kept.durations = durations;
    PersonView {
        open: true,
        sheet: card.form == CardForm::Sheet,
        card: shown,
        has_status,
        status_now: now.0,
        status_mark: now.1,
        status: ModelRc::from(kept.status.clone()),
        durations: ModelRc::from(kept.duration_rows.clone()),
        picking,
        admin_mute: card
            .admin
            .map(|admin| match admin.mute {
                Moderation::Mute(false) => phrase(words, Phrase::UndoServerMute),
                Moderation::Mute(true) | Moderation::Deafen(_) | Moderation::TakeOut => {
                    phrase(words, Phrase::ServerMute)
                }
            })
            .unwrap_or_default(),
        admin_deafen: card
            .admin
            .and_then(|admin| admin.deafen)
            .map(|deafen| match deafen {
                Moderation::Deafen(false) => phrase(words, Phrase::UndoServerDeafen),
                Moderation::Deafen(true) | Moderation::Mute(_) | Moderation::TakeOut => {
                    phrase(words, Phrase::ServerDeafen)
                }
            })
            .unwrap_or_default(),
        admin_take: card.admin.map(|_| phrase(words, Phrase::TakeOutOfVoice)).unwrap_or_default(),
        as_admin: card.admin.map(|_| phrase(words, Phrase::AsAnAdmin)).unwrap_or_default(),
        more_label: phrase(words, Phrase::MoreActionsProfile),
        sheet_title: phrase(words, Phrase::SetStatus),
        status_heading: phrase(words, Phrase::OnlineStatus),
        custom_heading: phrase(words, Phrase::CustomStatus),
        clear_custom: phrase(words, Phrase::ClearCustomStatus),
        can_clear: matches!(card.custom_row, Some(CustomRow::Set(_))),
    }
}

/// The menu of the member open now: their profile, how loud this device plays them while heard, and their id.
fn person_menu(window: &Window, kept: &mut Kept) -> PersonMenuView {
    let words = window.words();
    let Some(menu) = window.person_menu() else {
        kept.menu = None;
        kept.picks.clear();
        return PersonMenuView::default();
    };
    kept.menu = Some((menu.open.place, menu.open.user_id.clone()));
    kept.picks = match menu.volume {
        Some(_) => vec![PersonMenuPick::Profile, PersonMenuPick::MuteForMe, PersonMenuPick::CopyUserId],
        None => vec![PersonMenuPick::Profile, PersonMenuPick::CopyUserId],
    };
    let percent = menu.volume.map_or(0, |volume| u16::from(volume.percent()));
    PersonMenuView {
        open: true,
        name: said(&menu.name),
        profile: phrase(words, Phrase::Profile),
        heard: menu.volume.is_some(),
        volume_label: phrase(words, Phrase::UserVolume),
        volume: f32::from(percent),
        most: f32::from(choices::Volume::MOST.percent()),
        figure: said(words.percent(percent)),
        mute_label: phrase(words, if menu.muted { Phrase::UnmuteForMe } else { Phrase::MuteForMe }),
        muted: menu.muted,
        copy_id: phrase(words, Phrase::CopyUserId),
    }
}

/// What an entry of the rail tile's menu Home's popup draws does: Home's, or a folder's.
#[derive(Clone, Copy)]
enum RailPick {
    Home(HomePick),
    Folder(FolderPick),
}

/// Home's menu while it is open, or a folder's, which the same popup draws beside its tile.
fn home_menu(window: &Window, kept: &mut Kept) -> HomeMenuView {
    let words = window.words();
    let (title, entries): (SharedString, Vec<(RailPick, HomeEntryView)>) = if let Some(entries) = window.home_menu() {
        let entries = entries.iter().map(|entry| {
            let view = HomeEntryView {
                label: phrase(words, entry.said),
                disabled: entry.disabled,
                switch: entry.checked.is_some(),
                on: entry.checked == Some(true),
                rule_before: false,
            };
            (RailPick::Home(entry.pick), view)
        });
        (phrase(words, Phrase::TabHome), entries.collect())
    } else if let Some(open) = window.folder_menu() {
        let entries = open.entries.iter().map(|entry| {
            let view = HomeEntryView {
                label: phrase(words, entry.said),
                disabled: entry.disabled,
                rule_before: entry.rule_before,
                ..HomeEntryView::default()
            };
            (RailPick::Folder(entry.pick), view)
        });
        (said(&open.name), entries.collect())
    } else {
        kept.home.clear();
        super::rows(&kept.home_rows, std::iter::empty());
        return HomeMenuView::default();
    };
    kept.home = entries.iter().map(|(pick, _)| *pick).collect();
    super::rows(&kept.home_rows, entries.into_iter().map(|(_, view)| view));
    HomeMenuView { open: true, title, entries: ModelRc::from(kept.home_rows.clone()) }
}

/// The card of the role open now.
fn role(window: &Window, held: &Held, kept: &mut Kept) -> RoleView {
    let Some(shown) = window.role_shown() else {
        kept.role = None;
        super::rows(&kept.role_members, std::iter::empty());
        return RoleView::default();
    };
    let place = window.places().iter().find(|place| place.id() == shown.place);
    let palette = palette(held);
    let faces: Vec<RoleMemberView> = shown
        .members
        .iter()
        .map(|(user_id, name)| {
            let colour = screens::colour_of(user_id, place.and_then(|place| place.directory().person(user_id)?.colour));
            let avatar = person_avatar(
                name,
                Colouring::Called(colour),
                place.and_then(|place| place.picture_of(user_id)),
                false,
                &palette,
                &mut held.pictures.borrow_mut(),
            );
            RoleMemberView { name: said(name), face: face(avatar, None) }
        })
        .collect();
    super::rows(&kept.role_members, faces);
    kept.role = Some((shown.place, shown.members.into_iter().map(|(user_id, _)| user_id).collect()));
    RoleView {
        open: true,
        name: said(&shown.role.name),
        coloured: shown.role.colour.is_some(),
        colour: shown
            .role
            .colour
            .map(|colour| super::place_held::rgb(screens::colour::rgb(colour)))
            .unwrap_or_default(),
        members: ModelRc::from(kept.role_members.clone()),
    }
}

/// The About of the app open now.
fn app(window: &Window) -> AppAboutView {
    let words = window.words();
    let Some(about) = window.app_about() else { return AppAboutView::default() };
    let line = match about.channel {
        Some(channel) => words.say(&words::Sentence::WebhookIn { webhook: about.webhook_name, channel }),
        None => words.say(&words::Sentence::Webhook(about.webhook_name)),
    };
    AppAboutView { open: true, name: said(&about.name), badge: phrase(words, Phrase::AppBadge), about: said(line) }
}

/// What the open menu was opened from: the place of the layout it hangs from, else the pointer's press.
fn spot(window: &Window, held: &Held) -> MenuSpot {
    let at = |origin| MenuSpot { origin, index: 0, who: SharedString::default() };
    if let Some((menu, _)) = window.menu() {
        let place = window.places().iter().position(|place| place.id() == menu.place);
        return match menu.from {
            MenuFrom::Header | MenuFrom::Popout => at(MenuOrigin::Header),
            MenuFrom::Rail => MenuSpot {
                index: place.and_then(|place| i32::try_from(place).ok()).unwrap_or_default(),
                ..at(MenuOrigin::Rail)
            },
            MenuFrom::Pane | MenuFrom::Pointer => at(MenuOrigin::Pointer),
        };
    }
    if window.home_menu().is_some() {
        return at(MenuOrigin::Home);
    }
    if let Some(open) = window.folder_menu() {
        let tile = held.placed.rail.borrow().folder_tile(open.folder);
        return MenuSpot { index: tile.unwrap_or_default(), ..at(MenuOrigin::Folder) };
    }
    if let Some(open) = window.favourites_menu() {
        return at(if open.menu.on == FavouriteOn::Header { MenuOrigin::Header } else { MenuOrigin::Pointer });
    }
    // A row's menu hangs where the row anchored it: at the press, or under the row from the keyboard.
    if window.list_menu().is_some() || window.row_menu().is_some() {
        return at(MenuOrigin::Pointer);
    }
    // A conversation's menu hangs beside its tile in the rail while it is opened from there, else at the press.
    if let Some(open) = window.conversation_menu() {
        let tile = held.placed.rail.borrow().tile_of(open.menu.place, &open.menu.conversation);
        return match (open.menu.from, tile) {
            (ConversationFrom::Rail, Some(index)) => MenuSpot { index, ..at(MenuOrigin::Conversation) },
            (ConversationFrom::Rail | ConversationFrom::List, _) => at(MenuOrigin::Pointer),
        };
    }
    if window.person_menu().is_some() {
        return at(MenuOrigin::Card);
    }
    let Some(card) = window.person() else { return at(MenuOrigin::Pointer) };
    let who = said(card.open.user_id.as_str());
    match &card.open.from {
        PersonFrom::Members => MenuSpot { who, ..at(MenuOrigin::Members) },
        PersonFrom::Seat => MenuSpot { who, ..at(MenuOrigin::Seat) },
        PersonFrom::Card => at(MenuOrigin::Card),
        PersonFrom::AccountBar => at(MenuOrigin::AccountBar),
        PersonFrom::Author(_) | PersonFrom::Press => at(MenuOrigin::Pointer),
    }
}

/// Sets what is open over the window.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let mut kept = held.placed.menus.borrow_mut();
    let shown = sheet(window);
    let person = person(window, held, &mut kept);
    let menu = person_menu(window, &mut kept);
    let app = app(window);
    let role = role(window, held, &mut kept);
    let home = home_menu(window, &mut kept);
    kept.closes = if person.open || menu.open || app.open || home.open {
        Closes::Window
    } else if role.open {
        Closes::Role
    } else {
        shown.closes
    };
    kept.items = shown.does;
    let count = shown.items.len() + shown.sub.len();
    let places = i32::try_from(count).unwrap_or(i32::MAX);
    let off: Vec<usize> =
        shown.items.iter().filter(|item| item.disabled).filter_map(|item| usize::try_from(item.place).ok()).collect();
    let (down, up) = arrows(count, &off);
    super::rows(&kept.down, down);
    super::rows(&kept.up, up);
    let items: Vec<_> = shown
        .items
        .into_iter()
        .enumerate()
        .map(|(at, item)| match shown.sub_from {
            Some(parent) if parent == at => SheetItemView { sub: ModelRc::from(kept.sub.clone()), ..item },
            _ => item,
        })
        .collect();
    super::rows(&kept.sub, shown.sub);
    super::rows(&kept.sheet, items);
    let view = SheetView {
        open: shown.open,
        title: shown.title,
        items: ModelRc::from(kept.sheet.clone()),
        places,
        down: ModelRc::from(kept.down.clone()),
        up: ModelRc::from(kept.up.clone()),
        popout: shown.popout,
        mobile: shown.mobile,
    };
    let global = ui.global::<Menus<'_>>();
    super::update(&global.get_sheet(), view, |now| global.set_sheet(now));
    super::update(&global.get_person(), person, |now| global.set_person(now));
    super::update(&global.get_note_sheet(), note_sheet(window), |now| global.set_note_sheet(now));
    super::update(&global.get_person_menu(), menu, |now| global.set_person_menu(now));
    super::update(&global.get_home(), home, |now| global.set_home(now));
    super::update(&global.get_role(), role, |now| global.set_role(now));
    super::update(&global.get_app(), app, |now| global.set_app(now));
    super::update(&global.get_spot(), spot(window, held), |now| global.set_spot(now));
}

/// Where Down and Up go from each of `count` places, passing over each place in `off`, staying put where none is left;
/// empty while none is off, the menu then stepping one place.
fn arrows(count: usize, off: &[usize]) -> (Vec<i32>, Vec<i32>) {
    if off.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let reach = |from: usize, forward: bool| {
        let to = (1..=count)
            .map(|by| if forward { (from + by) % count } else { (from + count - by) % count })
            .find(|at| !off.contains(at))
            .unwrap_or(from);
        i32::try_from(to).unwrap_or(i32::MAX)
    };
    ((0..count).map(|from| reach(from, true)).collect(), (0..count).map(|from| reach(from, false)).collect())
}

/// The sheet the mobile card's note is written in.
fn note_sheet(window: &Window) -> NoteSheetView {
    let Some(shown) = window.note_sheet() else { return NoteSheetView::default() };
    let words = window.words();
    NoteSheetView {
        open: true,
        title: phrase(words, Phrase::EditNote),
        back: phrase(words, Phrase::GoBack),
        save: phrase(words, Phrase::Save),
        label: phrase(words, Phrase::NotePrivateLabel),
        placeholder: phrase(words, Phrase::NoteTapToAdd),
        note: said(&shown.note),
        refused: shown.refused.as_ref().map(|sentence| said(words.say(sentence))).unwrap_or_default(),
        saving: shown.saving,
    }
}

/// The menus' own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Menus<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_picked(move |index| {
        let menus = kept.placed.menus.borrow();
        let Some(does) = usize::try_from(index).ok().and_then(|at| menus.items.get(at)).cloned() else { return };
        drop(menus);
        sent(match does {
            Does::Server(place, pick) => WindowMessage::Pick(place, pick),
            Does::List(place, key, pick) => WindowMessage::ListPick(place, key, pick),
            Does::Row(place, row, pick) => WindowMessage::RowPick(place, row, pick),
            Does::Conversation(place, conversation, pick) => WindowMessage::ConversationPick(place, conversation, pick),
            Does::Favourite(pick) => WindowMessage::FavouritesPick(pick),
            Does::More(place, pane, slot) => WindowMessage::MorePick(place, pane, slot),
            Does::Message(place, pane, message) => WindowMessage::At(place, pane.carrying(message)),
            Does::Talk(place, message) => WindowMessage::At(place, PlaceMessage::Talk(message)),
        });
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_dismissed(move || {
        let closes = kept.placed.menus.borrow().closes;
        match closes {
            Closes::Window => sent(WindowMessage::CloseMenu),
            Closes::Role => sent(WindowMessage::CloseRole),
            Closes::Message(place, pane) => sent(WindowMessage::At(place, pane.carrying(DiscussionMessage::CloseMenu))),
            Closes::Nothing => {}
        }
    });
    let sent = send.clone();
    global.on_person_act(move || sent(WindowMessage::PersonCardPick(PersonCardPick::Foot)));
    let sent = send.clone();
    global.on_person_profile(move || sent(WindowMessage::PersonCardPick(PersonCardPick::Profile)));
    let sent = send.clone();
    global.on_person_note(move || sent(WindowMessage::PersonCardPick(PersonCardPick::Note)));
    let sent = send.clone();
    global.on_note_typed(move |text| sent(WindowMessage::NoteSheet(NoteSheetMessage::Typed(text.to_string()))));
    let sent = send.clone();
    global.on_note_save(move || sent(WindowMessage::NoteSheet(NoteSheetMessage::Save)));
    let sent = send.clone();
    global.on_note_back(move || sent(WindowMessage::NoteSheet(NoteSheetMessage::Back)));
    let sent = send.clone();
    global.on_person_copy_id(move || sent(WindowMessage::PersonCardPick(PersonCardPick::CopyUserId)));
    let sent = send.clone();
    global.on_person_copy_username(move || sent(WindowMessage::PersonCardPick(PersonCardPick::CopyUsername)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_bio_linked(move |key, at| {
        let Some(place) = kept.placed.menus.borrow().person else { return };
        let pressed = usize::try_from(at).ok().and_then(|at| crate::flow::press(&key, at));
        let Some(clicked) = pressed.and_then(Clicked::of) else { return };
        sent(WindowMessage::Clicked(place, clicked));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_person_menu_pick(move |index| {
        let pick = usize::try_from(index).ok().and_then(|at| kept.placed.menus.borrow().picks.get(at).copied());
        if let Some(pick) = pick {
            sent(WindowMessage::PersonMenuPick(pick));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_role_member(move |index| {
        let role = kept.placed.menus.borrow().role.clone();
        let member =
            role.and_then(|(place, members)| Some((place, members.get(usize::try_from(index).ok()?)?.clone())));
        if let Some((place, user_id)) = member {
            sent(WindowMessage::Person(place, user_id, PersonFrom::Press));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_person_mute(move || {
        if let Some(admin) = kept.placed.menus.borrow().admin {
            sent(WindowMessage::Moderate(admin.mute));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_person_deafen(move || {
        if let Some(deafen) = kept.placed.menus.borrow().admin.and_then(|admin| admin.deafen) {
            sent(WindowMessage::Moderate(deafen));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_person_take(move || {
        if let Some(admin) = kept.placed.menus.borrow().admin {
            sent(WindowMessage::Moderate(admin.take_out));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_volume_moved(move |percent| {
        let person = kept.placed.menus.borrow().menu.clone();
        if let Some((id, user)) = person {
            let percent = u16::try_from(percent.max(0)).unwrap_or(u16::from(choices::Volume::FULL.percent()));
            super::call::moved(&kept, &sent, id, user, choices::Audio::Voice, percent);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_volume_released(move || {
        if let Some(message) = super::call::rested(&kept) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_status_picked(move |index| {
        let choice = usize::try_from(index).ok().and_then(|at| kept.placed.menus.borrow().choices.get(at).copied());
        if let Some(choice) = choice {
            sent(WindowMessage::Status(StatusMessage::Pick(choice)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_home_picked(move |index| {
        let pick = usize::try_from(index).ok().and_then(|at| kept.placed.menus.borrow().home.get(at).copied());
        match pick {
            Some(RailPick::Home(pick)) => sent(WindowMessage::HomePick(pick)),
            Some(RailPick::Folder(pick)) => sent(WindowMessage::FolderPick(pick)),
            None => {}
        }
    });
    let sent = send.clone();
    global.on_status_clear_custom(move || sent(WindowMessage::Status(StatusMessage::ClearCustom)));
    let sent = send.clone();
    global.on_person_custom_status(move || sent(WindowMessage::PersonCardPick(PersonCardPick::CustomStatus)));
    let sent = send.clone();
    global.on_person_voice(move || sent(WindowMessage::PersonCardPick(PersonCardPick::Voice)));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_status_for(move |index| {
        let length = usize::try_from(index).ok().and_then(|at| kept.placed.menus.borrow().durations.get(at).copied());
        if let Some(length) = length {
            sent(WindowMessage::Status(StatusMessage::For(length)));
        }
    });
}
