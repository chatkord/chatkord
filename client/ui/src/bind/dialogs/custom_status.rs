//! The custom status dialog: the account's own card as the draft would show it, the words and emoji, how long it lasts,
//! and what saving it sends. The draft is the model's; Slint keeps nothing of it.

use crate::bind::picker::{self, PickerHold};
use crate::bind::place_held::{phrase, said, status_emoji};
use crate::bind::said::say;
use crate::bind::{Held, person_card};
use crate::{AppWindow, CustomPicker, CustomStatusFormView, Dialogs, MenuChoice, Send};
use screens::{ClearAfter, CustomMessage, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What the open dialog's lists are kept in.
pub(super) struct Kept {
    /// The card's lists.
    card: person_card::Models,
    /// The choices of "Clear after".
    options: Rc<VecModel<MenuChoice>>,
    /// The emoji picker's lists, made again at each show and read by its callbacks between them.
    picker: RefCell<PickerHold>,
}

impl Kept {
    /// Nothing open.
    pub(super) fn new() -> Kept {
        Kept {
            card: person_card::Models::new(),
            options: Rc::new(VecModel::default()),
            picker: RefCell::new(PickerHold::new()),
        }
    }
}

/// The title of the dialog while it is open.
pub(super) fn open(window: &Window) -> Option<SharedString> {
    window.custom_status_dialog().map(|_| phrase(window.words(), Phrase::SetYourStatus))
}

/// The dialog's view.
pub(super) fn view(window: &Window, held: &Held, kept: &Kept) -> CustomStatusFormView {
    let words = window.words();
    let Some(shown) = window.custom_status_dialog() else {
        crate::bind::rows(&kept.options, std::iter::empty());
        kept.picker.borrow_mut().clear();
        return CustomStatusFormView::default();
    };
    let Some(place) = window.places().iter().find(|place| place.id() == shown.card.open.place) else {
        return CustomStatusFormView::default();
    };
    let card = person_card::view(window, place, held, &shown.card, "custom", &kept.card);
    let named = |option: &screens::ClearOption| {
        let label = words.phrase(option.phrase).into_owned();
        match option.ends {
            Some(ends) => words.say(&Sentence::ClearAfterAt { label, ends }),
            None => label,
        }
    };
    crate::bind::rows(
        &kept.options,
        shown.options.iter().map(|option| MenuChoice {
            label: said(named(option)),
            chosen: option.chosen,
            ..MenuChoice::default()
        }),
    );
    let after_shown = shown.options.iter().find(|option| option.chosen).map(named).unwrap_or_default();
    let picked = shown.draft.emoji();
    CustomStatusFormView {
        card,
        words: said(shown.draft.words()),
        placeholder: phrase(words, Phrase::WhatsHappening),
        length: say(words, &shown.length),
        emoji: status_emoji(picked, place, held),
        emoji_label: phrase(words, if picked.is_some() { Phrase::ChangeEmoji } else { Phrase::ChooseAnEmoji }),
        picker: picker::view(window, place, shown.picker, &mut kept.picker.borrow_mut(), held),
        clear_label: phrase(words, Phrase::ClearCustomStatus),
        can_clear: shown.draft.holds_any(),
        after_heading: phrase(words, Phrase::ClearAfter),
        options: ModelRc::from(kept.options.clone()),
        after_shown: said(after_shown),
        after_open: shown.draft.choosing_clear_after(),
        save: phrase(words, Phrase::UpdateMyStatus),
    }
}

/// The dialog's callbacks, its emoji picker's among them.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Dialogs<'_>>();
    let said_in = |message: CustomMessage| WindowMessage::CustomStatus(message);
    let sent = send.clone();
    global.on_custom_typed(move |text| sent(said_in(CustomMessage::Typed(text.to_string()))));
    let sent = send.clone();
    global.on_custom_emoji(move || sent(said_in(CustomMessage::PickEmoji)));
    let sent = send.clone();
    global.on_custom_clear(move || sent(said_in(CustomMessage::Clear)));
    let sent = send.clone();
    global.on_custom_after(move |index| {
        let after = usize::try_from(index).ok().and_then(|at| ClearAfter::ALL.get(at).copied());
        if let Some(after) = after {
            sent(said_in(CustomMessage::ClearAfter(after)));
        }
    });
    let sent = send.clone();
    global.on_custom_after_menu(move || sent(said_in(CustomMessage::ClearAfterMenu)));
    let sent = send.clone();
    global.on_custom_after_dismissed(move || sent(said_in(CustomMessage::ClearAfterDismissed)));
    let sent = send.clone();
    global.on_custom_save(move || sent(said_in(CustomMessage::Save)));
    let picking = ui.global::<CustomPicker<'_>>();
    let sent = send.clone();
    picking.on_query(move |text| sent(said_in(CustomMessage::Query(text.to_string()))));
    let (sent, kept) = (send.clone(), held.clone());
    picking.on_tab(move |index| {
        let section = kept.dialogs.borrow().custom.picker.borrow().tab(index);
        if let Some(section) = section {
            sent(said_in(CustomMessage::Section(section)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    picking.on_pick(move |index| {
        let picked = kept.dialogs.borrow().custom.picker.borrow().picked(index);
        if let Some(picked) = picked {
            sent(said_in(CustomMessage::Emoji(Some(screens::picked_emoji(&picked)))));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    picking.on_scrolled(move |offset| {
        let offset = crate::bind::unzoomed(offset, kept.zoom.get());
        let seen = kept.dialogs.borrow().custom.picker.borrow().scrolled_to(offset);
        if let Some(seen) = seen {
            sent(said_in(CustomMessage::InView(seen)));
        }
    });
}
