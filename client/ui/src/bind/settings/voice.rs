//! Settings › Voice and video: the parts the generic rows leave to it, the microphone's level and the camera's preview,
//! and what the engine said about the devices.

use super::{phrase, said};
use crate::bind::Held;
use crate::picture::Painted;
use crate::{AppWindow, CalloutView, MeterView, PreviewShows, PreviewView, Send, VoiceDid, VoiceSheet, VoiceSheetView};
use choices::{VoiceProcessing, on_the_meter};
use screens::{CameraTest, Subject, VoiceProbe, Window, WindowMessage};
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What the page keeps between shows: the notices' model and what each one's ✕ dismisses.
pub(super) struct Models {
    notices: Rc<VecModel<CalloutView>>,
    subjects: RefCell<Vec<Subject>>,
}

impl Models {
    pub(super) fn new() -> Models {
        Models { notices: Rc::new(VecModel::default()), subjects: RefCell::new(Vec::new()) }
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
        test: phrase(words, if testing { Phrase::StopMicTest } else { Phrase::StartMicTest }),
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

/// The page's parts for `window`.
pub(super) fn view(window: &Window, models: &Models, held: &Held) -> VoiceSheetView {
    let words = window.words();
    let probe = window.voice_probe();
    let shown = probe.map(VoiceProbe::notices).unwrap_or_default();
    *models.subjects.borrow_mut() = shown.iter().map(|notice| notice.subject).collect();
    crate::bind::rows(&models.notices, shown.iter().map(|notice| crate::bind::said::callout(&notice.callout(), words)));
    VoiceSheetView {
        notices: ModelRc::from(models.notices.clone()),
        meter: meter(probe, window.voice().processing, window),
        preview: preview(window, probe, held),
    }
}

/// The page's callbacks.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<VoiceSheet<'_>>();
    let sent = send.clone();
    global.on_did(move |did| {
        sent(match did {
            VoiceDid::TestMicrophone => WindowMessage::TestMicrophone,
            VoiceDid::TestCamera => WindowMessage::TestCamera,
        });
    });
    let (sent, kept) = (send.clone(), held.clone());
    global.on_notice_dismissed(move |index| {
        let subject = usize::try_from(index).ok().and_then(|at| kept.settings.voice.subjects.borrow().get(at).copied());
        if let Some(subject) = subject {
            sent(WindowMessage::DismissProbeNotice(subject));
        }
    });
}
