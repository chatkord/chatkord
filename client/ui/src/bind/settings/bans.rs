//! Server settings › Bans: the banned members found by the search, each with Revoke ban.

use super::shared::{send_page, slate};
use super::{phrase, said};
use crate::bind::Held;
use crate::bind::place_held::{Colouring, palette, person_avatar};
use crate::{AppWindow, BanRowView, BansSheet, BansSheetView, Loads, OfferView, Send, SlateView};
use screens::{
    BanMessage, Loaded, Mark, MemberAction, PageMessage, Place, ServerSettings, Slate, Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence};

/// The page's list and who each row is.
pub(super) struct Models {
    bans: Rc<VecModel<BanRowView>>,
    offers: Rc<VecModel<OfferView>>,
    ids: RefCell<Vec<MemberId>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            bans: Rc::new(VecModel::default()),
            offers: Rc::new(VecModel::default()),
            ids: RefCell::new(Vec::new()),
        }
    }
}

/// The page of `place`, open on `settings`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    settings: &ServerSettings,
    models: &Models,
    held: &Held,
) -> BansSheetView {
    let words = window.words();
    let all = match settings.members() {
        Loaded::Loading => {
            return BansSheetView {
                loads: Loads::Loading,
                list_label: phrase(words, Phrase::BannedUsers),
                loading: phrase(words, Phrase::LoadingList),
                ..BansSheetView::default()
            };
        }
        Loaded::Failed(_) => {
            let failed = Slate::failed_list(Phrase::BansFailed, Sentence::NoAnswer(place.server().shown().to_string()));
            return BansSheetView {
                loads: Loads::Failed,
                slate: slate(&failed, window, &models.offers),
                ..BansSheetView::default()
            };
        }
        Loaded::Ready(members) => members,
    };
    let finding = settings.bans();
    let asker = place.role_place();
    let grants = place.grants();
    let shown = finding.bans(all);
    let colours = palette(held);
    let rows: Vec<BanRowView> = shown
        .iter()
        .map(|member| BanRowView {
            avatar: person_avatar(
                &member.name,
                Colouring::Called(screens::colour_of(&member.user_id, member.colour)),
                place.picture_of(&member.user_id),
                false,
                &colours,
                &mut held.pictures.borrow_mut(),
            ),
            name: said(&member.name),
            handle: said(&member.handle),
            may_revoke: member.unban(asker, grants).is_some(),
        })
        .collect();
    crate::bind::rows(&models.bans, rows);
    *models.ids.borrow_mut() = shown.iter().map(|member| member.user_id.clone()).collect();
    let (mut none, mut empty) = (SharedString::default(), SlateView::default());
    match finding.none_said(all) {
        Some(nobody @ screens::NoBans::Nobody) => {
            let (title, note) = nobody.said();
            empty =
                slate(&Slate::without_listed(Mark::Bans, title, note.map(Sentence::Phrase)), window, &models.offers);
        }
        Some(no_match) => none = phrase(words, no_match.said().0),
        None => {}
    }
    BansSheetView {
        loads: Loads::Ready,
        note: phrase(words, Phrase::BansNote),
        search_label: phrase(words, Phrase::SearchBans),
        search: said(finding.query()),
        search_clear: phrase(words, Phrase::ClearSearch),
        list_label: phrase(words, Phrase::BannedUsers),
        bans: ModelRc::from(models.bans.clone()),
        none,
        slate: empty,
        revoke: phrase(words, Phrase::RevokeBan),
        more_label: phrase(words, Phrase::MoreOptions),
        ..BansSheetView::default()
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<BansSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_slate_offered(move |_| send_page(&kept, &sent, PageMessage::AskAgain));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_searched(move |text| {
        send_page(&kept, &sent, PageMessage::Bans(BanMessage::Query(text.to_string())));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_search_cleared(move || send_page(&kept, &sent, PageMessage::Bans(BanMessage::Query(String::new()))));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_revoke(move |row| {
        let who = usize::try_from(row).ok().and_then(|at| kept.settings.bans.ids.borrow().get(at).cloned());
        if let (Some(place), Some(who)) = (kept.settings.place.get(), who) {
            sent(WindowMessage::Member(place, MemberAction::Unban, who));
        }
    });
}
