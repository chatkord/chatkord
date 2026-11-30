//! Settings › Voice and video: the devices, how loud the microphone is, what it goes through, and the camera.

use super::{phrase, said};
use crate::bind::Held;
use crate::picture::Painted;
use crate::{
    AppWindow, FiguredView, MenuChoice, MeterView, OptionView, PreviewShows, PreviewView, Send, VoiceDid, VoiceSheet,
    VoiceSheetView,
};
use choices::{
    AutomaticGain, CameraRate, CameraResolution, EchoCancellation, InputGain, Mirror, NoiseGate, Picked, Suppression,
    Threshold, VoiceProcessing, on_the_meter,
};
use screens::{CameraTest, DeviceOption, Subject, VoiceProbe, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use words::{Phrase, Sentence};

const SUPPRESSIONS: [(Suppression, Phrase); 3] = [
    (Suppression::Off, Phrase::SuppressionOff),
    (Suppression::Standard, Phrase::SuppressionStandard),
    (Suppression::Rnnoise, Phrase::SuppressionRnnoise),
];

/// What the page keeps between shows: its lists' models, what picking each row asks for, and the processing the
/// sliders and switches change one field of.
pub(super) struct Models {
    notices: Rc<VecModel<crate::CalloutView>>,
    subjects: RefCell<Vec<Subject>>,
    microphones: Rc<VecModel<OptionView>>,
    speakers: Rc<VecModel<OptionView>>,
    cameras: Rc<VecModel<OptionView>>,
    asks: RefCell<Asks>,
    suppression: Rc<VecModel<MenuChoice>>,
    resolutions: Rc<VecModel<MenuChoice>>,
    rates: RefCell<Vec<CameraRate>>,
    rate_rows: Rc<VecModel<MenuChoice>>,
    processing: Cell<VoiceProcessing>,
}

/// What picking each row of the three device lists asks for.
#[derive(Default)]
struct Asks {
    microphones: Vec<Option<Picked>>,
    speakers: Vec<Option<Picked>>,
    cameras: Vec<Option<Picked>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models {
            notices: Rc::new(VecModel::default()),
            subjects: RefCell::new(Vec::new()),
            microphones: Rc::new(VecModel::default()),
            speakers: Rc::new(VecModel::default()),
            cameras: Rc::new(VecModel::default()),
            asks: RefCell::new(Asks::default()),
            suppression: Rc::new(VecModel::default()),
            resolutions: Rc::new(VecModel::default()),
            rates: RefCell::new(Vec::new()),
            rate_rows: Rc::new(VecModel::default()),
            processing: Cell::new(VoiceProcessing::default()),
        }
    }
}

/// The rows of a device list, and what picking each asks for.
fn options(listed: &[DeviceOption], model: &VecModel<OptionView>) -> Vec<Option<Picked>> {
    crate::bind::rows(
        model,
        listed.iter().map(|each| OptionView {
            label: said(&each.name),
            note: each.note.as_deref().map(said).unwrap_or_default(),
            ticked: each.ticked(),
            away: each.away(),
        }),
    );
    listed.iter().map(|each| each.asked.clone()).collect()
}

fn figured(db: i8, range: &std::ops::RangeInclusive<i8>, enabled: bool, window: &Window) -> FiguredView {
    FiguredView {
        value: f32::from(db),
        least: f32::from(*range.start()),
        most: f32::from(*range.end()),
        figure: said(window.words().say(&Sentence::Decibels(db))),
        enabled,
    }
}

fn meter(probe: Option<&VoiceProbe>, kept: VoiceProcessing, window: &Window) -> MeterView {
    let words = window.words();
    if let Some(why) = probe.and_then(VoiceProbe::failed) {
        return MeterView { failed: said(words.say(&words::failure::of(why))), ..MeterView::default() };
    }
    let gating = kept.gating();
    let testing = probe.is_some_and(VoiceProbe::is_testing);
    MeterView {
        failed: SharedString::default(),
        level: f32::from(probe.map_or(0, VoiceProbe::level)),
        marked: gating.is_some(),
        mark: gating.map_or(0.0, |at| f32::from(on_the_meter(i16::from(at.db())))),
        figure: gating.map(|at| said(words.say(&Sentence::Decibels(at.db())))).unwrap_or_default(),
        test: phrase(words, if testing { Phrase::StopTest } else { Phrase::TestVoice }),
        testable: probe.is_some_and(VoiceProbe::can_play),
        hint: phrase(words, if testing { Phrase::TestingVoice } else { Phrase::TestMicrophone }),
    }
}

fn preview(window: &Window, probe: Option<&VoiceProbe>, held: &Held) -> PreviewView {
    let words = window.words();
    let live = window.camera_live();
    let idle = CameraTest::Idle;
    let test = probe.map_or(&idle, VoiceProbe::camera_test);
    let failed = probe.and_then(VoiceProbe::cameras_failed).or(match test {
        CameraTest::Failed(why) => Some(why),
        CameraTest::Idle | CameraTest::Starting | CameraTest::On => None,
    });
    let picture = || {
        let painted = Painted::OwnCamera(window.voice().camera.mirror, design::Radius::M);
        held.pictures.borrow_mut().slot(&painted)
    };
    let (shows, picture, line) = match (live, test, failed) {
        (true, ..) | (false, CameraTest::On, _) => (PreviewShows::Picture, picture(), SharedString::default()),
        (false, _, Some(why)) => (PreviewShows::Failed, 0, said(words.say(&words::failure::of(why)))),
        (false, CameraTest::Starting, None) => (PreviewShows::Starting, 0, phrase(words, Phrase::StartingCamera)),
        (false, CameraTest::Idle | CameraTest::Failed(_), None) => {
            (PreviewShows::Empty, 0, phrase(words, Phrase::CameraOffHint))
        }
    };
    PreviewView {
        shows,
        picture,
        said: line,
        test: if live {
            SharedString::default()
        } else {
            phrase(words, if test.held() { Phrase::StopTest } else { Phrase::TestCamera })
        },
        testable: probe.is_some(),
    }
}

/// The page for `window`.
pub(super) fn view(window: &Window, models: &Models, held: &Held) -> VoiceSheetView {
    let words = window.words();
    let remembered = window.voice();
    let probe = window.voice_probe();
    let kept = remembered.processing;
    models.processing.set(kept);
    let microphones = probe.map(|probe| probe.microphones(remembered, words)).unwrap_or_default();
    let speakers = probe.map(|probe| probe.speakers(remembered, words)).unwrap_or_default();
    let cameras_kept = &remembered.camera;
    let cameras = probe.map(|probe| probe.cameras(cameras_kept, words)).unwrap_or_default();
    *models.asks.borrow_mut() = Asks {
        microphones: options(&microphones, &models.microphones),
        speakers: options(&speakers, &models.speakers),
        cameras: options(&cameras, &models.cameras),
    };
    let shown = probe.map(VoiceProbe::notices).unwrap_or_default();
    *models.subjects.borrow_mut() = shown.iter().map(|notice| notice.subject).collect();
    crate::bind::rows(&models.notices, shown.iter().map(|notice| crate::bind::said::callout(&notice.callout(), words)));

    crate::bind::rows(
        &models.suppression,
        SUPPRESSIONS.map(|(kind, name)| MenuChoice {
            label: phrase(words, name),
            chosen: kind == kept.suppression,
            ..MenuChoice::default()
        }),
    );
    crate::bind::rows(
        &models.resolutions,
        CameraResolution::ALL.map(|each| MenuChoice {
            label: said(words.camera_resolution(each)),
            chosen: each == cameras_kept.resolution,
            ..MenuChoice::default()
        }),
    );
    let offered =
        probe.map_or_else(|| vec![CameraRate::Thirty, CameraRate::Fifteen], |probe| probe.camera_rates(cameras_kept));
    let shown_rate = probe.map_or(cameras_kept.rate, |probe| probe.camera_rate(cameras_kept));
    crate::bind::rows(
        &models.rate_rows,
        offered.iter().map(|each| MenuChoice {
            label: said(words.camera_rate(*each)),
            chosen: *each == shown_rate,
            ..MenuChoice::default()
        }),
    );
    *models.rates.borrow_mut() = offered;
    let own_gain = kept.automatic_gain == AutomaticGain::Off;
    VoiceSheetView {
        notices: ModelRc::from(models.notices.clone()),
        microphone_heading: phrase(words, Phrase::Microphone),
        microphones: ModelRc::from(models.microphones.clone()),
        meter: meter(probe, kept, window),
        speaker_heading: phrase(words, Phrase::Speaker),
        play: phrase(words, Phrase::PlayTestSound),
        can_play: probe.is_some_and(VoiceProbe::can_play),
        speakers: ModelRc::from(models.speakers.clone()),
        processing_heading: phrase(words, Phrase::VoiceProcessing),
        echo_label: phrase(words, Phrase::EchoCancellation),
        echo_note: phrase(words, Phrase::EchoCancellationHint),
        echo: kept.echo == EchoCancellation::On,
        suppression_label: phrase(words, Phrase::NoiseSuppression),
        suppression: ModelRc::from(models.suppression.clone()),
        suppression_note: if kept.suppression == Suppression::Rnnoise {
            phrase(words, Phrase::SuppressionRnnoiseHint)
        } else {
            SharedString::default()
        },
        gain_label: phrase(words, Phrase::AutomaticGain),
        gain_note: phrase(words, Phrase::AutomaticGainHint),
        gain: kept.automatic_gain == AutomaticGain::On,
        volume_label: phrase(words, Phrase::MicrophoneVolume),
        volume: figured(kept.volume.db(), &InputGain::RANGE, own_gain, window),
        volume_note: if own_gain { SharedString::default() } else { phrase(words, Phrase::MicrophoneVolumeHint) },
        gate_label: phrase(words, Phrase::NoiseGate),
        gate_note: phrase(words, Phrase::NoiseGateHint),
        gate: kept.gate == NoiseGate::On,
        threshold_label: phrase(words, Phrase::GateThreshold),
        threshold: figured(kept.threshold.db(), &Threshold::RANGE, true, window),
        room: phrase(words, Phrase::SetFromRoom),
        room_offered: probe.and_then(VoiceProbe::room).is_some(),
        camera_heading: phrase(words, Phrase::Camera),
        cameras: ModelRc::from(models.cameras.clone()),
        resolution_label: phrase(words, Phrase::CameraResolution),
        resolutions: ModelRc::from(models.resolutions.clone()),
        rate_label: phrase(words, Phrase::CameraFrameRate),
        rates: ModelRc::from(models.rate_rows.clone()),
        preview: preview(window, probe, held),
        mirror_label: phrase(words, Phrase::MirrorCamera),
        mirror: remembered.camera.mirror == Mirror::On,
    }
}

/// What a processing change sends: the whole processing with one field changed, kept now or only applied.
fn processed(models: &Models, change: impl FnOnce(VoiceProcessing) -> VoiceProcessing, keep: bool) -> WindowMessage {
    let now = change(models.processing.get());
    models.processing.set(now);
    if keep { WindowMessage::SetProcessing(now) } else { WindowMessage::TuneProcessing(now) }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<VoiceSheet<'_>>();
    let (sent, kept) = (send.clone(), held.clone());
    global.on_did(move |did| {
        let models = &kept.settings.voice;
        sent(match did {
            VoiceDid::PlayTestSound => WindowMessage::PlayTestSound,
            VoiceDid::TestMicrophone => WindowMessage::TestMicrophone,
            VoiceDid::Echo => processed(
                models,
                |now| VoiceProcessing {
                    echo: if now.echo == EchoCancellation::On { EchoCancellation::Off } else { EchoCancellation::On },
                    ..now
                },
                true,
            ),
            VoiceDid::AutomaticGain => processed(
                models,
                |now| VoiceProcessing {
                    automatic_gain: if now.automatic_gain == AutomaticGain::On {
                        AutomaticGain::Off
                    } else {
                        AutomaticGain::On
                    },
                    ..now
                },
                true,
            ),
            VoiceDid::NoiseGate => processed(
                models,
                |now| VoiceProcessing {
                    gate: if now.gate == NoiseGate::On { NoiseGate::Off } else { NoiseGate::On },
                    ..now
                },
                true,
            ),
            VoiceDid::GateFromRoom => WindowMessage::GateFromRoom,
            VoiceDid::TestCamera => WindowMessage::TestCamera,
            VoiceDid::Mirror => WindowMessage::ToggleMirror,
        });
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_microphone_picked(move |index| {
        if let Some(asked) = pick(&kept.settings.voice.asks.borrow().microphones, index) {
            sent(WindowMessage::PickMicrophone(asked));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_speaker_picked(move |index| {
        if let Some(asked) = pick(&kept.settings.voice.asks.borrow().speakers, index) {
            sent(WindowMessage::PickSpeaker(asked));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_camera_picked(move |index| {
        if let Some(asked) = pick(&kept.settings.voice.asks.borrow().cameras, index) {
            sent(WindowMessage::PickCamera(asked));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_suppression_picked(move |index| {
        let kind = usize::try_from(index).ok().and_then(|at| SUPPRESSIONS.get(at)).map(|(kind, _)| *kind);
        if let Some(kind) = kind {
            sent(processed(&kept.settings.voice, |now| VoiceProcessing { suppression: kind, ..now }, true));
        }
    });
    let sent = send.clone();
    global.on_resolution_picked(move |index| {
        let each = usize::try_from(index).ok().and_then(|at| CameraResolution::ALL.get(at));
        if let Some(each) = each {
            sent(WindowMessage::PickCameraResolution(*each));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_rate_picked(move |index| {
        let each = usize::try_from(index).ok().and_then(|at| kept.settings.voice.rates.borrow().get(at).copied());
        if let Some(each) = each {
            sent(WindowMessage::PickCameraRate(each));
        }
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_volume_tuned(move |db| volume(&kept, &sent, db, false));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_volume_settled(move |db| volume(&kept, &sent, db, true));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_threshold_tuned(move |db| threshold(&kept, &sent, db, false));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_threshold_settled(move |db| threshold(&kept, &sent, db, true));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_dismissed(move |index| {
        let subject = usize::try_from(index).ok().and_then(|at| kept.settings.voice.subjects.borrow().get(at).copied());
        if let Some(subject) = subject {
            sent(WindowMessage::DismissProbeNotice(subject));
        }
    });
}

/// What picking row `index` of a device list asks for; none for a row that is not there.
fn pick(asks: &[Option<Picked>], index: i32) -> Option<Option<Picked>> {
    usize::try_from(index).ok().and_then(|at| asks.get(at).cloned())
}

fn volume(held: &Held, send: &Send, db: i32, keep: bool) {
    let gain = i8::try_from(db).ok().and_then(InputGain::new);
    if let Some(gain) = gain {
        send(processed(&held.settings.voice, |now| VoiceProcessing { volume: gain, ..now }, keep));
    }
}

fn threshold(held: &Held, send: &Send, db: i32, keep: bool) {
    let level = i8::try_from(db).ok().and_then(Threshold::new);
    if let Some(level) = level {
        send(processed(&held.settings.voice, |now| VoiceProcessing { threshold: level, ..now }, keep));
    }
}
