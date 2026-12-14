//! What each row of the person's settings shows now and what a person's act on it asks.

use super::*;
use crate::settings_catalogue::{Choice, Control, RowDid, RowId, Said, SectionId, Step};
use choices::{
    AutoUpdate, AutomaticGain, CameraRate, CameraResolution, CloseTo, EchoCancellation, EventSounds, InputGain,
    MessageSounds, Mirror, Motion, NoiseGate, Popups, Previews, StartsIn, Suppression, Threshold, VoiceProcessing,
};
use design::{MessageSize, MotionPreference, RunGap, Zoom};
use words::{Language, Phrase, Sentence};

/// The noise suppressors, in the order a select lists them.
const SUPPRESSIONS: [(Suppression, Phrase); 3] = [
    (Suppression::Off, Phrase::SuppressionNone),
    (Suppression::Standard, Phrase::SuppressionWebrtc),
    (Suppression::Rnnoise, Phrase::SuppressionRnnoise),
];

fn plain(text: &str) -> Said {
    Said::Plain(text.to_string())
}

fn steps<T: Copy + PartialEq>(
    all: impl Iterator<Item = T>,
    now: T,
    default: T,
    figure: impl Fn(T) -> (Said, Said),
    reset: Phrase,
) -> Control {
    let all: Vec<T> = all.collect();
    let last = all.len().saturating_sub(1);
    let steps = all
        .iter()
        .enumerate()
        .map(|(index, each)| {
            let (figure, spoken) = figure(*each);
            let default = *each == default;
            Step { figure, spoken, labelled: index == 0 || index == last || default, default }
        })
        .collect();
    let at = all.iter().position(|each| *each == now).unwrap_or_default();
    Control::Steps { steps, at, reset: (now != default).then_some(reset) }
}

/// The marks under a volume's rail: its ends, its quarters and its middle, each labelled, `default` among
/// them drawn as the default.
fn quarters(range: std::ops::RangeInclusive<i8>, default: i8) -> Vec<Step> {
    let (least, most) = (i16::from(*range.start()), i16::from(*range.end()));
    (0..=4)
        .filter_map(|quarter| i8::try_from(least + (most - least) * quarter / 4).ok())
        .map(|db| Step {
            figure: Said::Sentence(Sentence::Decibels(db)),
            spoken: Said::Sentence(Sentence::Decibels(db)),
            labelled: true,
            default: db == default,
        })
        .collect()
}

impl Window {
    /// What `id` shows now; none while the row or its page is not offered or what it needs is not there.
    pub fn row(&self, id: RowId) -> Option<Control> {
        let entry = crate::settings_catalogue::row(id)?;
        if !self.offers(entry.needs) {
            return None;
        }
        let words = self.words();
        let look = self.look();
        let voice = self.voice();
        let probe = self.voice_probe();
        let open = self.layout.settings_select == Some(id);
        let switch = |on: bool| Control::Switch { on, enabled: true, note: None };
        let select =
            |choices: Vec<Choice>, enabled: bool, note: Option<Said>| Control::Select { choices, open, enabled, note };
        let pixel =
            |px: u16| (Said::Sentence(Sentence::PixelFigure(px)), Said::Sentence(Sentence::Pixels(u32::from(px))));
        let device = |listed: Vec<crate::DeviceOption>| {
            select(
                listed
                    .iter()
                    .map(|each| Choice {
                        label: plain(&each.name),
                        note: each.note.as_deref().map(plain),
                        chosen: each.ticked(),
                    })
                    .collect(),
                probe.is_some(),
                None,
            )
        };
        let button = |label: Phrase, enabled: bool, danger: bool, note: Option<Said>| Control::Button {
            label,
            enabled,
            danger,
            note,
        };
        let control = match id {
            RowId::Username => Control::Value(plain(self.account()?.identity()?)),
            RowId::Password => button(Phrase::ChangePasswordAction, true, false, None),
            RowId::DeleteAccount => button(
                Phrase::DeleteAccount,
                true,
                true,
                Some(Said::Sentence(Sentence::DeleteAccountNote(self.account()?.server().shown().to_string()))),
            ),
            RowId::AppZoom => steps(
                Zoom::all(),
                look.zoom,
                Zoom::DEFAULT,
                |zoom| (Said::Percent(zoom.percent()), Said::Percent(zoom.percent())),
                Phrase::ResetZoom,
            ),
            RowId::ChatFontSize => steps(
                MessageSize::all(),
                look.messages.size,
                MessageSize::DEFAULT,
                |size| pixel(size.px()),
                Phrase::ResetFontSize,
            ),
            RowId::GroupSpacing => {
                steps(RunGap::all(), look.messages.gap, RunGap::DEFAULT, |gap| pixel(gap.px()), Phrase::ResetSpacing)
            }
            RowId::DesktopNotifications => switch(self.popups() == Popups::On),
            RowId::EventSounds => switch(self.event_sounds() == EventSounds::On),
            RowId::MessageSounds => switch(self.message_sounds() == MessageSounds::On),
            RowId::SendPreviews => switch(look.previews == Previews::On),
            RowId::InputDevice => device(probe.map(|probe| probe.microphones(voice, words)).unwrap_or_default()),
            RowId::OutputDevice => device(probe.map(|probe| probe.speakers(voice, words)).unwrap_or_default()),
            RowId::Camera => device(probe.map(|probe| probe.cameras(&voice.camera, words)).unwrap_or_default()),
            RowId::TestSound => {
                button(Phrase::PlayTestSound, probe.is_some_and(crate::VoiceProbe::can_play), false, None)
            }
            RowId::InputVolume => {
                let processing = voice.processing;
                let db = processing.volume.db();
                let own = processing.automatic_gain == AutomaticGain::Off;
                Control::Slider {
                    value: i32::from(db),
                    least: i32::from(*InputGain::RANGE.start()),
                    most: i32::from(*InputGain::RANGE.end()),
                    figure: Said::Sentence(Sentence::Decibels(db)),
                    enabled: own,
                    note: (!own).then_some(Said::Phrase(Phrase::MicrophoneVolumeHint)),
                    marks: quarters(InputGain::RANGE, InputGain::default().db()),
                    reset: (own && processing.volume != InputGain::default()).then_some(Phrase::ResetSlider),
                }
            }
            RowId::AutomaticGain => switch(voice.processing.automatic_gain == AutomaticGain::On),
            RowId::EchoCancellation => switch(voice.processing.echo == EchoCancellation::On),
            RowId::NoiseGate => switch(voice.processing.gate == NoiseGate::On),
            RowId::NoiseSuppression => {
                let kept = voice.processing.suppression;
                select(
                    SUPPRESSIONS
                        .iter()
                        .map(|(kind, name)| Choice { label: Said::Phrase(*name), note: None, chosen: *kind == kept })
                        .collect(),
                    true,
                    (kept == Suppression::Rnnoise).then_some(Said::Phrase(Phrase::SuppressionRnnoiseHint)),
                )
            }
            RowId::GateThreshold => {
                let db = voice.processing.threshold.db();
                Control::Slider {
                    value: i32::from(db),
                    least: i32::from(*Threshold::RANGE.start()),
                    most: i32::from(*Threshold::RANGE.end()),
                    figure: Said::Sentence(Sentence::Decibels(db)),
                    enabled: true,
                    note: None,
                    marks: Vec::new(),
                    reset: (voice.processing.threshold != Threshold::default()).then_some(Phrase::ResetSlider),
                }
            }
            RowId::GateFromRoom => button(Phrase::SetFromRoom, true, false, None),
            RowId::MirrorCamera => switch(voice.camera.mirror == Mirror::On),
            RowId::CameraQuality => select(
                CameraResolution::ALL
                    .iter()
                    .map(|each| Choice {
                        label: plain(&words.camera_resolution(*each)),
                        note: None,
                        chosen: *each == voice.camera.resolution,
                    })
                    .collect(),
                true,
                None,
            ),
            RowId::CameraFrameRate => {
                let offered = self.camera_rates_offered();
                let shown = probe.map_or(voice.camera.rate, |probe| probe.camera_rate(&voice.camera));
                select(
                    offered
                        .iter()
                        .map(|each| Choice {
                            label: plain(&words.camera_rate(*each)),
                            note: None,
                            chosen: *each == shown,
                        })
                        .collect(),
                    true,
                    None,
                )
            }
            RowId::SyncReducedMotion => switch(look.motion == Motion::System),
            RowId::ReduceMotion => {
                let synced = look.motion == Motion::System;
                Control::Switch {
                    on: look.motion.resolve(self.system_appearance.motion) == MotionPreference::Reduced,
                    enabled: !synced,
                    note: Some(Said::Phrase(if synced {
                        Phrase::ReduceMotionSynced
                    } else {
                        Phrase::ReduceMotionNote
                    })),
                }
            }
            RowId::InterfaceLanguage => {
                let chosen = self.chosen_language();
                let system = self.system_language().name();
                let first = Choice {
                    label: Said::Phrase(Phrase::LanguageSystem),
                    note: Some(plain(system)),
                    chosen: chosen.is_none(),
                };
                let carried = Language::all().map(|each| Choice {
                    label: plain(each.name()),
                    note: None,
                    chosen: chosen == Some(each),
                });
                Control::Select {
                    choices: std::iter::once(first).chain(carried).collect(),
                    open: self.language_menu_open(),
                    enabled: true,
                    note: None,
                }
            }
            RowId::LaunchAtLogin => switch(self.startup()?.at_sign_in == choices::AtSignIn::Opens),
            RowId::StartMinimized => {
                let startup = self.startup()?;
                Control::Switch {
                    on: startup.tray_switches_offered() && startup.starts_in == StartsIn::Tray,
                    enabled: startup.at_sign_in == choices::AtSignIn::Opens && startup.tray_switches_offered(),
                    note: None,
                }
            }
            RowId::RememberWindow => switch(self.startup()?.window_memory == choices::WindowMemory::Kept),
            RowId::ShowTrayIcon => switch(self.startup()?.tray_icon == choices::TrayIcon::Shown),
            RowId::MinimizeToTray => {
                let startup = self.startup()?;
                Control::Switch {
                    on: startup.tray_switches_offered() && startup.minimize_to == choices::MinimizeTo::Tray,
                    enabled: startup.tray_switches_offered(),
                    note: None,
                }
            }
            RowId::CloseToTray => {
                let startup = self.startup()?;
                Control::Switch {
                    on: startup.tray_switches_offered() && startup.close_to == CloseTo::Tray,
                    enabled: startup.tray_switches_offered(),
                    note: None,
                }
            }
            RowId::DisableAutoUpdates => switch(self.update_card().automatic? == AutoUpdate::Off),
            RowId::CheckForUpdates => {
                let card = self.update_card();
                // A version waiting for the call to end is still a restart, held: never a check.
                let waits =
                    self.updates().restart_offer(self.in_voice()) == crate::RestartOffer::DeferredUntilVoiceEnds;
                let label = match card.button {
                    Some(crate::UpdateButton::Restart) => Phrase::UpdateRestart,
                    None if waits => Phrase::UpdateRestart,
                    Some(crate::UpdateButton::Check) | None => Phrase::CheckForUpdates,
                };
                button(label, card.button.is_some(), false, Some(Said::Sentence(card.line)))
            }
            RowId::DebugReport => {
                let line = match (self.report_refused(), self.downloaded()) {
                    (true, _) => Said::Phrase(Phrase::ReportNotMade),
                    (false, Some(file)) => Said::Sentence(Sentence::ReportDownloaded(file.to_string())),
                    (false, None) => Said::Phrase(Phrase::ClientDebugReportLine),
                };
                button(Phrase::DownloadReport, true, false, Some(line))
            }
            RowId::DisplayName
            | RowId::Pronouns
            | RowId::Banner
            | RowId::AboutMe
            | RowId::Avatar
            | RowId::AccentColor
            | RowId::MessagesPreview
            | RowId::ThemeLink
            | RowId::BaseTheme
            | RowId::MicTest
            | RowId::CameraTest
            | RowId::ClientFacts
            | RowId::BuiltWith => Control::Part,
        };
        Some(control)
    }

    /// The words under a section's heading that its state says: the desktop's, while no tray is shown.
    pub fn section_note(&self, id: SectionId) -> Option<Said> {
        match id {
            SectionId::DesktopWindow => (self.tray() == choices::Tray::Absent).then_some(Said::Phrase(Phrase::NoTray)),
            _ => None,
        }
    }

    fn camera_rates_offered(&self) -> Vec<CameraRate> {
        self.voice_probe().map_or_else(
            || vec![CameraRate::Thirty, CameraRate::Fifteen],
            |probe| probe.camera_rates(&self.voice().camera),
        )
    }

    /// The message a person's act on `id` is, none where it asks nothing.
    fn row_message(&self, id: RowId, did: RowDid) -> Option<Message> {
        let place = self.account().map(crate::Place::id);
        let look = |pick| Some(Message::Look(pick));
        let processing = self.voice().processing;
        let nth = |count: usize, at: usize| (at < count).then_some(at);
        match (id, did) {
            (RowId::Password, RowDid::Pressed) => place.map(|id| {
                Message::At(id, crate::PlaceMessage::Page(crate::PageMessage::Account(crate::AccountMessage::Change)))
            }),
            (RowId::DeleteAccount, RowDid::Pressed) => place.map(|id| Message::Pick(id, Pick::Leave)),
            (RowId::AppZoom, RowDid::Stepped(at)) => {
                Zoom::all().nth(at).and_then(|zoom| look(choices::LookPick::Zoom(choices::ZoomPick::To(zoom))))
            }
            (RowId::AppZoom, RowDid::Reset) => look(choices::LookPick::Zoom(choices::ZoomPick::Reset)),
            (RowId::ChatFontSize, RowDid::Stepped(at)) => {
                MessageSize::all().nth(at).and_then(|size| look(choices::LookPick::MessageSize(size)))
            }
            (RowId::ChatFontSize, RowDid::Reset) => look(choices::LookPick::MessageSize(MessageSize::DEFAULT)),
            (RowId::GroupSpacing, RowDid::Stepped(at)) => {
                RunGap::all().nth(at).and_then(|gap| look(choices::LookPick::RunGap(gap)))
            }
            (RowId::GroupSpacing, RowDid::Reset) => look(choices::LookPick::RunGap(RunGap::DEFAULT)),
            (RowId::DesktopNotifications, RowDid::Toggled) => Some(Message::TogglePopups),
            (RowId::EventSounds, RowDid::Toggled) => Some(Message::ToggleEventSounds),
            (RowId::MessageSounds, RowDid::Toggled) => Some(Message::ToggleMessageSounds),
            (RowId::SendPreviews, RowDid::Toggled) => look(choices::LookPick::Previews),
            (RowId::InputDevice | RowId::OutputDevice | RowId::Camera, RowDid::Chose(at)) => {
                let probe = self.voice_probe()?;
                let words = self.words();
                let voice = self.voice();
                let listed = match id {
                    RowId::InputDevice => probe.microphones(voice, words),
                    RowId::OutputDevice => probe.speakers(voice, words),
                    _ => probe.cameras(&voice.camera, words),
                };
                let asked = listed.get(at).filter(|chosen| !chosen.away())?.asked.clone();
                Some(match id {
                    RowId::InputDevice => Message::PickMicrophone(asked),
                    RowId::OutputDevice => Message::PickSpeaker(asked),
                    _ => Message::PickCamera(asked),
                })
            }
            (RowId::TestSound, RowDid::Pressed) => Some(Message::PlayTestSound),
            (RowId::InputVolume, RowDid::Slid { value, settled }) => {
                let volume = InputGain::new(i8::try_from(value).ok()?)?;
                let next = VoiceProcessing { volume, ..processing };
                Some(if settled { Message::SetProcessing(next) } else { Message::TuneProcessing(next) })
            }
            (RowId::InputVolume, RowDid::Reset) => {
                Some(Message::SetProcessing(VoiceProcessing { volume: InputGain::default(), ..processing }))
            }
            (RowId::GateThreshold, RowDid::Reset) => {
                Some(Message::SetProcessing(VoiceProcessing { threshold: Threshold::default(), ..processing }))
            }
            (RowId::GateThreshold, RowDid::Slid { value, settled }) => {
                let threshold = Threshold::new(i8::try_from(value).ok()?)?;
                let next = VoiceProcessing { threshold, ..processing };
                Some(if settled { Message::SetProcessing(next) } else { Message::TuneProcessing(next) })
            }
            (RowId::AutomaticGain, RowDid::Toggled) => Some(Message::SetProcessing(VoiceProcessing {
                automatic_gain: match processing.automatic_gain {
                    AutomaticGain::On => AutomaticGain::Off,
                    AutomaticGain::Off => AutomaticGain::On,
                },
                ..processing
            })),
            (RowId::EchoCancellation, RowDid::Toggled) => Some(Message::SetProcessing(VoiceProcessing {
                echo: match processing.echo {
                    EchoCancellation::On => EchoCancellation::Off,
                    EchoCancellation::Off => EchoCancellation::On,
                },
                ..processing
            })),
            (RowId::NoiseGate, RowDid::Toggled) => Some(Message::SetProcessing(VoiceProcessing {
                gate: match processing.gate {
                    NoiseGate::On => NoiseGate::Off,
                    NoiseGate::Off => NoiseGate::On,
                },
                ..processing
            })),
            (RowId::NoiseSuppression, RowDid::Chose(at)) => {
                let (suppression, _) = *SUPPRESSIONS.get(at)?;
                Some(Message::SetProcessing(VoiceProcessing { suppression, ..processing }))
            }
            (RowId::GateFromRoom, RowDid::Pressed) => Some(Message::GateFromRoom),
            (RowId::MirrorCamera, RowDid::Toggled) => Some(Message::ToggleMirror),
            (RowId::CameraQuality, RowDid::Chose(at)) => CameraResolution::ALL
                .get(nth(CameraResolution::ALL.len(), at)?)
                .copied()
                .map(Message::PickCameraResolution),
            (RowId::CameraFrameRate, RowDid::Chose(at)) => {
                self.camera_rates_offered().get(at).copied().map(Message::PickCameraRate)
            }
            (RowId::SyncReducedMotion, RowDid::Toggled) => {
                look(choices::LookPick::MotionSync(self.system_appearance.motion))
            }
            (RowId::ReduceMotion, RowDid::Toggled) => look(choices::LookPick::ReduceMotion),
            (RowId::InterfaceLanguage, RowDid::Chose(0)) => Some(Message::ChooseLanguage(None)),
            (RowId::InterfaceLanguage, RowDid::Chose(at)) => {
                Language::all().nth(at - 1).map(|each| Message::ChooseLanguage(Some(each)))
            }
            (RowId::LaunchAtLogin, RowDid::Toggled) => Some(Message::ToggleAtSignIn),
            (RowId::StartMinimized, RowDid::Toggled) => Some(Message::ToggleStartsIn),
            (RowId::RememberWindow, RowDid::Toggled) => Some(Message::ToggleWindowMemory),
            (RowId::ShowTrayIcon, RowDid::Toggled) => Some(Message::ToggleTrayIcon),
            (RowId::MinimizeToTray, RowDid::Toggled) => Some(Message::ToggleMinimizeTo),
            (RowId::CloseToTray, RowDid::Toggled) => Some(Message::ToggleCloseTo),
            (RowId::DisableAutoUpdates, RowDid::Toggled) => {
                Some(Message::Update(crate::UpdateMessage::ToggleAutomatic))
            }
            (RowId::CheckForUpdates, RowDid::Pressed) => Some(Message::Update(match self.update_card().button? {
                crate::UpdateButton::Check => crate::UpdateMessage::Check,
                crate::UpdateButton::Restart => crate::UpdateMessage::Restart,
            })),
            (RowId::DebugReport, RowDid::Pressed) => Some(Message::Report(crate::ReportMessage::Open)),
            _ => None,
        }
    }

    /// A person's act on a row: what it asks, and the select it opens or shuts.
    pub(crate) fn on_settings_row(&mut self, id: RowId, did: RowDid, at: crate::Moment) -> Vec<crate::Ask> {
        match (id, did) {
            (RowId::ThemeLink, RowDid::Pressed) => {
                return self.update(Message::OpenDevice(crate::DevicePage::Themes), at);
            }
            (RowId::InterfaceLanguage, RowDid::Opened) => return self.apply(Message::LanguageMenu, at),
            (RowId::InterfaceLanguage, RowDid::Dismissed) => return self.apply(LanguageSaid::Close.into(), at),
            (_, RowDid::Opened) => {
                self.layout.settings_select = if self.layout.settings_select == Some(id) { None } else { Some(id) };
                return Vec::new();
            }
            (_, RowDid::Dismissed) => {
                self.layout.settings_select = None;
                return Vec::new();
            }
            (_, RowDid::Chose(_)) => self.layout.settings_select = None,
            _ => {}
        }
        match self.row_message(id, did) {
            Some(message) => self.apply(message, at),
            None => Vec::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, two_signed_in};
    use std::time::Instant;

    fn control(window: &Window, id: RowId) -> Control {
        window.row(id).expect("the row is offered")
    }

    #[test]
    fn the_tray_switches_are_off_and_unusable_while_the_tray_icon_is_hidden_and_return_as_they_were() {
        let clock = Clock(Instant::now());
        let remembered = choices::Remembered { startup: Some(choices::Startup::default()), ..Default::default() };
        let mut window = two_signed_in(&clock).remembering(remembered, std::collections::BTreeMap::new());
        let on = |window: &Window, id| match control(window, id) {
            Control::Switch { on, enabled, .. } => (on, enabled),
            other => panic!("{other:?}"),
        };
        assert_eq!(on(&window, RowId::RememberWindow), (true, true), "remembered unless chosen otherwise");
        assert_eq!(on(&window, RowId::ShowTrayIcon), (true, true));
        assert_eq!(on(&window, RowId::MinimizeToTray), (false, true));
        assert_eq!(on(&window, RowId::CloseToTray), (true, true));
        window.update(Message::ToggleMinimizeTo, clock.at());
        window.update(Message::ToggleTrayIcon, clock.at());
        assert_eq!(on(&window, RowId::ShowTrayIcon), (false, true), "the icon's own switch stays usable");
        for held in [RowId::MinimizeToTray, RowId::CloseToTray, RowId::StartMinimized] {
            assert_eq!(on(&window, held), (false, false), "{held:?} needs the icon");
        }
        window.update(Message::ToggleTrayIcon, clock.at());
        assert_eq!(on(&window, RowId::MinimizeToTray), (true, true), "held while it was away");
        assert!(matches!(
            window.row_message(RowId::RememberWindow, RowDid::Toggled),
            Some(Message::ToggleWindowMemory)
        ));
        assert!(matches!(window.row_message(RowId::ShowTrayIcon, RowDid::Toggled), Some(Message::ToggleTrayIcon)));
        assert!(matches!(window.row_message(RowId::MinimizeToTray, RowDid::Toggled), Some(Message::ToggleMinimizeTo)));
    }

    #[test]
    fn the_messages_preview_shows_only_while_the_page_stands_beside_its_list() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::Appearance), clock.at());
        window.set_room(crate::frame::Room { width: 1280.0, height: 768.0 });
        assert!(window.row(RowId::MessagesPreview).is_some(), "beside the list");
        window.set_room(crate::frame::Room { width: 480.0, height: 800.0 });
        assert!(window.row(RowId::MessagesPreview).is_none(), "the page alone, at the mobile shape");
    }

    /// A saved microphone that is not connected is listed so a person sees what was chosen, and choosing it picks
    /// nothing; a microphone that is here is picked.
    #[test]
    fn a_saved_device_that_is_away_is_shown_and_never_picked() {
        let clock = Clock(Instant::now());
        let remembered = choices::Remembered {
            microphone: Some(crate::call::sound::picked("Studio microphone")),
            ..choices::Remembered::default()
        };
        let mut window = two_signed_in(&clock).remembering(remembered, std::collections::BTreeMap::new());
        window.update(Message::OpenDevice(crate::DevicePage::VoiceAndVideo), clock.at());
        let here = |name: &str| crate::Listed { asked: Some(name.into()), label: name.into() };
        let sound = crate::Sound {
            microphones: vec![crate::Listed { asked: None, label: "Laptop".into() }, here("Headset")],
            speakers: vec![here("Headset")],
            microphone: None,
            speaker: None,
        };
        window.update(Message::Probed(crate::ProbeHeard::Sound(sound)), clock.at());
        let Control::Select { choices, .. } = control(&window, RowId::InputDevice) else {
            panic!("the input device is a select")
        };
        let away = choices.len() - 1;
        assert_eq!(choices.len(), 3, "the default, the headset, and the saved one away");
        assert!(window.row_message(RowId::InputDevice, RowDid::Chose(away)).is_none(), "the away one is not picked");
        assert!(
            matches!(
                window.row_message(RowId::InputDevice, RowDid::Chose(1)),
                Some(Message::PickMicrophone(Some(picked))) if picked.id == "Headset"
            ),
            "one that is here is"
        );
    }

    #[test]
    fn stepping_and_resetting_the_sliders_set_the_look() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::Appearance), clock.at());
        let row = |window: &mut Window, id, did| window.update(Message::SettingsRow(id, did), clock.at());
        row(&mut window, RowId::AppZoom, RowDid::Stepped(0));
        assert_eq!(window.look().zoom.percent(), 67);
        row(&mut window, RowId::AppZoom, RowDid::Reset);
        assert_eq!(window.look().zoom.percent(), 100);
        row(&mut window, RowId::ChatFontSize, RowDid::Stepped(0));
        assert_eq!(window.look().messages.size.px(), 12);
        row(&mut window, RowId::GroupSpacing, RowDid::Reset);
        assert_eq!(window.look().messages.gap.px(), 16);
        assert!(matches!(control(&window, RowId::ChatFontSize), Control::Steps { reset: Some(_), .. }));
    }

    #[test]
    fn the_system_s_scheme_is_known_whichever_theme_is_chosen() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        assert_eq!(window.system_scheme(), design::Scheme::Dark, "a system that says nothing draws dark");
        window.update(Message::Look(choices::LookPick::Theme(design::Preference::Dark)), clock.at());
        let light = design::Appearance { scheme: Some(design::Scheme::Light), ..design::Appearance::default() };
        window.update(Message::SystemAppearance(light), clock.at());
        assert_eq!(window.system_scheme(), design::Scheme::Light, "told while Dark is chosen");
    }

    #[test]
    fn appearance_s_theme_link_opens_the_themes_page_as_a_page_picked_from_the_list() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::Appearance), clock.at());
        window.update(Message::SettingsRow(RowId::ThemeLink, RowDid::Pressed), clock.at());
        assert_eq!(window.settings_target(), Some(crate::SettingsTarget::Device(crate::DevicePage::Themes)));
    }

    /// Fails with the Language field held to Appearance, where it was: its select never opened on its own page.
    #[test]
    fn the_language_select_opens_on_its_own_page_and_a_choice_is_kept_and_shuts_it() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::Language), clock.at());
        let row =
            |window: &mut Window, did| window.update(Message::SettingsRow(RowId::InterfaceLanguage, did), clock.at());
        row(&mut window, RowDid::Opened);
        assert!(matches!(control(&window, RowId::InterfaceLanguage), Control::Select { open: true, .. }));
        let kept = row(&mut window, RowDid::Chose(1));
        let first = Language::all().next();
        assert_eq!(window.chosen_language(), first);
        assert!(
            kept.iter().any(|ask| matches!(ask, crate::Ask::Keep(crate::Keep::Language(chosen)) if *chosen == first))
        );
        assert!(matches!(control(&window, RowId::InterfaceLanguage), Control::Select { open: false, .. }));
        row(&mut window, RowDid::Chose(0));
        assert_eq!(window.chosen_language(), None, "the first choice matches the system");
    }

    #[test]
    fn a_select_opens_one_at_a_time_and_a_choice_shuts_it() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::VoiceAndVideo), clock.at());
        let row = |window: &mut Window, id, did| window.update(Message::SettingsRow(id, did), clock.at());
        row(&mut window, RowId::NoiseSuppression, RowDid::Opened);
        assert!(matches!(control(&window, RowId::NoiseSuppression), Control::Select { open: true, .. }));
        row(&mut window, RowId::CameraQuality, RowDid::Opened);
        assert!(matches!(control(&window, RowId::NoiseSuppression), Control::Select { open: false, .. }));
        assert!(matches!(control(&window, RowId::CameraQuality), Control::Select { open: true, .. }));
        row(&mut window, RowId::CameraQuality, RowDid::Chose(0));
        assert!(matches!(control(&window, RowId::CameraQuality), Control::Select { open: false, .. }));
    }

    /// Every step slider labels its first stop, its default and its last, and marks the default alone.
    #[test]
    fn a_step_slider_labels_its_ends_and_its_default_and_marks_the_default() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::Appearance), clock.at());
        for (id, labelled, default) in [
            (RowId::AppZoom, vec![0, 4, 9], 4),
            (RowId::ChatFontSize, vec![0, 3, 6], 3),
            (RowId::GroupSpacing, vec![0, 3, 4], 3),
        ] {
            let Control::Steps { steps, .. } = control(&window, id) else { panic!("{id:?} is a step slider") };
            let shown: Vec<usize> = (0..steps.len()).filter(|at| steps[*at].labelled).collect();
            assert_eq!(shown, labelled, "{id:?}'s labelled stops");
            let marked: Vec<usize> = (0..steps.len()).filter(|at| steps[*at].default).collect();
            assert_eq!(marked, vec![default], "{id:?}'s default");
        }
    }

    /// Input volume is marked, its ends, quarters and middle each labelled and 0 dB the default; it offers
    /// a reset only off its default, and the reset puts it back.
    #[test]
    fn input_volume_is_marked_at_its_quarters_and_resets_to_its_default() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.update(Message::OpenDevice(crate::DevicePage::VoiceAndVideo), clock.at());
        let own = VoiceProcessing { automatic_gain: AutomaticGain::Off, ..window.voice().processing };
        window.update(Message::SetProcessing(own), clock.at());
        let Control::Slider { marks, reset, .. } = control(&window, RowId::InputVolume) else { panic!("a slider") };
        let figures: Vec<Said> = marks.iter().map(|mark| mark.figure.clone()).collect();
        let db = |db| Said::Sentence(Sentence::Decibels(db));
        assert_eq!(figures, [db(-20), db(-10), db(0), db(10), db(20)], "the quarters");
        assert!(marks.iter().all(|mark| mark.labelled), "every mark labelled");
        let defaults: Vec<usize> = (0..marks.len()).filter(|at| marks[*at].default).collect();
        assert_eq!(defaults, [2], "0 dB the default");
        assert!(reset.is_none(), "no reset at the default");
        let louder = VoiceProcessing { volume: InputGain::new(6).expect("in range"), ..own };
        window.update(Message::SetProcessing(louder), clock.at());
        let Control::Slider { reset, .. } = control(&window, RowId::InputVolume) else { panic!("a slider") };
        assert!(reset.is_some(), "a reset off the default");
        let Some(Message::SetProcessing(back)) = window.row_message(RowId::InputVolume, RowDid::Reset) else {
            panic!("the reset sets the processing")
        };
        assert_eq!(back.volume, InputGain::default(), "back to the default");
    }
}
