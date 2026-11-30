//! The call: the page's cards and bar, and what hangs over them, as `screens::Call` says it in the window's words.
//! The ids of whoever a card or a row is about never reach Slint: each is kept beside its row, and a callback names
//! only the place.

use super::call_cards::{self, Acts};
use super::call_panels;
use super::{Held, rows, unzoomed, update};
use crate::theme::Look;
use crate::{
    AppWindow, Call as Calls, CallBarView, CallButtonView, CallControl, CallDid, CallPanelView, CallShows, CallView,
    CardView, CellView, EndView, Glyph, GridView, OverShows, Send, SourcesView, StatTone, StateLineView, StatsView,
    ToolView,
};
use design::{Palette, PersonColour, PersonLook, Rgb};
use screens::{
    Call, CallMessage, Can, CanCamera, Device, Over, OwnCamera, Place, PlaceId, Sending, Stage, StateLine, Strip,
    Window, WindowMessage,
};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::rc::Rc;
use terms::MemberId;
use words::{Phrase, Words};

/// What the views of one show are built from.
pub(super) struct Ctx<'a> {
    /// The window.
    pub(super) window: &'a Window,
    /// The place whose call it is.
    pub(super) place: &'a Place,
    /// The call.
    pub(super) call: &'a Call,
    /// The window's words.
    pub(super) words: &'a Words,
    /// The look set, which a person's colour is drawn in.
    pub(super) look: Option<Look>,
    /// The zoom every length is multiplied by.
    pub(super) zoom: f32,
}

impl Ctx<'_> {
    /// `message` as the window's, for this call's place.
    pub(super) fn at(&self, message: CallMessage) -> WindowMessage {
        WindowMessage::At(self.place.id(), screens::PlaceMessage::Call(message))
    }

    /// `design`'s length `value` as Slint's, zoomed.
    pub(super) fn px(&self, value: f32) -> f32 {
        value * self.zoom
    }

    /// The colours of one person in the look set.
    pub(super) fn person(&self, colour: PersonColour) -> PersonLook {
        match self.look {
            Some(look) => Palette::with_contrast(look.scheme, look.accent, look.contrast).person(colour),
            None => PersonLook { fill: Rgb::hex(0x808080), on_fill: Rgb::hex(0xFFFFFF), ground: Rgb::hex(0x808080) },
        }
    }
}

/// Every persistent model a view holds: a view that names a fresh model is never equal to the one shown, so each is
/// made once and its rows set one by one.
pub(super) struct Models {
    pub(super) cards: Rc<VecModel<CardView>>,
    pub(super) tools: Vec<Rc<VecModel<ToolView>>>,
    pub(super) sections: Rc<VecModel<crate::DeviceSectionView>>,
    pub(super) microphones: Rc<VecModel<crate::MenuChoice>>,
    pub(super) speakers: Rc<VecModel<crate::MenuChoice>>,
    pub(super) sounds: Rc<VecModel<crate::SoundRowView>>,
    pub(super) options: Rc<VecModel<crate::SwitchRowView>>,
    pub(super) choice_rows: Rc<VecModel<crate::ChoiceRowView>>,
    pub(super) choices: Vec<Rc<VecModel<crate::MenuChoice>>>,
    pub(super) switches: Rc<VecModel<crate::ShareSwitchView>>,
    pub(super) lines: Rc<VecModel<crate::InfoLineView>>,
    pub(super) apps: Rc<VecModel<crate::AppView>>,
    pub(super) sending: Rc<VecModel<crate::StatRow>>,
    pub(super) receiving: Rc<VecModel<crate::StatRow>>,
    pub(super) own_rows: Rc<VecModel<crate::StatRow>>,
    pub(super) own_tabs: Rc<VecModel<SharedString>>,
    pub(super) totals: Rc<VecModel<crate::StatRow>>,
    pub(super) minutes: Rc<VecModel<crate::MinuteMark>>,
    pub(super) source_tabs: Rc<VecModel<crate::MenuChoice>>,
    pub(super) source_cards: Rc<VecModel<crate::SourceCardView>>,
}

impl Models {
    fn new() -> Models {
        Models {
            cards: Rc::default(),
            tools: Vec::new(),
            sections: Rc::default(),
            microphones: Rc::default(),
            speakers: Rc::default(),
            sounds: Rc::default(),
            options: Rc::default(),
            choice_rows: Rc::default(),
            choices: (0..4).map(|_| Rc::default()).collect(),
            switches: Rc::default(),
            lines: Rc::default(),
            apps: Rc::default(),
            sending: Rc::default(),
            receiving: Rc::default(),
            own_rows: Rc::default(),
            own_tabs: Rc::default(),
            totals: Rc::default(),
            minutes: Rc::default(),
            source_tabs: Rc::default(),
            source_cards: Rc::default(),
        }
    }
}

/// What the call binding keeps that Slint may not: who each row is about, and what each control sends.
pub(super) struct Kept {
    /// The place whose call the page shows.
    pub(super) place: Option<PlaceId>,
    /// The place whose call is live, which the pane's panel and the layers are about, and whether it is not the one
    /// open.
    pub(super) calling: Option<(PlaceId, bool)>,
    /// What a person may do to each card.
    pub(super) acts: Vec<Acts>,
    /// The devices of each list: microphones, then speakers.
    pub(super) devices: [Vec<Option<choices::Picked>>; 2],
    /// Whose sound each row of Audio controls is.
    pub(super) sounds: Vec<(MemberId, choices::Audio)>,
    /// What each choice of each row of the share panel sends.
    pub(super) share_picks: Vec<Vec<CallMessage>>,
    /// What each sound switch of the share panel sends.
    pub(super) share_switches: Vec<CallMessage>,
    /// The applications a window's sound may be picked from.
    pub(super) apps: Vec<screens::SoundApp>,
    /// Whose shared screen's sound the popover is about.
    pub(super) sound_user: Option<MemberId>,
    /// What each card of the picker is.
    pub(super) sources: Vec<screens::SourceKey>,
    /// What the way back into an ended call sends.
    pub(super) again: Option<WindowMessage>,
    /// The volume moved last, kept for the next run once its slider lets go.
    pub(super) pending: std::cell::Cell<Option<(PlaceId, MemberId, choices::Audio, u16)>>,
    /// Every model the views hold.
    pub(super) models: Models,
}

impl Kept {
    /// Nothing shown yet.
    pub(super) fn new() -> Kept {
        Kept {
            place: None,
            calling: None,
            acts: Vec::new(),
            devices: [Vec::new(), Vec::new()],
            sounds: Vec::new(),
            share_picks: Vec::new(),
            share_switches: Vec::new(),
            apps: Vec::new(),
            sound_user: None,
            sources: Vec::new(),
            again: None,
            pending: std::cell::Cell::new(None),
            models: Models::new(),
        }
    }

    /// The model of the tools of the card at `at`, made when the call first has so many cards.
    pub(super) fn tools_at(&mut self, at: usize) -> Rc<VecModel<ToolView>> {
        while self.models.tools.len() <= at {
            self.models.tools.push(Rc::default());
        }
        self.models.tools[at].clone()
    }
}

pub(super) use super::said::{rgb, said};

/// How severe a status line is, as the front end colours it.
pub(super) fn tone(status: design::Status) -> StatTone {
    match status {
        design::Status::Success => StatTone::Success,
        design::Status::Warning => StatTone::Warning,
        design::Status::Danger => StatTone::Danger,
        design::Status::Info => StatTone::Plain,
    }
}

/// A round control with these looks, pressing nothing until `enabled`.
fn button(glyph: Glyph, control: CallControl, label: &str, enabled: bool) -> CallButtonView {
    CallButtonView {
        glyph,
        control,
        label: said(label),
        fault: SharedString::default(),
        enabled,
        arrow: SharedString::default(),
        arrow_open: false,
        open: false,
    }
}

/// Mute and deafen as `call` has them: the icon says how things are, the label what a press does.
fn toggles(ctx: &Ctx<'_>) -> [CallButtonView; 2] {
    let (call, words) = (ctx.call, ctx.words);
    let state = call.state();
    // Deafening silences the microphone too, so a deafened account's microphone is shown off.
    let muted = state.mic_muted || state.deafened;
    let joined = call.joined();
    let mut mute = button(
        if muted { Glyph::MicOff } else { Glyph::Mic },
        if muted { CallControl::Off } else { CallControl::Rest },
        &words.phrase(if muted { Phrase::UnmuteMic } else { Phrase::MuteMic }),
        joined,
    );
    // Held, the icon still says the person's own mute, which is theirs to change; the ground says the hold.
    if call.held() {
        mute.label = said(words.phrase(Phrase::HeldTip));
        mute.control = CallControl::Off;
    }
    if let Some(failed) = call.fault(Device::Microphone) {
        mute.fault = said(words.say(failed));
        mute.control = CallControl::Failed;
    }
    mute.arrow = said(words.phrase(Phrase::DeviceMenu));
    mute.arrow_open = call.open() == Some(Over::Devices);
    let deafen = button(
        if state.deafened { Glyph::HeadphonesOff } else { Glyph::Headphones },
        if state.deafened { CallControl::Off } else { CallControl::Rest },
        &words.phrase(if state.deafened { Phrase::UndeafenSelf } else { Phrase::DeafenSelf }),
        joined,
    );
    [mute, deafen]
}

/// The camera button: tinted while the camera is on, dimmed with why where this account may not use one.
fn camera(ctx: &Ctx<'_>) -> CallButtonView {
    let (place, call, words) = (ctx.place, ctx.call, ctx.words);
    let can = place.can_camera();
    let on = *place.own_camera() != OwnCamera::Off;
    let (said_by, glyph, control) = if on {
        (Phrase::StopCamera, Glyph::Video, CallControl::Live)
    } else {
        (can.why_not().unwrap_or(Phrase::TurnOnCamera), Glyph::VideoOff, CallControl::Rest)
    };
    let mut view = button(glyph, control, &words.phrase(said_by), (on || can == CanCamera::Yes) && call.joined());
    if let Some(failed) = call.fault(Device::Camera) {
        view.fault = said(words.say(failed));
        view.control = CallControl::Failed;
    }
    view
}

/// The share button, in the bar or the pane: it opens the panel that picks a screen, or stops the share. Where this
/// account cannot share it is dimmed and its tooltip says why.
pub(super) fn share(ctx: &Ctx<'_>) -> CallButtonView {
    let (place, call, words) = (ctx.place, ctx.call, ctx.words);
    let sharing = *call.sending() != Sending::No;
    let can = place.can_share();
    let (said_by, glyph, control) = if sharing {
        (Phrase::StopSharing, Glyph::ScreenShareOff, CallControl::Live)
    } else {
        (can.why_not().unwrap_or(Phrase::ShareScreen), Glyph::ScreenShare, CallControl::Rest)
    };
    let mut view = button(glyph, control, &words.phrase(said_by), (sharing || can == Can::Yes) && call.joined());
    if let Some(failed) = call.fault(Device::Share) {
        view.fault = said(words.say(failed));
        view.control = CallControl::Failed;
    }
    view.open = !sharing && call.open() == Some(Over::Share);
    view
}

/// The call bar, which shows while the call is live.
fn bar(ctx: &Ctx<'_>) -> CallBarView {
    let [mute, deafen] = toggles(ctx);
    let mut leave =
        button(Glyph::PhoneOff, CallControl::Leave, &ctx.words.phrase(Phrase::LeaveTheCall), !ctx.call.leaving());
    leave.open = false;
    CallBarView { shown: ctx.call.live(), mute, deafen, camera: camera(ctx), share: share(ctx), leave }
}

/// What a call that ended says, and the ways on.
fn end(ctx: &Ctx<'_>, kept: &mut Kept, card: &screens::EndCard) -> EndView {
    kept.again = card.way_back.map(|_| {
        WindowMessage::At(
            ctx.place.id(),
            screens::PlaceMessage::Lobby(screens::LobbyMessage::Join(ctx.call.channel.id.clone())),
        )
    });
    EndView {
        title: said(ctx.words.say(&card.title)),
        body: said(ctx.words.say(&card.body)),
        again: card.way_back.map(|way| said(ctx.words.phrase(way.phrase()))).unwrap_or_default(),
        back: said(ctx.words.phrase(Phrase::BackToChannels)),
        leaving: ctx.call.leaving(),
    }
}

/// What is open over the page, of what the page draws.
fn over(call: &Call) -> OverShows {
    match call.open() {
        None | Some(Over::Connection | Over::Sources) => OverShows::None,
        Some(Over::Devices) => OverShows::Devices,
        Some(Over::Share) => OverShows::Share,
        Some(Over::Picture) => OverShows::Picture,
        Some(Over::OwnPicture) => OverShows::OwnPicture,
        Some(Over::OwnCamera) => OverShows::OwnCamera,
        Some(Over::ShareSound) => {
            if call.share_sound().is_some() {
                OverShows::ShareSound
            } else {
                OverShows::None
            }
        }
        Some(Over::Audio) => OverShows::Audio,
        Some(Over::View) => OverShows::View,
    }
}

/// What the call's page shows of `ctx`'s call, its cards put in `kept`.
fn page(
    ctx: &Ctx<'_>,
    kept: &mut Kept,
    pictures: &mut crate::picture::Pictures,
    cards: &mut Vec<CardView>,
) -> CallView {
    let (place, call, words) = (ctx.place, ctx.call, ctx.words);
    let view = call.view();
    let line = StateLine::of(place);
    let mut shows = CallShows::Stage;
    let mut ended = EndView::default();
    kept.again = None;
    if let Some(card) = call.end_card(place.grants()) {
        shows = CallShows::Ended;
        ended = end(ctx, kept, &card);
    } else if !call.joined() {
        shows = CallShows::Joining;
    }
    if shows == CallShows::Stage {
        *cards = call_cards::cards(ctx, kept, pictures);
    }
    let pinned = call
        .pinned()
        .and_then(|pinned| call.cards().iter().position(|card| card.pin().as_ref() == Some(pinned)))
        .and_then(|at| i32::try_from(at).ok());
    let strip = design::STRIP_TILE;
    let about = cards.iter().position(|card| card.about_open).and_then(|at| i32::try_from(at).ok());
    CallView {
        shows,
        channel: said(call.channel.name.as_str()),
        channels: said(words.phrase(Phrase::ShowChannelsButton)),
        joining: said(words.phrase(Phrase::JoiningCall)),
        end: ended,
        line: StateLineView {
            shown: line.is_some(),
            tone: line.as_ref().map(|line| tone(line.kind)).unwrap_or(StatTone::Plain),
            said: line.as_ref().map(|line| said(words.say(&line.said))).unwrap_or_default(),
        },
        bar: bar(ctx),
        bar_room: ctx.px(screens::frame::bar_room(view.controls)),
        bar_always: view.controls == choices::Controls::Always,
        bar_held: call.bar_held(),
        pinned_shown: pinned.is_some(),
        pinned: pinned.unwrap_or_default(),
        about_shown: about.is_some(),
        about: about.unwrap_or_default(),
        strip_tall: call.strip(Stage::Tall) == Strip::Shown,
        strip_short: call.strip(Stage::Short) == Strip::Shown,
        strip_width: ctx.px(strip.0),
        strip_height: ctx.px(strip.1),
        hide_strip: said(words.phrase(Phrase::HideStrip)),
        show_strip: said(words.phrase(Phrase::ShowStrip)),
        over: over(call),
    }
}

/// Shows the call of `window`: its page where the content is the call, and the layers and the pane's panel of the call
/// that is live.
pub(super) fn show(window: &Window, ui: &AppWindow, held: &Held) {
    let global = ui.global::<Calls<'_>>();
    let mut kept = held.call.borrow_mut();
    let mut pictures = held.pictures.borrow_mut();
    let (look, zoom, words) = (held.look.get(), held.zoom.get(), window.words());
    let on_page = matches!(super::frame::content(window), crate::ContentShows::Call);
    let page_place = window.open().filter(|_| on_page);
    let live = window.places().iter().find(|place| place.calling());
    kept.place = page_place.map(Place::id);
    kept.calling = live.map(|place| (place.id(), window.open().is_none_or(|open| open.id() != place.id())));
    let mut cards = Vec::new();
    let mut view = CallView::default();
    if let Some((place, call)) = page_place.and_then(|place| place.call().map(|call| (place, call))) {
        let ctx = Ctx { window, place, call, words, look, zoom };
        view = page(&ctx, &mut kept, &mut pictures, &mut cards);
        let (devices, audio, options, share, info, sound) = call_panels::over_page(&ctx, &mut kept, &mut pictures);
        update(&global.get_devices(), devices, |now| global.set_devices(now));
        update(&global.get_audio(), audio, |now| global.set_audio(now));
        update(&global.get_options(), options, |now| global.set_options(now));
        update(&global.get_share(), share, |now| global.set_share(now));
        update(&global.get_info(), info, |now| global.set_info(now));
        update(&global.get_sound(), sound, |now| global.set_sound(now));
    } else {
        kept.acts.clear();
        kept.again = None;
    }
    update(&global.get_view(), view, |now| global.set_view(now));
    rows(&kept.models.cards, cards);
    let model = ModelRc::from(kept.models.cards.clone());
    if global.get_cards() != model {
        global.set_cards(model);
    }
    // The layers and the pane's panel are about the live call, whichever page shows.
    let (stats, sources, panel) =
        match live.and_then(|place| place.call().filter(|call| call.live()).map(|call| (place, call))) {
            Some((place, call)) => {
                let ctx = Ctx { window, place, call, words, look, zoom };
                call_panels::over_window(&ctx, &mut kept, &mut pictures)
            }
            None => (StatsView::default(), SourcesView::default(), CallPanelView::default()),
        };
    update(&global.get_stats(), stats, |now| global.set_stats(now));
    update(&global.get_sources(), sources, |now| global.set_sources(now));
    update(&global.get_panel(), panel, |now| global.set_panel(now));
}

/// What a press on `what` sends.
fn did(held: &Held, what: CallDid) -> Option<WindowMessage> {
    let kept = held.call.borrow();
    let at = |message: CallMessage| kept.place.map(|id| WindowMessage::At(id, screens::PlaceMessage::Call(message)));
    let live =
        |message: CallMessage| kept.calling.map(|(id, _)| WindowMessage::At(id, screens::PlaceMessage::Call(message)));
    match what {
        CallDid::Mute => at(CallMessage::ToggleMute),
        CallDid::MuteArrow => at(CallMessage::Devices),
        CallDid::Deafen => at(CallMessage::ToggleDeafen),
        CallDid::Camera => at(CallMessage::ToggleCamera),
        CallDid::Share => at(CallMessage::ToggleShare),
        CallDid::Leave | CallDid::EndBack => at(CallMessage::Leave),
        CallDid::CloseOver => live(CallMessage::CloseOver),
        CallDid::ShareChoose => at(CallMessage::ChooseScreen),
        CallDid::SourceShare => live(CallMessage::ShareSource),
        CallDid::EndAgain => kept.again.clone(),
        CallDid::Stats => match kept.calling {
            Some((id, true)) => Some(WindowMessage::Open(id)),
            Some((id, false)) => Some(WindowMessage::At(id, screens::PlaceMessage::Call(CallMessage::Stats))),
            None => None,
        },
        CallDid::PanelShare => kept.calling.map(|(id, _)| WindowMessage::PaneShare(id)),
        CallDid::PanelLeave => live(CallMessage::Leave),
        CallDid::OpenCall => Some(WindowMessage::Float(screens::FloatMessage::GoToCall)),
        CallDid::SoundMute => {
            kept.sound_user.clone().and_then(|user| at(CallMessage::MuteForMe(user, choices::Audio::Share)))
        }
        CallDid::VolumeRest => rested(held),
        CallDid::Channels => Some(WindowMessage::ToggleChannels),
    }
}

/// A volume moved: it plays at once, and is kept for the next run once the slider lets go.
pub(super) fn moved(held: &Held, send: &Send, id: PlaceId, user: MemberId, audio: choices::Audio, percent: u16) {
    let percent = percent.min(100);
    send(WindowMessage::At(id, screens::PlaceMessage::Call(CallMessage::Volume(user.clone(), audio, percent))));
    held.call.borrow().pending.set(Some((id, user, audio, percent)));
}

/// A volume's slider let go: the volume it rests at, kept for the next run.
pub(super) fn rested(held: &Held) -> Option<WindowMessage> {
    let (id, user, audio, percent) = held.call.borrow().pending.take()?;
    Some(WindowMessage::At(id, screens::PlaceMessage::Call(CallMessage::KeepVolume(user, audio, percent))))
}

/// Every callback of the call.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Calls<'_>>();
    global.set_covered_at_least(screens::COVERED_AT_LEAST);
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |what| {
        if let Some(message) = did(&kept, what) {
            sent(message);
        }
    });
    let kept = held.clone();
    global.on_grid(move |count, width, height| {
        let zoom = kept.zoom.get();
        let laid = screens::grid(
            usize::try_from(count).unwrap_or_default(),
            unzoomed(width, zoom),
            unzoomed(height, zoom),
            design::Space::M.px(),
            design::TILE_LEAST,
        );
        match laid {
            Some(grid) => GridView {
                columns: i32::try_from(grid.columns).unwrap_or(1),
                rows: i32::try_from(grid.rows).unwrap_or(1),
                tile_width: grid.tile.0 * zoom,
                tile_height: grid.tile.1 * zoom,
                fits: grid.fits,
            },
            None => GridView { columns: 1, rows: 0, tile_width: 0.0, tile_height: 0.0, fits: true },
        }
    });
    let kept = held.clone();
    global.on_cell(move |count, index, width, height| {
        let zoom = kept.zoom.get();
        let space = (unzoomed(width, zoom), unzoomed(height, zoom));
        let gap = design::Space::M.px();
        let at = screens::grid(usize::try_from(count).unwrap_or_default(), space.0, space.1, gap, design::TILE_LEAST)
            .map_or((0.0, 0.0), |grid| grid.origin(usize::try_from(index).unwrap_or_default(), gap, space));
        CellView { x: at.0 * zoom, y: at.1 * zoom }
    });
    let kept = held.clone();
    global.on_stage_tall(move |height| Stage::of(unzoomed(height, kept.zoom.get())) == Stage::Tall);
    let (sent, kept) = (send.clone(), held.clone());
    global.on_toggle_strip(move |height| {
        let stage = Stage::of(unzoomed(height, kept.zoom.get()));
        if let Some(id) = kept.call.borrow().place {
            sent(WindowMessage::At(id, screens::PlaceMessage::Call(CallMessage::ToggleStrip(stage))));
        }
    });
    call_panels::wire(&global, send, held);
    cards(&global, send, held);
}

/// The callbacks of the cards.
fn cards(global: &Calls<'_>, send: &Send, held: &Rc<Held>) {
    let (sent, kept) = (send.clone(), held.clone());
    global.on_card_tool(move |card, tool| {
        let message = kept
            .call
            .borrow()
            .acts
            .get(usize::try_from(card).unwrap_or(usize::MAX))
            .and_then(|acts| acts.tools.get(usize::try_from(tool).unwrap_or(usize::MAX)).cloned());
        if let Some(message) = message {
            sent(message);
        }
    });
    let by = |pick: fn(&Acts) -> Option<WindowMessage>| {
        let (sent, kept) = (send.clone(), held.clone());
        move |card: i32| {
            let message = kept.call.borrow().acts.get(usize::try_from(card).unwrap_or(usize::MAX)).and_then(pick);
            if let Some(message) = message {
                sent(message);
            }
        }
    };
    global.on_card_menu(by(|acts| acts.menu.clone()));
    global.on_card_full(by(|acts| acts.full.clone()));
    global.on_card_resume(by(|acts| acts.resume.clone()));
    global.on_card_stop(by(|acts| acts.stop.clone()));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_card_wheel(move |card, notches, x, y, width, height| {
        let zoom = kept.zoom.get();
        let screen = {
            let kept = kept.call.borrow();
            kept.place
                .zip(kept.acts.get(usize::try_from(card).unwrap_or(usize::MAX)).and_then(|acts| acts.screen.clone()))
        };
        if let Some((id, _)) = screen {
            let notches = i8::try_from(notches.clamp(-8, 8)).unwrap_or_default();
            sent(WindowMessage::At(
                id,
                screens::PlaceMessage::Call(CallMessage::ZoomWheel {
                    notches,
                    at: (unzoomed(x, zoom), unzoomed(y, zoom)),
                    area: (unzoomed(width, zoom), unzoomed(height, zoom)),
                }),
            ));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_card_pan(move |card, dx, dy, width, height| {
        let zoom = kept.zoom.get();
        let screen = {
            let kept = kept.call.borrow();
            kept.place
                .zip(kept.acts.get(usize::try_from(card).unwrap_or(usize::MAX)).and_then(|acts| acts.screen.clone()))
        };
        if let Some((id, _)) = screen {
            sent(WindowMessage::At(
                id,
                screens::PlaceMessage::Call(CallMessage::Pan {
                    by: (unzoomed(dx, zoom), unzoomed(dy, zoom)),
                    area: (unzoomed(width, zoom), unzoomed(height, zoom)),
                }),
            ));
        }
    });
}
