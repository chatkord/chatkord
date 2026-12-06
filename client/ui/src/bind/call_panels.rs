//! What hangs over the call: the device menu, Audio controls, Voice options, the share panel, the popovers about a
//! picture and a sound, and the window's own layers: the connection's popover, our own picker and the pane's panel.

use super::call::{Ctx, Kept, moved, said, tone};
use super::call_cards;
use super::{Held, rows};
use crate::picture::{Painted, Pictures};
use crate::{
    AppView, AudioView, Call as Calls, CallButtonView, CallControl, CallPanelView, ChoiceRowView, DeviceSectionView,
    DevicesView, GraphView, InfoLineView, InfoView, LineKind, MenuChoice, MinuteMark, Opens, OptionsView, OwnStats,
    RateView, ShareSwitchView, ShareView, SoundRowView, SoundView, SourceCardView, SourcesView, StatColumn, StatRow,
    StatTone, StatsView, SwitchRowView, VolumeView,
};
use choices::{Bounded, Ceiling, Codec, FrameRate, Kbits, PresetOrCustom, QualityPick, Resolution};
use proto::video::Video;
use screens::{About, CallMessage, Card, Over, OwnVideo, Place, PlaceMessage, Received, Route, WindowMessage};
use slint::{ModelRc, SharedString};
use std::fmt::Write as _;
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What is true of a picture, as the front end draws a line of it.
fn line_kind(kind: screens::LineKind) -> LineKind {
    match kind {
        screens::LineKind::Size => LineKind::Size,
        screens::LineKind::Hardware => LineKind::Hardware,
        screens::LineKind::Software => LineKind::Software,
        screens::LineKind::Sound => LineKind::Sound,
        screens::LineKind::NoSound => LineKind::NoSound,
        screens::LineKind::Warning => LineKind::Warning,
        screens::LineKind::Info => LineKind::Info,
        screens::LineKind::Detail => LineKind::Detail,
    }
}

/// How loud `user_id`'s `audio` plays at `place`, its slider named `slider`.
pub(super) fn volume(
    place: &Place,
    words: &words::Words,
    user_id: &terms::MemberId,
    audio: choices::Audio,
    slider: String,
) -> VolumeView {
    let volume = place.volumes().of(user_id, audio);
    let percent = u16::from(volume.percent());
    VolumeView {
        percent: f32::from(percent),
        figure: said(words.percent(percent)),
        muted: volume.silent(),
        mute_label: said(words.phrase(if volume.silent() { Phrase::UnmuteForMe } else { Phrase::MuteForMe })),
        slider_label: said(slider),
    }
}

/// The menu of microphones and speakers, the ones in use ticked.
fn devices(ctx: &Ctx<'_>, kept: &mut Kept) -> DevicesView {
    let Some(sound) = ctx.call.sound() else { return DevicesView::default() };
    let words = ctx.words;
    let choice = |each: &screens::DeviceOption| MenuChoice {
        label: said(&each.name),
        note: each.note.as_deref().map(said).unwrap_or_default(),
        chosen: each.ticked(),
        danger: false,
        ..MenuChoice::default()
    };
    let microphones = sound.microphone_options(None, words);
    let speakers = sound.speaker_options(None, words);
    kept.devices = [
        microphones.iter().map(|each| each.asked.clone()).collect(),
        speakers.iter().map(|each| each.asked.clone()).collect(),
    ];
    let models = &kept.models;
    rows(&models.microphones, microphones.iter().map(choice));
    rows(&models.speakers, speakers.iter().map(choice));
    rows(
        &models.sections,
        [
            DeviceSectionView {
                heading: said(words.phrase(Phrase::Microphone)),
                rows: ModelRc::from(models.microphones.clone()),
            },
            DeviceSectionView {
                heading: said(words.phrase(Phrase::Speaker)),
                rows: ModelRc::from(models.speakers.clone()),
            },
        ],
    );
    DevicesView { title: said(words.phrase(Phrase::DeviceMenu)), sections: ModelRc::from(models.sections.clone()) }
}

/// Audio controls: every sound in the call but this account's own, each with its volume.
fn audio(ctx: &Ctx<'_>, kept: &mut Kept, pictures: &mut Pictures) -> AudioView {
    let (call, words) = (ctx.call, ctx.words);
    let mut sounds = Vec::new();
    let mut shown = Vec::new();
    for (tile, audio) in call.sounds() {
        let Some(user_id) = tile.user_id.as_ref() else { continue };
        let named = match audio {
            choices::Audio::Voice => tile.name.clone(),
            choices::Audio::Share => words.say(&Sentence::SoundFromScreen(tile.name.clone())),
        };
        let (avatar, _) = call_cards::face(ctx, tile, pictures);
        shown.push(SoundRowView {
            avatar,
            name: said(&tile.name),
            share: audio == choices::Audio::Share,
            volume: volume(ctx.place, words, user_id, audio, named),
        });
        sounds.push((user_id.clone(), audio));
    }
    kept.sounds = sounds;
    rows(&kept.models.sounds, shown);
    AudioView {
        title: said(words.phrase(Phrase::AudioControls)),
        empty: said(words.phrase(Phrase::AudioControlsEmpty)),
        rows: ModelRc::from(kept.models.sounds.clone()),
    }
}

/// Whether a switch of the Voice options is on in a view.
type Switched = fn(&choices::CallView) -> bool;

/// The call's Voice options in their order: each switch's name, whether it is on in a view, and what flipping it picks.
const OPTIONS: [(Phrase, Switched, choices::ViewPick); 3] = [
    (Phrase::HidePeople, |view| view.people == choices::People::Pictured, choices::ViewPick::People),
    (Phrase::AlwaysShowControls, |view| view.controls == choices::Controls::Always, choices::ViewPick::Controls),
    (Phrase::HideOwnShare, |view| view.own_share == choices::OwnShare::Hidden, choices::ViewPick::OwnShare),
];

/// The call's Voice options: how this device draws the call.
fn options(ctx: &Ctx<'_>, kept: &mut Kept) -> OptionsView {
    let (view, words) = (ctx.window.look().call, ctx.words);
    rows(
        &kept.models.options,
        OPTIONS.map(|(name, on, _)| SwitchRowView { name: said(words.phrase(name)), on: on(&view) }),
    );
    OptionsView { title: said(words.phrase(Phrase::VoiceOptions)), rows: ModelRc::from(kept.models.options.clone()) }
}

/// The slider's step of a custom rate.
fn step(kbits: Kbits) -> f32 {
    u16::try_from(kbits.position()).map(f32::from).unwrap_or(f32::MAX)
}

/// The panel that offers to pick a screen: how the share goes out.
fn share_panel(ctx: &Ctx<'_>, kept: &mut Kept) -> ShareView {
    let (call, words) = (ctx.call, ctx.words);
    let (quality, encoders) = (call.quality(), ctx.window.encoders());
    let pick = |pick: QualityPick| CallMessage::Quality(pick);
    let mut picks: Vec<Vec<CallMessage>> = Vec::new();
    let mut shown: Vec<(String, Vec<String>, usize, String, bool)> = Vec::new();

    shown.push((
        words.phrase(Phrase::ShareResolution).into_owned(),
        Resolution::ALL.iter().map(|size| words.resolution(*size)).collect(),
        Resolution::ALL.iter().position(|size| *size == quality.resolution).unwrap_or_default(),
        String::new(),
        false,
    ));
    picks.push(Resolution::ALL.iter().map(|size| pick(QualityPick::Resolution(*size))).collect());

    shown.push((
        words.phrase(Phrase::ShareFrameRate).into_owned(),
        FrameRate::ALL.iter().map(|rate| words.frame_rate(*rate)).collect(),
        FrameRate::ALL.iter().position(|rate| *rate == quality.frame_rate).unwrap_or_default(),
        String::new(),
        false,
    ));
    picks.push(FrameRate::ALL.iter().map(|rate| pick(QualityPick::FrameRate(*rate))).collect());

    // The presets, the least first, then Custom.
    let mut labels: Vec<String> = Ceiling::ALL.iter().map(|ceiling| words.ceiling(*ceiling)).collect();
    labels.push(words.phrase(Phrase::Custom).into_owned());
    let chosen = match call.rate() {
        PresetOrCustom::Preset(ceiling) => Ceiling::ALL.iter().position(|preset| preset == ceiling).unwrap_or_default(),
        PresetOrCustom::Custom(_) => Ceiling::ALL.len(),
    };
    shown.push((words.phrase(Phrase::ShareBitrateHeading).into_owned(), labels, chosen, String::new(), true));
    picks.push(
        Ceiling::ALL
            .iter()
            .map(|ceiling| pick(QualityPick::Ceiling(*ceiling)))
            .chain([CallMessage::Rate(screens::RateMessage::Custom)])
            .collect(),
    );

    let codecs = Codec::offered(encoders);
    let sent = quality.codec_on(encoders);
    let encoded = sent.encoded_on(encoders).map(|on| match on {
        choices::EncodesOn::GraphicsCard => words.phrase(Phrase::HardwareEncoded).into_owned(),
        choices::EncodesOn::UntestedCard => {
            format!("{}, {}", words.phrase(Phrase::HardwareEncoded), words.phrase(Phrase::Untested))
        }
        choices::EncodesOn::Processor => words.phrase(Phrase::SoftwareEncoded).into_owned(),
    });
    shown.push((
        words.phrase(Phrase::ShareCodec).into_owned(),
        codecs.iter().map(|codec| codec.label().to_string()).collect(),
        codecs.iter().position(|codec| *codec == sent).unwrap_or_default(),
        encoded.unwrap_or_default(),
        false,
    ));
    picks.push(codecs.iter().map(|codec| pick(QualityPick::Codec(*codec))).collect());
    kept.share_picks = picks;

    let mut views = Vec::new();
    for (at, (name, labels, chosen, hint, follows)) in shown.into_iter().enumerate() {
        if let Some(model) = kept.models.choices.get(at) {
            rows(
                model,
                labels.iter().enumerate().map(|(place, label)| crate::MenuChoice {
                    label: said(label),
                    chosen: place == chosen,
                    ..MenuChoice::default()
                }),
            );
            views.push(ChoiceRowView {
                name: said(name),
                labels: ModelRc::from(model.clone()),
                hint: said(hint),
                rate_follows: follows,
            });
        }
    }
    rows(&kept.models.choice_rows, views);

    kept.share_switches = vec![
        pick(QualityPick::ScreenSound(!quality.sound.screen)),
        pick(QualityPick::WindowSound(!quality.sound.window)),
    ];
    rows(
        &kept.models.switches,
        [
            ShareSwitchView {
                name: said(words.phrase(Phrase::ShareScreenSound)),
                hint: said(words.phrase(Phrase::ShareScreenSoundHint)),
                on: quality.sound.screen,
            },
            ShareSwitchView {
                name: said(words.phrase(Phrase::ShareWindowSound)),
                hint: SharedString::default(),
                on: quality.sound.window,
            },
        ],
    );

    let rate = match call.rate() {
        PresetOrCustom::Preset(_) => RateView::default(),
        PresetOrCustom::Custom(typed) => RateView {
            custom: true,
            name: said(words.phrase(Phrase::ShareRateLabel)),
            unit: said(words.phrase(Phrase::ShareRateUnit)),
            typed: said(typed),
            at: step(call.rate().slid_to()),
            most: step(Kbits::MOST),
            note: call.rate_note().map(|note| said(words.say(&note))).unwrap_or_default(),
            refused: call.rate().refused(),
        },
    };
    ShareView {
        title: said(words.phrase(Phrase::ShareToCall)),
        rows: ModelRc::from(kept.models.choice_rows.clone()),
        rate,
        switches: ModelRc::from(kept.models.switches.clone()),
        choose: said(words.phrase(Phrase::ChooseScreen)),
    }
}

/// The popover about the picture of the card whose About is open: a watched screen's as this viewer gets it, a camera's
/// or this account's own as it goes out.
fn info(ctx: &Ctx<'_>, kept: &mut Kept) -> InfoView {
    let (call, words) = (ctx.call, ctx.words);
    let mut offered = None;
    let about: Option<About> = if let Some(about) = call.about() {
        call.cards().into_iter().find_map(|card| match card {
            Card::Screen { sharer, user_id, received: Received::Playing(shown) } if user_id == about => {
                Some(About::watched(shown, &sharer.name, words))
            }
            Card::Person(_) | Card::OwnScreen(_) | Card::Screen { .. } => None,
        })
    } else if call.open() == Some(Over::OwnCamera) {
        call.own_camera_about(words)
    } else if call.open() == Some(Over::OwnPicture) {
        offered = call.own_sound_apps();
        call.own_about(words)
    } else {
        None
    };
    let Some(about) = about else { return InfoView::default() };
    let lines = about.lines(words);
    let after = lines
        .iter()
        .position(|line| matches!(line.kind, screens::LineKind::Sound | screens::LineKind::NoSound))
        .unwrap_or(lines.len());
    rows(
        &kept.models.lines,
        lines.iter().map(|line| InfoLineView { kind: line_kind(line.kind), said: said(&line.said) }),
    );
    let (apps, picked) = match offered {
        Some((apps, picked)) => (apps.to_vec(), picked.map(str::to_string)),
        None => (Vec::new(), None),
    };
    rows(
        &kept.models.apps,
        apps.iter().map(|app| AppView { name: said(&app.name), picked: picked.as_deref() == Some(app.name.as_str()) }),
    );
    kept.apps = apps;
    InfoView {
        title: said(&about.title),
        lines: ModelRc::from(kept.models.lines.clone()),
        apps_title: if kept.apps.is_empty() {
            SharedString::default()
        } else {
            said(words.phrase(Phrase::PickSoundApp))
        },
        apps: ModelRc::from(kept.models.apps.clone()),
        apps_after: i32::try_from(after).unwrap_or(i32::MAX),
    }
}

/// The popover of how loud the sound of a shared screen plays here.
fn sound(ctx: &Ctx<'_>, kept: &mut Kept) -> SoundView {
    let Some(user_id) = ctx.call.share_sound() else {
        kept.sound_user = None;
        return SoundView::default();
    };
    let Some(tile) = ctx.call.tiles().iter().find(|tile| tile.user_id.as_ref() == Some(user_id)) else {
        return SoundView::default();
    };
    kept.sound_user = Some(user_id.clone());
    let title = ctx.words.say(&Sentence::SoundFromScreen(tile.name.clone()));
    SoundView {
        title: said(title),
        volume: volume(
            ctx.place,
            ctx.words,
            user_id,
            choices::Audio::Share,
            ctx.words.phrase(Phrase::Volume).into_owned(),
        ),
    }
}

/// What the page's popovers show, each only while it is the one open.
pub(super) fn over_page(
    ctx: &Ctx<'_>,
    kept: &mut Kept,
    pictures: &mut Pictures,
) -> (DevicesView, AudioView, OptionsView, ShareView, InfoView, SoundView) {
    let open = ctx.call.open();
    (
        if open == Some(Over::Devices) { devices(ctx, kept) } else { DevicesView::default() },
        if open == Some(Over::Audio) { audio(ctx, kept, pictures) } else { AudioView::default() },
        if open == Some(Over::View) { options(ctx, kept) } else { OptionsView::default() },
        if open == Some(Over::Share) { share_panel(ctx, kept) } else { ShareView::default() },
        if matches!(open, Some(Over::Picture | Over::OwnPicture | Over::OwnCamera)) {
            info(ctx, kept)
        } else {
            InfoView::default()
        },
        if open == Some(Over::ShareSound) { sound(ctx, kept) } else { SoundView::default() },
    )
}

/// A name and its figure, in `tone`.
fn figure(ctx: &Ctx<'_>, name: Phrase, value: String, tone: StatTone) -> StatRow {
    StatRow { name: said(ctx.words.phrase(name)), value: said(value), tone, dot: false }
}

/// A direction's rows: its rate and packets, then its round trip when it is shown, then what was lost when any was.
fn flow(
    ctx: &Ctx<'_>,
    flow: &screens::Flow,
    round_trip: Option<Option<std::time::Duration>>,
    lost: u64,
) -> Vec<StatRow> {
    let words = ctx.words;
    let mut rows = vec![
        figure(ctx, Phrase::StatsRate, words.rate(flow.bits_per_second), StatTone::Plain),
        figure(ctx, Phrase::StatsPackets, words.count(flow.packets), StatTone::Plain),
    ];
    if let Some(round_trip) = round_trip {
        rows.push(figure(ctx, Phrase::StatsRoundTrip, words.millis(round_trip), StatTone::Plain));
    }
    if lost > 0 {
        rows.push(figure(ctx, Phrase::StatsLost, words.count(lost), StatTone::Danger));
    }
    rows
}

/// The share picker's tabs in the order they stand, each with its name.
const SOURCE_TABS: [(screens::SourcesTab, Phrase); 2] = [
    (screens::SourcesTab::Screens, Phrase::PickScreens),
    (screens::SourcesTab::Applications, Phrase::PickApplications),
];

/// The box the graph's path commands are written in: across, and high.
const GRAPH_BOX: (f32, f32) = (1000.0, 100.0);

/// The round trips of the last minutes as lines in [`GRAPH_BOX`], the scale's top at its top.
fn graph(ctx: &Ctx<'_>, trips: &screens::RoundTrips, kept: &mut Kept) -> GraphView {
    let words = ctx.words;
    let (graph, trace) = (trips.graph(), design::ROUND_TRIP_TRACE);
    let (across, high) = GRAPH_BOX;
    let mut commands = String::new();
    for line in &graph.lines {
        for (at, point) in line.iter().enumerate() {
            let (x, y) = (point.x * across, (1.0 - point.y) * high);
            let _ = write!(commands, "{} {x:.2} {y:.2} ", if at == 0 { 'M' } else { 'L' });
            // A lone point is a dot: the round caps draw it.
            if line.len() == 1 {
                let _ = write!(commands, "L {x:.2} {y:.2} ");
            }
        }
    }
    let number = |time: std::time::Duration| words.count(u64::try_from(time.as_millis()).unwrap_or(u64::MAX));
    rows(
        &kept.models.minutes,
        graph.minutes.iter().map(|minute| MinuteMark {
            x: minute.x,
            word: match minute.ago {
                0 => said(words.phrase(Phrase::StatsNow)),
                ago => said(words.say(&Sentence::MinutesAgo(ago))),
            },
            latest: minute.ago == 0,
        }),
    );
    GraphView {
        commands: said(commands),
        box_width: across,
        box_height: high,
        top: said(number(graph.top)),
        middle: said(number(graph.half())),
        zero: said(number(std::time::Duration::ZERO)),
        minutes: ModelRc::from(kept.models.minutes.clone()),
        plot: ctx.px(trace.plot),
        stroke: ctx.px(trace.stroke),
        scale: ctx.px(trace.scale),
        marks: ctx.px(trace.marks),
    }
}

/// What this account's own share or camera is doing: how it is coded, encoded and sent, and what holds it back.
fn own(ctx: &Ctx<'_>, own: OwnVideo<'_>, kept: &mut Kept) -> OwnStats {
    let words = ctx.words;
    let heading = |video| {
        words.phrase(match video {
            Video::Screen => Phrase::StatsYourShare,
            Video::Camera => Phrase::StatsYourCamera,
        })
    };
    let (tabs, tab, head, outgoing, watch) = match own {
        OwnVideo::Alone(video, outgoing, watch) => (Vec::new(), 0, heading(video).into_owned(), outgoing, watch),
        OwnVideo::Tabbed { shown, outgoing, watch } => (
            vec![heading(Video::Screen).into_owned(), heading(Video::Camera).into_owned()],
            usize::from(shown == Video::Camera),
            String::new(),
            outgoing,
            watch,
        ),
    };
    let encoder = StatRow {
        name: said(words.phrase(Phrase::StatsEncoder)),
        value: said(screens::encoder_row(&outgoing.encoder, words)),
        tone: match outgoing.encoder {
            Route::Hardware { .. } | Route::UntestedHardware { .. } => StatTone::Success,
            Route::Software => StatTone::Plain,
        },
        dot: !matches!(outgoing.encoder, Route::Software),
    };
    let plain = |name, value| figure(ctx, name, value, StatTone::Plain);
    let mut shown = vec![
        plain(Phrase::StatsCodec, outgoing.codec.clone()),
        encoder,
        plain(Phrase::StatsSize, words.dimensions(outgoing.width, outgoing.height)),
    ];
    if let Some(frame_rate) = watch.frame_rate(outgoing, words) {
        shown.push(plain(Phrase::StatsFrameRate, frame_rate));
    }
    let sent = watch.rate_instead(words).unwrap_or_else(|| words.rate(outgoing.bits_per_second));
    shown.push(plain(Phrase::StatsRate, sent));
    shown.push(plain(Phrase::StatsFramesSent, words.count(outgoing.frames)));
    let key_frames = Sentence::KeyFrames { made: outgoing.key_frames_made, asked: outgoing.key_frames_asked };
    shown.push(plain(Phrase::StatsKeyFrames, words.say(&key_frames)));
    shown.push(plain(Phrase::StatsResent, words.bytes(outgoing.resent_bytes)));
    shown.push(plain(Phrase::StatsRestarts, words.count(outgoing.restarts)));
    if outgoing.limited {
        shown.push(figure(
            ctx,
            Phrase::StatsLimitedBy,
            words.phrase(Phrase::StatsBandwidth).into_owned(),
            StatTone::Warning,
        ));
    }
    rows(&kept.models.own_rows, shown);
    rows(&kept.models.own_tabs, tabs.iter().map(said));
    OwnStats {
        shown: true,
        tabs: ModelRc::from(kept.models.own_tabs.clone()),
        tab: i32::try_from(tab).unwrap_or_default(),
        tabs_label: said(words.phrase(Phrase::StatsYourVideo)),
        heading: said(head),
        rows: ModelRc::from(kept.models.own_rows.clone()),
    }
}

/// How the call's connection is: the verdict in words and colour, what is sent and heard, and what the call carried.
fn stats(ctx: &Ctx<'_>, kept: &mut Kept) -> StatsView {
    let (call, words) = (ctx.call, ctx.words);
    let health = call.health().copied().unwrap_or_default();
    let verdict = health.quality.map(|quality| (quality.status(), words.phrase(quality.word()).into_owned()));
    let alone = call.alone();
    rows(&kept.models.sending, flow(ctx, &health.sending, Some(health.round_trip.map(|trip| trip.took)), 0));
    rows(&kept.models.receiving, if alone { Vec::new() } else { flow(ctx, &health.receiving, None, health.lost) });
    rows(
        &kept.models.totals,
        [
            plain_row(words.say(&Sentence::Up(words.bytes(health.up_bytes)))),
            plain_row(words.say(&Sentence::Down(words.bytes(health.down_bytes)))),
        ],
    );
    let tone_of = verdict.as_ref().map(|(status, _)| tone(*status)).unwrap_or(StatTone::Plain);
    let graph = health.quality.map(|_| graph(ctx, call.round_trips(), kept));
    let own_stats = match call.own_video() {
        Some(video) => own(ctx, video, kept),
        None => OwnStats::default(),
    };
    StatsView {
        shown: true,
        title: said(words.phrase(Phrase::StatsTitle)),
        verdict: verdict.map(|(_, word)| said(word)).unwrap_or_default(),
        tone: tone_of,
        sending: StatColumn {
            heading: said(words.phrase(Phrase::StatsSending)),
            rows: ModelRc::from(kept.models.sending.clone()),
            note: SharedString::default(),
        },
        receiving: StatColumn {
            heading: said(words.phrase(Phrase::StatsReceiving)),
            rows: ModelRc::from(kept.models.receiving.clone()),
            note: if alone { said(words.phrase(Phrase::StatsAlone)) } else { SharedString::default() },
        },
        graphed: graph.is_some(),
        caption: said(words.say(&Sentence::RoundTripOver(screens::KEPT.as_secs() / 60))),
        graph: graph.unwrap_or_default(),
        own: own_stats,
        totals: StatColumn {
            heading: said(words.phrase(Phrase::StatsThisCall)),
            rows: ModelRc::from(kept.models.totals.clone()),
            note: SharedString::default(),
        },
    }
}

/// A row that is only its figure.
fn plain_row(value: String) -> StatRow {
    StatRow { name: SharedString::default(), value: said(value), tone: StatTone::Plain, dot: false }
}

/// Our own picker of what to share, while it is open: the cards of the open tab, their stills painted by the host.
fn sources(ctx: &Ctx<'_>, kept: &mut Kept, pictures: &mut Pictures) -> SourcesView {
    let (call, words) = (ctx.call, ctx.words);
    let Some(picker) = call.sources() else {
        kept.sources.clear();
        return SourcesView::default();
    };
    let cards = picker.cards(words);
    kept.sources = cards.iter().map(|card| card.key.clone()).collect();
    let mut slot = |painting: Option<screens::Painting>, radius| {
        painting.map(|painting| pictures.slot(&Painted::Still(painting, radius)))
    };
    let shown: Vec<SourceCardView> = cards
        .iter()
        .map(|card| {
            let still = slot(card.still, design::SOURCE_STILL_RADIUS);
            let icon = slot(card.icon, design::SOURCE_ICON_RADIUS);
            SourceCardView {
                name: said(&card.name),
                note: card.note.as_deref().map(said).unwrap_or_default(),
                selected: card.selected,
                has_still: still.is_some(),
                still: still.unwrap_or_default(),
                has_icon: icon.is_some(),
                icon: icon.unwrap_or_default(),
            }
        })
        .collect();
    rows(&kept.models.source_cards, shown);
    rows(
        &kept.models.source_tabs,
        SOURCE_TABS.map(|(tab, name)| crate::MenuChoice {
            label: said(words.phrase(name)),
            chosen: tab == picker.tab(),
            ..MenuChoice::default()
        }),
    );
    SourcesView {
        shown: true,
        title: said(words.phrase(Phrase::ChooseWhatToShare)),
        tabs: ModelRc::from(kept.models.source_tabs.clone()),
        cards: ModelRc::from(kept.models.source_cards.clone()),
        share: said(words.phrase(Phrase::ShareThis)),
        selected: picker.selected().is_some(),
        cancel: said(words.phrase(Phrase::Cancel)),
        close: said(words.phrase(Phrase::Close)),
    }
}

/// The call in the pane: where it is, the connection's bars, Share and Leave.
fn panel(ctx: &Ctx<'_>) -> CallPanelView {
    let (place, call, words) = (ctx.place, ctx.call, ctx.words);
    let open = call.open() == Some(Over::Connection);
    let status = call.health().and_then(|health| health.quality).map(screens::Quality::status);
    let control = match (status, open) {
        (Some(design::Status::Success), false) => CallControl::SignalStatusSomeSuccessOpenFalse,
        (Some(design::Status::Warning), false) => CallControl::SignalStatusSomeWarningOpenFalse,
        (Some(design::Status::Danger), false) => CallControl::SignalStatusSomeDangerOpenFalse,
        (Some(design::Status::Info) | None, false) => CallControl::SignalStatusNoneOpenFalse,
        (Some(design::Status::Success), true) => CallControl::SignalStatusSomeSuccessOpenTrue,
        (Some(design::Status::Warning), true) => CallControl::SignalStatusSomeWarningOpenTrue,
        (Some(design::Status::Danger), true) => CallControl::SignalStatusSomeDangerOpenTrue,
        (Some(design::Status::Info) | None, true) => CallControl::SignalStatusNoneOpenTrue,
    };
    let bars = CallButtonView {
        glyph: crate::Glyph::Signal,
        control,
        label: said(words.phrase(Phrase::StatsTitle)),
        fault: SharedString::default(),
        enabled: call.joined(),
        arrow: SharedString::default(),
        arrow_open: false,
        opens: if open { Opens::Open } else { Opens::Shut },
    };
    let leave = CallButtonView {
        glyph: crate::Glyph::PhoneOff,
        control: CallControl::LeaveQuiet,
        label: said(words.phrase(Phrase::LeaveTheCall)),
        fault: SharedString::default(),
        enabled: !call.leaving(),
        arrow: SharedString::default(),
        arrow_open: false,
        opens: Opens::None,
    };
    CallPanelView {
        shown: true,
        place: said(words.say(&Sentence::In(call.channel.name.clone()))),
        server: said(place.server().shown()),
        open: said(words.phrase(Phrase::OpenTheCall)),
        bars,
        share: super::call::share(ctx),
        leave,
    }
}

/// What the window's layers and the pane's panel show of the live call.
pub(super) fn over_window(
    ctx: &Ctx<'_>,
    kept: &mut Kept,
    pictures: &mut Pictures,
) -> (StatsView, SourcesView, CallPanelView) {
    let open = ctx.call.open();
    let shown_stats = if open == Some(Over::Connection) { stats(ctx, kept) } else { StatsView::default() };
    (shown_stats, sources(ctx, kept, pictures), panel(ctx))
}

/// The messages of the panels' callbacks, sent to the call's place.
pub(super) fn wire(global: &Calls<'_>, send: &crate::Send, held: &Rc<Held>) {
    let at = |held: &Held, message: CallMessage| {
        held.call.borrow().place.map(|id| WindowMessage::At(id, PlaceMessage::Call(message)))
    };
    let live = |held: &Held, message: CallMessage| {
        held.call.borrow().calling.map(|(id, _)| WindowMessage::At(id, PlaceMessage::Call(message)))
    };
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pick_device(move |section, row| {
        let picked = {
            let kept = kept.call.borrow();
            kept.devices
                .get(usize::try_from(section).unwrap_or(usize::MAX))
                .and_then(|list| list.get(usize::try_from(row).unwrap_or(usize::MAX)))
                .cloned()
        };
        if let Some(asked) = picked {
            sent(if section == 0 { WindowMessage::PickMicrophone(asked) } else { WindowMessage::PickSpeaker(asked) });
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_audio_moved(move |row, percent| {
        let heard = kept.call.borrow().sounds.get(usize::try_from(row).unwrap_or(usize::MAX)).cloned();
        let place = kept.call.borrow().place;
        if let (Some((user, audio)), Some(id)) = (heard, place) {
            moved(&kept, &sent, id, user, audio, u16::try_from(percent.max(0)).unwrap_or(100));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_audio_mute(move |row| {
        let heard = kept.call.borrow().sounds.get(usize::try_from(row).unwrap_or(usize::MAX)).cloned();
        if let Some(message) = heard.and_then(|(user, audio)| at(&kept, CallMessage::MuteForMe(user, audio))) {
            sent(message);
        }
    });
    let sent = send.clone();
    global.on_option_pick(move |row| {
        if let Some((_, _, pick)) = usize::try_from(row).ok().and_then(|at| OPTIONS.get(at)) {
            sent(WindowMessage::Look(choices::LookPick::View(*pick)));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_share_pick(move |row, choice| {
        let message = kept
            .call
            .borrow()
            .share_picks
            .get(usize::try_from(row).unwrap_or(usize::MAX))
            .and_then(|row| row.get(usize::try_from(choice).unwrap_or(usize::MAX)).cloned());
        if let Some(message) = message.and_then(|message| at(&kept, message)) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_share_switch(move |row| {
        let message = kept.call.borrow().share_switches.get(usize::try_from(row).unwrap_or(usize::MAX)).cloned();
        if let Some(message) = message.and_then(|message| at(&kept, message)) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_share_slid(move |step| {
        let step = u16::try_from(step.max(0)).unwrap_or(u16::MAX);
        if let Some(message) = at(&kept, CallMessage::Rate(screens::RateMessage::Slid(step))) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_share_typed(move |text| {
        if let Some(message) = at(&kept, CallMessage::Rate(screens::RateMessage::Typed(text.to_string()))) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_pick_app(move |row| {
        let app = kept.call.borrow().apps.get(usize::try_from(row).unwrap_or(usize::MAX)).cloned();
        if let Some(message) = app.and_then(|app| at(&kept, CallMessage::PickSoundApp(app))) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_sound_moved(move |percent| {
        let (user, place) = {
            let kept = kept.call.borrow();
            (kept.sound_user.clone(), kept.place)
        };
        if let (Some(user), Some(id)) = (user, place) {
            moved(&kept, &sent, id, user, choices::Audio::Share, u16::try_from(percent.max(0)).unwrap_or(100));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_stats_tab(move |tab| {
        let video = if tab == 0 { Video::Screen } else { Video::Camera };
        if let Some(message) = live(&kept, CallMessage::ShowOwn(video)) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_source_tab(move |tab| {
        let tab = usize::try_from(tab).ok().and_then(|at| SOURCE_TABS.get(at)).map(|(tab, _)| *tab);
        if let Some(message) = tab.and_then(|tab| live(&kept, CallMessage::SourcesTab(tab))) {
            sent(message);
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_source_select(move |card| {
        let key = kept.call.borrow().sources.get(usize::try_from(card).unwrap_or(usize::MAX)).cloned();
        if let Some(message) = key.and_then(|key| live(&kept, CallMessage::SelectSource(key))) {
            sent(message);
        }
    });
}
