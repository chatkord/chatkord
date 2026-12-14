//! The dialog layer: which dialog is open over the window, its frame's ✕ and scrim, the confirmation drawn from the
//! model's `Dialog`, and the forms: inviting, making a channel, the set-up, a server's notifications, the debug report
//! and the password, then a member's profile, the custom status, a channel's topic and the crop dialog over any of them. A password asked in one never reaches Slint: each key comes here and is added to the `Secret`
//! kept in [`Kept`], whose whole goes back as the dialog's message.

mod attachment;
mod confirm;
mod crop;
mod custom_status;
mod favourites;
mod forms;
mod notify;
mod password;
mod profile;
mod report;
mod topic;

use super::Held;
use crate::{AppWindow, DialogOpen, Dialogs, DialogsView, Send};
use screens::{DialogMessage, Window, WindowMessage};
use slint::ComponentHandle;
use std::rc::Rc;
use terms::Secret;
use words::Phrase;

/// What the open confirmation holds that Slint may not: the password as typed.
pub(super) struct Kept {
    password: Secret,
    /// The password dialog's fields as typed.
    changing: password::Kept,
    /// The forms' lists.
    forms: forms::Models,
    /// The notification dialog's lists.
    notify: notify::Models,
    /// What the report dialog's buttons send.
    report: report::Sends,
    /// What the open profile holds.
    profile: profile::Kept,
    /// What the open crop dialog holds.
    crop: crop::Kept,
    /// What the open custom status dialog holds.
    custom: custom_status::Kept,
    /// The Add favorite channels dialog's lists.
    favourites: favourites::Kept,
    /// What the open topic holds.
    topic: topic::Kept,
}

impl Kept {
    /// Nothing typed.
    pub(super) fn new() -> Kept {
        Kept {
            password: Secret::new(String::new()),
            changing: password::Kept::new(),
            forms: forms::Models::new(),
            notify: notify::Models::new(),
            report: report::Sends::default(),
            profile: profile::Kept::new(),
            crop: crop::Kept::new(),
            custom: custom_status::Kept::new(),
            favourites: favourites::Kept::new(),
            topic: topic::Kept::new(),
        }
    }

    /// What the dialog open now holds, for the keys that come before the next show.
    fn hold(&mut self, window: &Window) {
        let now = confirm::proof(window).map(|proof| proof.password().clone());
        match now {
            Some(password) if self.password != password => self.password = password,
            Some(_) => {}
            None => self.password = Secret::new(String::new()),
        }
        self.changing.hold(window);
    }
}

/// What the layer shows for `window`.
fn view(window: &Window) -> DialogsView {
    let words = window.words();
    let close: slint::SharedString = words.phrase(Phrase::Close).as_ref().into();
    let opened = |open: DialogOpen, title: slint::SharedString| DialogsView {
        open,
        title,
        close: close.clone(),
        ..DialogsView::default()
    };
    if window.add_dialog().is_some() {
        return opened(DialogOpen::Add, words.phrase(Phrase::AddTitle).as_ref().into());
    }
    if let Some((open, title)) = forms::open(window, words) {
        return opened(open, title);
    }
    if let Some(title) = attachment::open(window) {
        return opened(DialogOpen::Attachment, title);
    }
    if let Some(title) = favourites::open(window) {
        return opened(DialogOpen::AddFavourites, title);
    }
    if let Some((title, shown)) = confirm::view(window) {
        return DialogsView { open: DialogOpen::Confirm, title, close, confirm: shown };
    }
    if let Some((_, title)) = notify::open(window) {
        return opened(DialogOpen::Notify, title);
    }
    if let Some(title) = report::open(window) {
        return opened(DialogOpen::Report, title);
    }
    if password::open(window).is_some() {
        return opened(DialogOpen::Password, phrase_of(words, Phrase::ChangePasswordTitle));
    }
    if let Some(title) = profile::open(window) {
        return opened(DialogOpen::Profile, title);
    }
    if let Some(title) = custom_status::open(window) {
        return opened(DialogOpen::CustomStatus, title);
    }
    if let Some(title) = topic::open(window) {
        return opened(DialogOpen::Topic, title);
    }
    DialogsView::default()
}

fn phrase_of(words: &words::Words, phrase: Phrase) -> slint::SharedString {
    words.phrase(phrase).as_ref().into()
}

/// Sets the layer of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    held.dialogs.borrow_mut().hold(window);
    let global = ui.global::<Dialogs<'_>>();
    super::update(&global.get_view(), view(window), |now| global.set_view(now));
    let kept = held.dialogs.borrow();
    forms::show(window, ui, &kept.forms, held);
    if let Some((place, _)) = notify::open(window) {
        let form = ui.global::<crate::NotifyForm<'_>>();
        super::update(&form.get_view(), notify::view(window, place, &kept.notify), |now| form.set_view(now));
    }
    attachment::show(window, ui);
    if window.add_favourites_dialog().is_some() {
        let form = ui.global::<crate::AddFavouritesForm<'_>>();
        super::update(&form.get_view(), favourites::view(window, &kept.favourites), |now| form.set_view(now));
    }
    if window.report_dialog().is_some() {
        let form = ui.global::<crate::ReportForm<'_>>();
        super::update(&form.get_view(), report::view(window, &kept.report), |now| form.set_view(now));
    }
    if let Some((place, open)) = password::open(window) {
        let form = ui.global::<crate::PasswordForm<'_>>();
        super::update(&form.get_view(), password::view(window, place, open), |now| form.set_view(now));
    }
    super::update(&global.get_profile(), profile::view(window, held, &kept.profile), |now| global.set_profile(now));
    super::update(&global.get_custom(), custom_status::view(window, held, &kept.custom), |now| global.set_custom(now));
    super::update(&global.get_crop(), crop::view(window, held, &kept.crop), |now| global.set_crop(now));
    super::update(&global.get_topic(), topic::view(window, held, &kept.topic), |now| global.set_topic(now));
}

/// The password of the open confirmation changed to `now`: held at once, for a key before the next show, and sent.
fn changed(held: &Held, send: &Send, now: Secret) {
    held.dialogs.borrow_mut().password = now.clone();
    send(WindowMessage::Dialog(DialogMessage::Password(now)));
}

/// The layer's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Dialogs<'_>>();
    let sent = send.clone();
    global.on_close_add(move || sent(WindowMessage::CloseAdd));
    let sent = send.clone();
    global.on_add_outside(move || sent(WindowMessage::AddOutside));
    let sent = send.clone();
    global.on_confirm(move || sent(WindowMessage::Dialog(DialogMessage::Confirm)));
    let sent = send.clone();
    global.on_cancel(move || sent(WindowMessage::Dialog(DialogMessage::Cancel)));
    let sent = send.clone();
    global.on_outside(move || sent(WindowMessage::Dialog(DialogMessage::Outside)));
    let sent = send.clone();
    global.on_named(move |text| sent(WindowMessage::Dialog(DialogMessage::Named(text.to_string()))));
    let sent = send.clone();
    global.on_copy(move || sent(WindowMessage::Dialog(DialogMessage::CopyTemporary)));
    let sent = send.clone();
    global.on_also_delete(move || sent(WindowMessage::Dialog(DialogMessage::AlsoDelete)));
    let sent = send.clone();
    global.on_reveal(move || sent(WindowMessage::Dialog(DialogMessage::Reveal)));
    let sent = send.clone();
    global.on_remove(move || sent(WindowMessage::Dialog(DialogMessage::Remove)));
    let sent = send.clone();
    global.on_coloured(move |act, x, y, text| {
        sent(WindowMessage::Dialog(DialogMessage::Colour(super::settings::shared_pick(act, x, y, &text))));
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_typed(move |text| {
        let now = super::secret::typed(&kept.dialogs.borrow().password, &text);
        let Some(now) = now else { return false };
        changed(&kept, &sent, now);
        true
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_erased(move |whole| {
        let now = super::secret::erased(&kept.dialogs.borrow().password, whole);
        changed(&kept, &sent, now);
    });
    forms::wire(ui, send, held);
    notify::wire(ui, send, held);
    report::wire(ui, send, held);
    password::wire(ui, send, held);
    profile::wire(ui, send, held);
    custom_status::wire(ui, send, held);
    topic::wire(ui, send, held);
    favourites::wire(ui, send, held);
    attachment::wire(ui, send);
    crop::wire(ui, send, held);
}
