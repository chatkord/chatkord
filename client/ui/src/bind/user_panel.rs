//! The user panel over the foot of the rail and the pane: the account's row with its mute, deafen and cog, and the call
//! card over it. What each says is the model's `UserPanelView`; the card's buttons that speak for the call send the
//! call's own messages from Slint, through `Call.did`.

use super::Held;
use super::place_held::{self, Colouring, face, palette, person_avatar, phrase, said};
use super::said::{say, tone};
use crate::{AppWindow, CallCardView, EmojiView, MediaState, Send, Tone, UserPanel, UserPanelView};
use screens::{
    CallCard, Cap, CardState, DevicePage, Key, MediaButton, PanelLine, PersonFrom, PlaceId, Press, Shortcut, Window,
    WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Sentence, Words};

/// What the panel holds that Slint may not: whose popover its person opens.
pub(super) struct Kept {
    /// The account's server and id.
    account: Option<(PlaceId, MemberId)>,
    /// The caps of the keys of the mute, deafen and settings shortcuts, said in the catalog.
    mute_keys: Rc<VecModel<SharedString>>,
    deafen_keys: Rc<VecModel<SharedString>>,
    settings_keys: Rc<VecModel<SharedString>>,
}

impl Kept {
    /// No account.
    pub(super) fn new() -> Kept {
        Kept { account: None, mute_keys: Rc::default(), deafen_keys: Rc::default(), settings_keys: Rc::default() }
    }

    /// No account, the caps kept as they are.
    fn clear(&mut self) {
        self.account = None;
    }
}

/// How a media button of the call card stands.
fn media_state(button: Option<MediaButton>) -> MediaState {
    match button {
        Some(MediaButton::On) => MediaState::On,
        Some(MediaButton::Waiting) => MediaState::Waiting,
        Some(MediaButton::Off) | None => MediaState::Off,
    }
}

/// Makes `model` hold the caps of `keys`.
fn caps(model: &VecModel<SharedString>, keys: &[Key], words: &Words) {
    super::rows(
        model,
        keys.iter().map(|key| match key.cap() {
            Cap::Word(word) => phrase(words, word),
            Cap::Letter(letter) => said(letter.to_string()),
        }),
    );
}

/// The call card as Slint draws it.
fn card(card: &CallCard, words: &Words) -> CallCardView {
    let joined = card.state == CardState::InVoice;
    let place = words.say(&Sentence::CallPlace { server: card.server.clone(), channel: card.channel.clone() });
    CallCardView {
        shown: true,
        tone: tone(Some(card.state.status())),
        status: phrase(words, card.state.phrase()),
        bars: card.signal.map_or(0, |signal| i32::from(signal.level.bars())),
        signal: card.signal.map_or(Tone::Plain, |signal| tone(Some(signal.level.status()))),
        ping: card.signal.map(|signal| say(words, &Sentence::Ping(signal.ping_ms()))).unwrap_or_default(),
        details: joined,
        jump: say(words, &Sentence::JumpTo(place.to_string())),
        place: said(&place),
        processing: phrase(
            words,
            if card.processing { Phrase::AudioProcessingFocused } else { Phrase::AudioProcessingRaw },
        ),
        processing_on: card.processing,
        leave: phrase(words, Phrase::Disconnect),
        camera: card.camera.map(|button| phrase(words, button.camera())).unwrap_or_default(),
        camera_shown: card.camera.is_some(),
        camera_state: media_state(card.camera),
        share: card.share.map(|button| phrase(words, button.share())).unwrap_or_default(),
        share_shown: card.share.is_some(),
        share_state: media_state(card.share),
    }
}

/// The panel of `window`, with what its callbacks need noted in `kept`.
fn view(window: &Window, held: &Held, kept: &mut Kept) -> UserPanelView {
    let words = window.words();
    let Some(panel) = window.user_panel() else {
        kept.clear();
        return UserPanelView::default();
    };
    let Some(place) = window.places().iter().find(|place| place.id() == panel.place) else {
        kept.clear();
        return UserPanelView::default();
    };
    let colouring = place.own_colour().map_or(Colouring::Plain, Colouring::Called);
    let picture = place.me().and_then(|me| place.picture_of(me));
    let avatar = person_avatar(&panel.name, colouring, picture, false, &palette(held), &mut held.pictures.borrow_mut());
    let (status, shown_emoji) = match &panel.line {
        PanelLine::Custom(custom) => (
            said(custom.words.as_deref().unwrap_or_default()),
            place_held::status_emoji(custom.emoji.as_ref(), place, held),
        ),
        PanelLine::Status(word) => (phrase(words, word.phrase()), EmojiView::default()),
    };
    kept.account = place.me().map(|me| (panel.place, me.clone()));
    caps(&kept.mute_keys, panel.mute_keys, words);
    caps(&kept.deafen_keys, panel.deafen_keys, words);
    caps(&kept.settings_keys, panel.settings_keys, words);
    UserPanelView {
        shown: true,
        face: face(avatar, window.account_line(panel.place)),
        name: said(&panel.name),
        status,
        emoji: shown_emoji,
        username: said(panel.username.as_deref().unwrap_or_default()),
        label: say(words, &Sentence::OpenUserMenuFor(panel.name.clone())),
        can_open: place.me().is_some(),
        muted: panel.muted,
        mute_label: phrase(words, if panel.muted { Phrase::UnmuteMicrophone } else { Phrase::MuteMicrophone }),
        mute_keys: ModelRc::from(kept.mute_keys.clone()),
        deafened: panel.deafened,
        deafen_label: phrase(words, if panel.deafened { Phrase::UndeafenYourself } else { Phrase::DeafenYourself }),
        deafen_keys: ModelRc::from(kept.deafen_keys.clone()),
        cog_label: phrase(words, Phrase::UserSettings),
        settings_keys: ModelRc::from(kept.settings_keys.clone()),
        cog: window.cog(),
        controls_label: phrase(words, Phrase::UserControls),
        card: panel.card.as_ref().map(|shown| card(shown, words)).unwrap_or_default(),
    }
}

/// Sets the panel of `window`.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let shown = view(window, held, &mut held.user_panel.borrow_mut());
    let global = ui.global::<UserPanel<'_>>();
    super::update(&global.get_view(), shown, |now| global.set_view(now));
}

/// The key a press made, as the core names it: Slint reports Ctrl+letter as the control character the letter makes, which
/// is that letter again here.
fn key_of(text: &str) -> Option<char> {
    let mut chars = text.chars();
    let first = chars.next().filter(|_| chars.next().is_none())?;
    match first {
        '\u{1}'..='\u{1a}' => char::from_u32(u32::from(first) + u32::from('a') - 1),
        key if key.is_control() => None,
        key => Some(key),
    }
}

/// The panel's own callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<UserPanel<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_account(move || {
        let account = kept.user_panel.borrow().account.clone();
        if let Some((id, me)) = account {
            sent(WindowMessage::Person(id, me, PersonFrom::AccountBar));
        }
    });
    let sent = send.clone();
    global.on_mute(move || sent(WindowMessage::Shortcut(Shortcut::Mute)));
    let sent = send.clone();
    global.on_deafen(move || sent(WindowMessage::Shortcut(Shortcut::Deafen)));
    let sent = send.clone();
    global.on_settings(move || sent(WindowMessage::Shortcut(Shortcut::Settings)));
    let sent = send.clone();
    global.on_processing(move || sent(WindowMessage::OpenDevice(DevicePage::VoiceAndVideo)));
    let sent = send.clone();
    global.on_pressed(move |text, control, shift, alt| {
        let Some(shortcut) = key_of(&text).and_then(|key| Shortcut::of(Press { control, shift, alt, key })) else {
            return false;
        };
        sent(WindowMessage::Shortcut(shortcut));
        true
    });
}
