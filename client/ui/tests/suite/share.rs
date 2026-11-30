//! Sharing a screen and watching one inside a call: the share panel, the cards of a shared screen and their bars, the
//! connection popover's own video and the toast that offers to share again.

use std::time::Instant;

use choices::{Ceiling, Codec, EncoderOption, EncodesOn, FrameRate, QualityPick, Resolution};
use i_slint_backend_testing::AccessibleRole;
use proto::rules::Grants;
use proto::video::Video;
use screens::harness::{self, Clock, sharer_in_call, watching_bo};
use screens::{
    CallMessage, CameraSent, Health, Outgoing, PlaceId, PlaceMessage, RateMessage, RoomEvent, Route, ShareState,
    Shared, Track, Watched, Window, WindowMessage,
};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition};
use ui::headless::{self, Drawn};
use words::{Phrase, Sentence};

use crate::common::{SIZE, all, click, control, hover, key, labels, said, settle, shown, shows, texts, typed};
use crate::fixtures::WORDS;

fn clock() -> Clock {
    Clock(Instant::now())
}

fn tell(window: &mut Window, id: PlaceId, message: CallMessage) {
    harness::tell(window, &clock(), id, PlaceMessage::Call(message));
}

fn call_message(heard: &WindowMessage) -> Option<&CallMessage> {
    match heard {
        WindowMessage::At(_, PlaceMessage::Call(message)) => Some(message),
        _ => None,
    }
}

fn outgoing() -> Outgoing {
    Outgoing {
        codec: "H.264".into(),
        encoder: Route::Hardware { via: "VA-API".into() },
        width: 1920,
        height: 1080,
        scaled_from: None,
        frame_rate: Some(60),
        bits_per_second: 8_000_000,
        frames: 4_210,
        key_frames_made: 2,
        key_frames_asked: 1,
        resent_bytes: 12_400,
        restarts: 1,
        limited: false,
        reduced: None,
    }
}

fn camera() -> Outgoing {
    Outgoing {
        width: 1280,
        height: 720,
        frame_rate: Some(30),
        bits_per_second: 1_500_000,
        frames: 54_210,
        key_frames_made: 1,
        key_frames_asked: 0,
        resent_bytes: 0,
        restarts: 0,
        ..outgoing()
    }
}

fn sharing(then: impl FnOnce(&mut Window, PlaceId)) -> Window {
    let (mut window, place) = sharer_in_call(&clock());
    tell(&mut window, place, CallMessage::Starting);
    let started = Shared::Started { width: 1920, height: 1080, encoder: Route::Hardware { via: "VA-API".into() } };
    tell(&mut window, place, CallMessage::Shared(started));
    tell(&mut window, place, CallMessage::Shared(Shared::Looked(outgoing())));
    then(&mut window, place);
    window
}

fn panel_open(encoders: &[Codec]) -> (Window, PlaceId) {
    let (mut window, place) = sharer_in_call(&clock());
    let options = encoders.iter().map(|codec| EncoderOption { codec: *codec, on: EncodesOn::GraphicsCard }).collect();
    window.update(WindowMessage::Encoders(options), clock().at());
    tell(&mut window, place, CallMessage::ToggleShare);
    (window, place)
}

fn with_sound(window: &mut Window, place: PlaceId) {
    let started = RoomEvent::Started { user_id: harness::member("bo"), track: Track::ScreenAudio };
    tell(window, place, CallMessage::Room(started));
}

fn screen_of(name: &str) -> String {
    WORDS.say(&Sentence::ScreenOf(name.into()))
}

fn right_click(drawn: &Drawn, at: LogicalPosition) {
    let window = drawn.shown.component().window();
    let button = PointerEventButton::Right;
    window.dispatch_event(WindowEvent::PointerMoved { position: at });
    window.dispatch_event(WindowEvent::PointerPressed { position: at, button });
    window.dispatch_event(WindowEvent::PointerReleased { position: at, button });
}

fn visible(drawn: &Drawn, role: AccessibleRole, label: &str) -> bool {
    all(drawn, role, label).iter().any(|found| found.element.computed_opacity() > 0.0)
}

fn text_top(drawn: &Drawn, text: &str) -> f32 {
    headless::laid(drawn.shown.component())
        .into_iter()
        .find(|(element, _)| {
            headless::is_a(element, "Text") && element.accessible_label().is_some_and(|label| label == text)
        })
        .map(|(element, _)| element.absolute_position().y)
        .unwrap_or_else(|| panic!("no text {text:?}; shown: {:#?}", texts(drawn)))
}

fn sweep(drawn: &Drawn, stops: usize, press: impl Fn(&Drawn)) -> Vec<WindowMessage> {
    let mut heard = Vec::new();
    for _ in 0..stops {
        key(drawn, Key::Tab);
        press(drawn);
        heard.extend(said(drawn));
    }
    heard
}

fn spaced(drawn: &Drawn) {
    typed(drawn, " ");
}

fn entered(drawn: &Drawn) {
    key(drawn, Key::Return);
}

#[test]
fn the_custom_bitrate_has_a_slider_and_a_field_and_says_what_it_makes_or_why_not() {
    let rate_name = WORDS.phrase(Phrase::ShareRateLabel);
    for (typed_rate, accepted) in [("2.5", true), ("45", false)] {
        let (mut window, place) = panel_open(&[Codec::H264]);
        tell(&mut window, place, CallMessage::Rate(RateMessage::Custom));
        tell(&mut window, place, CallMessage::Rate(RateMessage::Typed(typed_rate.into())));
        let drawn = shown(window);
        let slider = control(&drawn, AccessibleRole::Slider, &rate_name);
        assert_eq!(slider.element.accessible_value().as_deref(), Some(typed_rate), "the slider stands at {typed_rate}");
        assert!(shows(&drawn, AccessibleRole::TextInput, &rate_name), "{:#?}", labels(&drawn));
        let place = drawn.window.open().expect("a server open");
        let note = place.call().and_then(|call| call.rate_note()).expect("a note under the rate");
        let line = WORDS.say(&note);
        assert!(texts(&drawn).contains(&line), "{accepted}: the note says {line:?}: {:#?}", texts(&drawn));
    }
}

#[test]
fn the_bitrate_row_ascends_to_automatic_then_custom_whose_press_opens_its_field() {
    let (window, _) = panel_open(&[Codec::H264]);
    let mut drawn = shown(window);
    let radios: Vec<String> =
        labels(&drawn).into_iter().filter_map(|shown| shown.strip_prefix("RadioButton ").map(str::to_string)).collect();
    let mut bitrate: Vec<String> = Ceiling::ALL.iter().map(|ceiling| WORDS.ceiling(*ceiling)).collect();
    bitrate.push(WORDS.phrase(Phrase::Custom).to_string());
    assert!(radios.windows(bitrate.len()).any(|row| row == bitrate), "{radios:?}");
    let resolutions: Vec<String> = Resolution::ALL.iter().map(|size| WORDS.resolution(*size)).collect();
    assert!(radios.windows(resolutions.len()).any(|row| row == resolutions), "{radios:?}");
    let custom = control(&drawn, AccessibleRole::RadioButton, &WORDS.phrase(Phrase::Custom));
    click(&drawn, custom.centre);
    let heard = said(&drawn);
    assert!(
        heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::Rate(RateMessage::Custom)))),
        "{heard:?}"
    );
    settle(&mut drawn);
}

#[test]
fn the_share_panel_offers_the_picker_and_sends_it_by_a_press_or_the_keyboard() {
    let (mut window, place) = panel_open(&[Codec::H264, Codec::Av1]);
    tell(&mut window, place, CallMessage::Quality(QualityPick::Ceiling(Ceiling::Mbit8)));
    tell(&mut window, place, CallMessage::Quality(QualityPick::WindowSound(false)));
    let drawn = shown(window);
    assert!(shows(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::ShareToCall)), "{:#?}", labels(&drawn));
    for name in [Phrase::ShareResolution, Phrase::ShareFrameRate, Phrase::ShareBitrateHeading, Phrase::ShareCodec] {
        assert!(shows(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(name)), "{name:?}");
    }
    let screen = control(&drawn, AccessibleRole::Switch, &WORDS.phrase(Phrase::ShareScreenSound));
    let window_sound = control(&drawn, AccessibleRole::Switch, &WORDS.phrase(Phrase::ShareWindowSound));
    assert_eq!(
        (screen.element.accessible_checked(), window_sound.element.accessible_checked()),
        (Some(true), Some(false))
    );

    let open = drawn.window.open().expect("a server open");
    let call = open.call().expect("the call");
    let codecs = Codec::offered(drawn.window.encoders());
    let quality = call.quality();
    let mut expected: Vec<CallMessage> = Vec::new();
    expected.extend(Resolution::ALL.iter().map(|size| CallMessage::Quality(QualityPick::Resolution(*size))));
    expected.extend(FrameRate::ALL.iter().map(|rate| CallMessage::Quality(QualityPick::FrameRate(*rate))));
    expected.extend(Ceiling::ALL.iter().map(|ceiling| CallMessage::Quality(QualityPick::Ceiling(*ceiling))));
    expected.push(CallMessage::Rate(RateMessage::Custom));
    expected.extend(codecs.iter().map(|codec| CallMessage::Quality(QualityPick::Codec(*codec))));
    expected.push(CallMessage::Quality(QualityPick::ScreenSound(!quality.sound.screen)));
    expected.push(CallMessage::Quality(QualityPick::WindowSound(!quality.sound.window)));
    expected.push(CallMessage::ChooseScreen);
    let expected: Vec<String> = expected.iter().map(|message| format!("{message:?}")).collect();
    for press in [spaced as fn(&Drawn), entered] {
        // Each sweep from the window as it opens, so neither starts where the other left the focus.
        let (mut window, place) = panel_open(&[Codec::H264, Codec::Av1]);
        tell(&mut window, place, CallMessage::Quality(QualityPick::Ceiling(Ceiling::Mbit8)));
        tell(&mut window, place, CallMessage::Quality(QualityPick::WindowSound(false)));
        let drawn = shown(window);
        let heard: Vec<String> =
            sweep(&drawn, 200, press).iter().filter_map(call_message).map(|message| format!("{message:?}")).collect();
        let end = heard.iter().position(|message| message == "ChooseScreen").expect("the picker is reached");
        let panel: Vec<&String> = heard[..=end].iter().filter(|message| expected.contains(message)).collect();
        assert_eq!(panel, expected.iter().collect::<Vec<_>>(), "Tab reaches each choice, each switch, then the picker");
    }
}

#[test]
fn a_shared_screen_is_a_card_waiting_playing_or_unshown_and_one_s_own_stops() {
    let (window, _) = sharer_in_call(&clock());
    let drawn = shown(window);
    assert!(
        shows(&drawn, AccessibleRole::ProgressIndicator, &WORDS.phrase(Phrase::ShareWaiting)),
        "waiting: {:#?}",
        labels(&drawn)
    );

    let (mut window, place) = sharer_in_call(&clock());
    let failed = words::Failure::ScreenSilent;
    let unshown = Watched::Failed { user_id: harness::member("bo"), video: Video::Screen, failed: failed.clone() };
    tell(&mut window, place, CallMessage::Watched(unshown));
    let drawn = shown(window);
    let sentence = WORDS.say(&words::failure::of(&failed));
    assert!(texts(&drawn).contains(&sentence), "unshown says why: {:#?}", texts(&drawn));
    let card = control(&drawn, AccessibleRole::Groupbox, &screen_of("Bo"));
    let inside = |found: &crate::common::Found| {
        found.centre.x >= card.at.x
            && found.centre.x <= card.at.x + card.size.width
            && found.centre.y >= card.at.y
            && found.centre.y <= card.at.y + card.size.height
    };
    let asked: Vec<_> =
        all(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::StopSharing)).into_iter().filter(&inside).collect();
    assert!(asked.is_empty(), "someone's screen asks nothing: it plays, or says why not");

    let own = sharing(|window, place| tell(window, place, CallMessage::Shared(Shared::Unshown)));
    let drawn = shown(own);
    let title = WORDS.phrase(Phrase::YourScreen);
    let card = control(&drawn, AccessibleRole::Groupbox, &title);
    let stops: Vec<_> = all(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::StopSharing))
        .into_iter()
        .filter(|found| {
            found.centre.x >= card.at.x
                && found.centre.x <= card.at.x + card.size.width
                && found.centre.y >= card.at.y
                && found.centre.y <= card.at.y + card.size.height
        })
        .collect();
    assert_eq!(stops.len(), 1, "this account's own card, showing nothing, offers to stop");
    click(&drawn, stops[0].centre);
    let heard = said(&drawn);
    assert!(heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::ToggleShare))), "{heard:?}");
}

#[test]
fn a_right_click_on_a_playing_screen_with_a_sound_opens_its_popover() {
    let sound = |with: bool| {
        let (mut window, place) = watching_bo(&clock());
        if with {
            with_sound(&mut window, place);
        }
        shown(window)
    };
    for (with, opens) in [(true, true), (false, false)] {
        let drawn = sound(with);
        let card = control(&drawn, AccessibleRole::Groupbox, &screen_of("Bo"));
        click(&drawn, card.centre);
        assert!(said(&drawn).is_empty(), "a left click opens nothing");
        right_click(&drawn, card.centre);
        let heard = said(&drawn);
        let popover = heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::ShareSound(_))));
        assert_eq!(popover, opens, "sound {with}: {heard:?}");
    }
}

#[test]
fn a_watched_screens_sound_not_carried_is_said_over_its_picture_beside_its_name() {
    let (mut window, place) = watching_bo(&clock());
    let refused = Some(words::Failure::ShareSoundNotCarried);
    tell(&mut window, place, CallMessage::Watched(Watched::Sound { user_id: harness::member("bo"), refused }));
    let drawn = shown(window);
    let line = WORDS.said(&words::failure::of(&words::Failure::ShareSoundNotCarried));
    let heard = texts(&drawn);
    assert!(heard.contains(&line), "the line is on the card: {heard:#?}");
    assert!(heard.contains(&screen_of("Bo")), "beside whose screen it is: {heard:#?}");
}

#[test]
fn a_watched_stream_this_computer_cannot_keep_up_with_says_so_above_its_name() {
    let (mut window, place) = watching_bo(&clock());
    let refused = Some(words::Failure::ShareSoundNotCarried);
    tell(&mut window, place, CallMessage::Watched(Watched::Sound { user_id: harness::member("bo"), refused }));
    let behind = harness::picture_of("bo");
    let behind = screens::ShareCard { state: ShareState::Behind, ..behind };
    tell(&mut window, place, CallMessage::Watched(Watched::Card(behind)));
    let drawn = shown(window);
    let behind = WORDS.phrase(Phrase::CantKeepUp).to_string();
    let unheard = WORDS.say(&words::failure::of(&words::Failure::ShareSoundNotCarried));
    let (behind_at, unheard_at, name_at) =
        (text_top(&drawn, &behind), text_top(&drawn, &unheard), text_top(&drawn, &screen_of("Bo")));
    assert!(behind_at < unheard_at && unheard_at < name_at, "behind, then the sound, then the name");
}

#[test]
fn a_double_click_on_a_watched_screen_goes_full_screen_and_a_bar_press_does_not() {
    let drawn = shown(watching_bo(&clock()).0);
    let card = control(&drawn, AccessibleRole::Groupbox, &screen_of("Bo"));
    click(&drawn, card.centre);
    click(&drawn, card.centre);
    let heard = said(&drawn);
    assert!(heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::FullScreen(_)))), "{heard:?}");

    let drawn = shown(watching_bo(&clock()).0);
    let card = control(&drawn, AccessibleRole::Groupbox, &screen_of("Bo"));
    hover(&drawn, card.centre);
    let pin = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::PinScreen));
    click(&drawn, pin.centre);
    click(&drawn, pin.centre);
    let heard = said(&drawn);
    let pins = heard.iter().filter(|message| matches!(call_message(message), Some(CallMessage::Pin(_)))).count();
    assert_eq!(pins, 2, "the bar's own button, twice: {heard:?}");
    assert!(
        !heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::FullScreen(_)))),
        "{heard:?}"
    );
}

/// A card's bar shows while the pointer is over the card and goes when it leaves, though a press on the bar had
/// just pinned it.
#[test]
fn a_cards_bar_shows_while_the_pointer_is_over_it_and_goes_with_it_after_a_press() {
    let mut drawn = shown(watching_bo(&clock()).0);
    let pin = WORDS.phrase(Phrase::PinScreen);
    assert!(!visible(&drawn, AccessibleRole::Button, &pin), "away, the bar is hidden");
    let card = control(&drawn, AccessibleRole::Groupbox, &screen_of("Bo"));
    hover(&drawn, card.centre);
    settle(&mut drawn);
    assert!(visible(&drawn, AccessibleRole::Button, &pin), "the pointer over the card shows its bar");
    let found = control(&drawn, AccessibleRole::Button, &pin);
    hover(&drawn, found.centre);
    click(&drawn, found.centre);
    let heard = said(&drawn);
    assert!(heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::Pin(_)))), "{heard:?}");
    hover(&drawn, LogicalPosition::new(4.0, SIZE.height as f32 - 4.0));
    settle(&mut drawn);
    assert!(!visible(&drawn, AccessibleRole::Button, &pin), "the pointer gone, the bar goes, the press made no odds");
}

/// A card's hidden bar is not read out until the first Tab in the window; then it shows as it does under the pointer,
/// Tab reaches its controls, Enter pressing one, and it hides again once the pointer moves.
#[test]
fn a_hidden_bar_is_shown_by_the_first_tab_as_under_the_pointer_until_the_pointer_moves() {
    let about = WORDS.phrase(Phrase::AboutPicture);
    let pin = WORDS.phrase(Phrase::PinScreen);
    let mut hovered = shown(watching_bo(&clock()).0);
    let card = control(&hovered, AccessibleRole::Groupbox, &screen_of("Bo"));
    hover(&hovered, card.centre);
    settle(&mut hovered);
    assert!(visible(&hovered, AccessibleRole::Button, &about), "under the pointer the bar shows");
    let under = hovered.draw();

    let mut drawn = shown(watching_bo(&clock()).0);
    assert!(!visible(&drawn, AccessibleRole::Button, &about), "a control nobody sees is not read out");
    key(&drawn, Key::Tab);
    settle(&mut drawn);
    assert!(visible(&drawn, AccessibleRole::Button, &about), "the first Tab shows it");
    let by_tab = drawn.draw();
    let width = SIZE.width as usize;
    let differing = (card.at.y as usize..(card.at.y + card.size.height) as usize)
        .flat_map(|y| (card.at.x as usize..(card.at.x + card.size.width) as usize).map(move |x| y * width + x))
        .filter(|at| under[*at].r.abs_diff(by_tab[*at].r) > 8 || under[*at].g.abs_diff(by_tab[*at].g) > 8)
        .count();
    let area = (card.size.width * card.size.height) as usize;
    assert!(differing * 100 < area, "as under the pointer: {differing} of {area} pixels differ");
    let on_pin = |drawn: &Drawn| {
        ui::headless::focused(drawn.shown.component()).is_some_and(|focused| {
            all(drawn, AccessibleRole::Button, &pin)
                .iter()
                .any(|found| found.element.absolute_position() == focused.absolute_position())
        })
    };
    for _ in 0..120 {
        if on_pin(&drawn) {
            break;
        }
        key(&drawn, Key::Tab);
        settle(&mut drawn);
    }
    assert!(on_pin(&drawn), "Tab reaches Pin in the bar");
    key(&drawn, Key::Return);
    let heard = said(&drawn);
    assert!(
        heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::Pin(_)))),
        "Tab reaches the bar's controls: {heard:?} ({pin})"
    );
    hover(&drawn, LogicalPosition::new(4.0, SIZE.height as f32 - 4.0));
    settle(&mut drawn);
    assert!(!visible(&drawn, AccessibleRole::Button, &about), "the pointer moved: the bar is the pointer's again");
}

fn both_videos(shown_video: Video) -> Window {
    let grants = Grants::from_words(&["SHARE_SCREEN", "SHARE_CAMERA"]);
    let (mut window, place) = harness::moderator_in_call(&clock(), screens::RolePlace::BOTTOM, grants);
    let encoders = [EncoderOption { codec: Codec::H264, on: EncodesOn::GraphicsCard }];
    window.update(WindowMessage::Encoders(encoders.to_vec()), clock().at());
    tell(&mut window, place, CallMessage::Starting);
    let started = Shared::Started { width: 1920, height: 1080, encoder: Route::Hardware { via: "VA-API".into() } };
    tell(&mut window, place, CallMessage::Shared(started));
    tell(&mut window, place, CallMessage::Shared(Shared::Looked(outgoing())));
    tell(&mut window, place, CallMessage::ToggleCamera);
    let started = CameraSent::Started { width: 1280, height: 720, encoder: Route::Software };
    tell(&mut window, place, CallMessage::Camera(started));
    tell(&mut window, place, CallMessage::Camera(CameraSent::Looked(camera())));
    tell(&mut window, place, CallMessage::Health(Health::default()));
    tell(&mut window, place, CallMessage::ShowOwn(shown_video));
    tell(&mut window, place, CallMessage::Stats);
    window
}

#[test]
fn sharing_with_the_camera_on_shows_a_tab_each_and_the_picked_one_s_rows_at_the_height_of_one() {
    let alone = sharing(|window, place| {
        tell(window, place, CallMessage::Health(Health::default()));
        tell(window, place, CallMessage::Stats);
    });
    let title = WORDS.phrase(Phrase::StatsTitle);
    let alone = control(&shown(alone), AccessibleRole::Groupbox, &title).size.height;
    let tabbed = control(&shown(both_videos(Video::Camera)), AccessibleRole::Groupbox, &title).size.height;
    assert!(tabbed - alone < 24.0, "the tabs cost no more than a heading's height again: {alone} and {tabbed}");
}

#[test]
fn a_tab_of_one_s_own_video_sends_the_video_it_shows_and_names_the_group_for_a_screen_reader() {
    let drawn = shown(both_videos(Video::Screen));
    assert!(shows(&drawn, AccessibleRole::RadioGroup, &WORDS.phrase(Phrase::StatsYourVideo)), "{:#?}", labels(&drawn));
    let tab = control(&drawn, AccessibleRole::RadioButton, &WORDS.phrase(Phrase::StatsYourCamera));
    click(&drawn, tab.centre);
    let heard = said(&drawn);
    assert!(
        heard.iter().any(|message| matches!(call_message(message), Some(CallMessage::ShowOwn(Video::Camera)))),
        "{heard:?}"
    );
}

#[test]
fn a_toast_that_offers_to_share_again_has_its_button_beside_the_sentence() {
    let (mut window, place) = sharer_in_call(&clock());
    tell(&mut window, place, CallMessage::Starting);
    tell(&mut window, place, CallMessage::Shared(Shared::Failed(words::Failure::ScreenSilent)));
    let drawn = shown(window);
    let toast = drawn.window.toast().expect("the share failed, and says so");
    let sentence = WORDS.say(toast.said());
    let action = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::ShareAgain));
    let away = control(&drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Dismiss));
    let line = control(&drawn, AccessibleRole::Text, &sentence);
    assert!((action.centre.y - line.centre.y).abs() < line.size.height, "beside the sentence");
    assert!(action.centre.x > line.centre.x && action.centre.x < away.centre.x, "the action, then the \u{2715}");
    let heard = sweep(&drawn, 200, entered);
    let first = heard.iter().find(|message| matches!(message, WindowMessage::ToastAct | WindowMessage::DismissToast));
    assert!(matches!(first, Some(WindowMessage::ToastAct)), "the action comes first, then the \u{2715}: {first:?}");
}

/// `card` told to the model of `drawn` and the window shown again.
fn told(drawn: &mut Drawn, card: screens::ShareCard) {
    let place = drawn.window.open().expect("a server open").id();
    tell(&mut drawn.window, place, CallMessage::Watched(Watched::Card(card)));
    drawn.shown.show(&drawn.window);
    settle(drawn);
}

/// The popover about a watched picture says each line the model makes of it, and the lines follow the card while it
/// is open: a decoder fallen back to the processor is said in its place.
#[test]
fn the_popover_about_a_watched_picture_says_the_models_lines_and_follows_its_card() {
    let (mut window, place) = watching_bo(&clock());
    tell(&mut window, place, CallMessage::ToggleInfo(harness::member("bo")));
    let mut drawn = shown(window);
    let lines = |card: &screens::ShareCard| {
        screens::About::watched(card, "Bo", &WORDS).lines(&WORDS).into_iter().map(|line| line.said).collect::<Vec<_>>()
    };
    let hardware = harness::picture_of("bo");
    let shown_now = texts(&drawn);
    for line in lines(&hardware) {
        assert!(shown_now.contains(&line), "{line:?} in {shown_now:#?}");
    }
    let software = screens::ShareCard { decoder: Route::Software, ..harness::picture_of("bo") };
    told(&mut drawn, software.clone());
    let shown_now = texts(&drawn);
    for line in lines(&software) {
        assert!(shown_now.contains(&line), "{line:?} in {shown_now:#?}");
    }
    let gone: Vec<String> = lines(&hardware).into_iter().filter(|line| !lines(&software).contains(line)).collect();
    assert!(
        !gone.is_empty() && gone.iter().all(|line| !shown_now.contains(line)),
        "the hardware path is gone: {gone:?}"
    );
}

/// A watched screen whose connection is being made again says so over its card, and stops saying it once it is back.
#[test]
fn a_watched_screen_that_reconnects_says_so_until_it_is_back() {
    let mut drawn = shown(watching_bo(&clock()).0);
    let line = WORDS.say(&Sentence::ReconnectingTo("Bo".into()));
    assert!(!texts(&drawn).contains(&line), "live: {:#?}", texts(&drawn));
    told(&mut drawn, screens::ShareCard { state: ShareState::Reconnecting, ..harness::picture_of("bo") });
    assert!(texts(&drawn).contains(&line), "reconnecting: {:#?}", texts(&drawn));
    told(&mut drawn, harness::picture_of("bo"));
    assert!(!texts(&drawn).contains(&line), "back: {:#?}", texts(&drawn));
}

/// The share panel's codec row says where the codec it sends is encoded: by the processor where no graphics card here
/// encodes it, else by the graphics card.
#[test]
fn the_codec_row_says_whether_the_processor_or_the_graphics_card_encodes() {
    for (on, said) in
        [(EncodesOn::Processor, Phrase::SoftwareEncoded), (EncodesOn::GraphicsCard, Phrase::HardwareEncoded)]
    {
        let (mut window, place) = sharer_in_call(&clock());
        window.update(WindowMessage::Encoders(vec![EncoderOption { codec: Codec::H264, on }]), clock().at());
        tell(&mut window, place, CallMessage::ToggleShare);
        let drawn = shown(window);
        let line = WORDS.phrase(said).to_string();
        assert!(texts(&drawn).contains(&line), "{on:?}: {line:?} in {:#?}", texts(&drawn));
    }
}

/// The connection popover has a section for this account's own share only while it shares, naming its encoder; the
/// section goes once the share stops.
#[test]
fn the_stats_popover_has_a_section_for_ones_own_share_only_while_it_shares() {
    let window = sharing(|window, place| {
        tell(window, place, CallMessage::Health(Health::default()));
        tell(window, place, CallMessage::Stats);
    });
    let mut drawn = shown(window);
    let heading = WORDS.phrase(Phrase::StatsYourShare).to_string();
    let encoder = screens::encoder_row(&outgoing().encoder, &WORDS);
    let shown_now = texts(&drawn);
    assert!(shown_now.contains(&heading) && shown_now.contains(&encoder), "{shown_now:#?}");
    let place = drawn.window.open().expect("a server open").id();
    tell(&mut drawn.window, place, CallMessage::Shared(Shared::Stopped));
    drawn.shown.show(&drawn.window);
    settle(&mut drawn);
    assert!(shows(&drawn, AccessibleRole::Groupbox, &WORDS.phrase(Phrase::StatsTitle)), "the popover stays open");
    assert!(!texts(&drawn).contains(&heading), "{:#?}", texts(&drawn));
}

/// One's own camera encoded by the processor says so in its section's encoder row.
#[test]
fn the_stats_popover_says_ones_own_camera_is_software_encoded() {
    let mut window = both_videos(Video::Camera);
    let place = window.open().expect("a server open").id();
    let looked = Outgoing { encoder: Route::Software, ..camera() };
    tell(&mut window, place, CallMessage::Camera(CameraSent::Looked(looked)));
    let drawn = shown(window);
    let encoder = screens::encoder_row(&Route::Software, &WORDS);
    assert!(texts(&drawn).contains(&encoder), "{encoder:?} in {:#?}", texts(&drawn));
}

#[test]
fn a_card_the_keyboard_reaches_is_ringed() {
    let ring =
        design::Palette::with_contrast(design::Scheme::Dark, design::Accent::DEFAULT, design::Contrast::Standard)
            .color(design::Role::Accent(design::AccentRole::Ring));
    let mut drawn = shown(watching_bo(&clock()).0);
    let card = control(&drawn, AccessibleRole::Groupbox, &screen_of("Bo"));
    let ringed = |drawn: &Drawn| {
        let (frame, width) = (drawn.draw(), SIZE.width as usize);
        (card.at.y as usize..(card.at.y + card.size.height) as usize)
            .flat_map(|y| (card.at.x as usize..(card.at.x + card.size.width) as usize).map(move |x| y * width + x))
            .filter(|at| {
                let pixel = frame[*at];
                pixel.r.abs_diff(ring.r) <= 8 && pixel.g.abs_diff(ring.g) <= 8 && pixel.b.abs_diff(ring.b) <= 8
            })
            .count()
    };
    let before = ringed(&drawn);
    let on_card = |drawn: &Drawn| {
        headless::focused(drawn.shown.component()).is_some_and(|focused| {
            let (at, size) = (focused.absolute_position(), focused.size());
            (at.x - card.at.x).abs() < 1.0
                && (at.y - card.at.y).abs() < 1.0
                && (size.width - card.size.width).abs() < 1.0
        })
    };
    for _ in 0..120 {
        if on_card(&drawn) {
            break;
        }
        key(&drawn, Key::Tab);
        settle(&mut drawn);
    }
    assert!(on_card(&drawn), "Tab reaches the card");
    assert!(ringed(&drawn) > before + 100, "and its edge shows where the keyboard is");
}

/// Room for the share panel and the popovers to show whole.
const ROOMY: slint::PhysicalSize = slint::PhysicalSize::new(1280, 1000);

/// `window` drawn in `scheme`, `then` done to it, and the part `part` finds cut out with a margin round it.
fn cut(
    window: Window,
    scheme: design::Scheme,
    then: impl FnOnce(&mut Drawn),
    part: impl FnOnce(&Drawn) -> crate::common::Found,
) -> ui::refs::Frame {
    let mut drawn = crate::common::drawn_in(window, scheme, ROOMY);
    then(&mut drawn);
    settle(&mut drawn);
    let found = part(&drawn);
    crate::common::cropped(&drawn, &found, 12.0)
}

/// Nothing done to the window before it is cut.
fn still(_: &mut Drawn) {}

/// The pointer over the middle of `found`, the window settled.
fn over(drawn: &mut Drawn, found: &crate::common::Found) {
    hover(drawn, found.centre);
    settle(drawn);
}

/// The Share control in the call's bar, named `label`.
fn share_control(drawn: &Drawn, label: &str) -> crate::common::Found {
    crate::common::control_in(drawn, &crate::common::part(drawn, "CallBar"), AccessibleRole::Button, label)
}

#[test]
fn the_share_button_in_each_state_is_the_reference_in_both_schemes() {
    let share = WORDS.phrase(Phrase::ShareScreen).to_string();
    let stop = WORDS.phrase(Phrase::StopSharing).to_string();
    for scheme in design::Scheme::ALL {
        let bar = |drawn: &Drawn| crate::common::part(drawn, "CallBar");
        let frames = [
            cut(sharer_in_call(&clock()).0, scheme, still, bar),
            cut(sharer_in_call(&clock()).0, scheme, |drawn| over(drawn, &share_control(drawn, &share)), bar),
            cut(sharing(|_, _| {}), scheme, |drawn| over(drawn, &share_control(drawn, &stop)), bar),
        ];
        ui::refs::assert(&crate::common::named_in("share-button", scheme), &crate::common::side_by_side(&frames));
    }
}

/// `name` in `scheme` is the reference `frames` make side by side.
fn strip(name: &str, scheme: design::Scheme, frames: &[ui::refs::Frame]) {
    ui::refs::assert(&crate::common::named_in(name, scheme), &crate::common::side_by_side(frames));
}

/// The share panel open.
fn panel(drawn: &Drawn) -> crate::common::Found {
    crate::common::part(drawn, "SharePanel")
}

#[test]
fn the_share_panel_is_the_reference_with_its_presets_a_custom_rate_a_refused_one_and_the_processor() {
    let custom = |typed_rate: &str| {
        let (mut window, place) = panel_open(&[Codec::H264]);
        tell(&mut window, place, CallMessage::Rate(RateMessage::Custom));
        tell(&mut window, place, CallMessage::Rate(RateMessage::Typed(typed_rate.into())));
        window
    };
    let presets = || {
        let (mut window, place) = panel_open(&[Codec::H264, Codec::Av1]);
        tell(&mut window, place, CallMessage::Quality(QualityPick::Ceiling(Ceiling::Mbit8)));
        tell(&mut window, place, CallMessage::Quality(QualityPick::WindowSound(false)));
        window
    };
    let processor = || {
        let (mut window, place) = sharer_in_call(&clock());
        let encoders = vec![
            EncoderOption { codec: Codec::H264, on: EncodesOn::GraphicsCard },
            EncoderOption { codec: Codec::Av1, on: EncodesOn::Processor },
        ];
        window.update(WindowMessage::Encoders(encoders), clock().at());
        tell(&mut window, place, CallMessage::ToggleShare);
        tell(&mut window, place, CallMessage::Quality(QualityPick::Codec(Codec::Av1)));
        window
    };
    for scheme in design::Scheme::ALL {
        strip("share-panel", scheme, &[cut(presets(), scheme, still, panel)]);
        strip("share-panel-custom", scheme, &[cut(custom("2.5"), scheme, still, panel)]);
        strip("share-panel-custom-refused", scheme, &[cut(custom("45"), scheme, still, panel)]);
        strip("share-panel-processor", scheme, &[cut(processor(), scheme, still, panel)]);
    }
}

/// The card of `title` on the stage.
fn card_of(title: String) -> impl FnOnce(&Drawn) -> crate::common::Found {
    move |drawn| control(drawn, AccessibleRole::Groupbox, &title)
}

#[test]
fn a_shared_screens_card_is_the_reference_waiting_playing_unshown_starting_and_ones_own_unshown() {
    let unshown = || {
        let (mut window, place) = sharer_in_call(&clock());
        let failed = words::Failure::ScreenSilent;
        let watched = Watched::Failed { user_id: harness::member("bo"), video: Video::Screen, failed };
        tell(&mut window, place, CallMessage::Watched(watched));
        window
    };
    let starting = || {
        let (mut window, place) = sharer_in_call(&clock());
        tell(&mut window, place, CallMessage::Starting);
        window
    };
    let own_unshown = || sharing(|window, place| tell(window, place, CallMessage::Shared(Shared::Unshown)));
    let (bo, own) = (screen_of("Bo"), WORDS.phrase(Phrase::YourScreen).to_string());
    for scheme in design::Scheme::ALL {
        let frames = [
            cut(sharer_in_call(&clock()).0, scheme, still, card_of(bo.clone())),
            cut(watching_bo(&clock()).0, scheme, still, card_of(bo.clone())),
            cut(unshown(), scheme, still, card_of(bo.clone())),
            cut(starting(), scheme, still, card_of(own.clone())),
            cut(own_unshown(), scheme, still, card_of(own.clone())),
        ];
        strip("screen-card", scheme, &frames);
    }
}

#[test]
fn a_watched_screen_reconnecting_or_behind_is_the_reference_in_both_schemes() {
    let told_card = |state: ShareState, unheard: bool| {
        let (mut window, place) = watching_bo(&clock());
        if unheard {
            let refused = Some(words::Failure::ShareSoundNotCarried);
            tell(&mut window, place, CallMessage::Watched(Watched::Sound { user_id: harness::member("bo"), refused }));
        }
        let card = screens::ShareCard { state, ..harness::picture_of("bo") };
        tell(&mut window, place, CallMessage::Watched(Watched::Card(card)));
        window
    };
    let bo = screen_of("Bo");
    for scheme in design::Scheme::ALL {
        let reconnecting = cut(told_card(ShareState::Reconnecting, false), scheme, still, card_of(bo.clone()));
        strip("screen-card-reconnecting", scheme, &[reconnecting]);
        let frames = [
            cut(told_card(ShareState::Behind, false), scheme, still, card_of(bo.clone())),
            cut(told_card(ShareState::Behind, true), scheme, still, card_of(bo.clone())),
        ];
        strip("screen-card-behind", scheme, &frames);
    }
}

#[test]
fn a_cards_bar_is_the_reference_away_under_the_pointer_and_on_ones_own() {
    let (bo, own) = (screen_of("Bo"), WORDS.phrase(Phrase::YourScreen).to_string());
    let hovered = |title: String| {
        move |drawn: &mut Drawn| {
            let card = control(drawn, AccessibleRole::Groupbox, &title);
            over(drawn, &card);
        }
    };
    for scheme in design::Scheme::ALL {
        let frames = [
            cut(watching_bo(&clock()).0, scheme, still, card_of(bo.clone())),
            cut(watching_bo(&clock()).0, scheme, hovered(bo.clone()), card_of(bo.clone())),
            cut(sharing(|_, _| {}), scheme, hovered(own.clone()), card_of(own.clone())),
        ];
        strip("card-bar", scheme, &frames);
    }
}

/// The popover about a picture, open.
fn info(drawn: &Drawn) -> crate::common::Found {
    crate::common::part(drawn, "InfoPanel")
}

#[test]
fn the_popover_about_a_picture_is_the_reference_watched_and_ones_own() {
    let watched = |card: screens::ShareCard| {
        let (mut window, place) = watching_bo(&clock());
        tell(&mut window, place, CallMessage::Watched(Watched::Card(card)));
        tell(&mut window, place, CallMessage::ToggleInfo(harness::member("bo")));
        window
    };
    let own = |looked: Outgoing| {
        sharing(|window, place| {
            tell(window, place, CallMessage::Shared(Shared::Looked(looked)));
            tell(window, place, CallMessage::ToggleOwnInfo);
        })
    };
    for scheme in design::Scheme::ALL {
        let frames = [
            cut(watched(harness::picture_of("bo")), scheme, still, info),
            cut(
                watched(screens::ShareCard { decoder: Route::Software, ..harness::picture_of("bo") }),
                scheme,
                still,
                info,
            ),
        ];
        strip("picture-info", scheme, &frames);
        let frames = [
            cut(own(outgoing()), scheme, still, info),
            cut(own(Outgoing { limited: true, ..outgoing() }), scheme, still, info),
            cut(watched(screens::ShareCard { dropped: 37, ..harness::picture_of("bo") }), scheme, still, info),
        ];
        strip("picture-info-notes", scheme, &frames);
    }
}

/// The connection popover, open.
fn stats(drawn: &Drawn) -> crate::common::Found {
    crate::common::part(drawn, "StatsPopover")
}

#[test]
fn the_connection_popover_with_ones_own_video_is_the_reference_in_both_schemes() {
    let shared = |looked: Outgoing| {
        sharing(|window, place| {
            tell(window, place, CallMessage::Shared(Shared::Looked(looked)));
            tell(window, place, CallMessage::Health(Health::default()));
            tell(window, place, CallMessage::Stats);
        })
    };
    let camera_only = |encoder: Route| {
        let grants = Grants::from_words(&["SHARE_CAMERA"]);
        let (mut window, place) = harness::moderator_in_call(&clock(), screens::RolePlace::BOTTOM, grants);
        tell(&mut window, place, CallMessage::ToggleCamera);
        let started = CameraSent::Started { width: 1280, height: 720, encoder: encoder.clone() };
        tell(&mut window, place, CallMessage::Camera(started));
        tell(&mut window, place, CallMessage::Camera(CameraSent::Looked(Outgoing { encoder, ..camera() })));
        tell(&mut window, place, CallMessage::Health(Health::default()));
        tell(&mut window, place, CallMessage::Stats);
        window
    };
    for scheme in design::Scheme::ALL {
        let frames = [
            cut(shared(outgoing()), scheme, still, stats),
            cut(shared(Outgoing { limited: true, ..outgoing() }), scheme, still, stats),
        ];
        strip("connection-popover-sharing", scheme, &frames);
        let frames = [
            cut(camera_only(Route::Hardware { via: "VA-API".into() }), scheme, still, stats),
            cut(camera_only(Route::Software), scheme, still, stats),
        ];
        strip("connection-popover-camera", scheme, &frames);
        let frames = [
            cut(both_videos(Video::Screen), scheme, still, stats),
            cut(both_videos(Video::Camera), scheme, still, stats),
        ];
        strip("connection-popover-both", scheme, &frames);
    }
}

#[test]
fn a_toast_that_offers_to_share_again_is_the_reference_in_both_schemes() {
    let failed = || {
        let (mut window, place) = sharer_in_call(&clock());
        tell(&mut window, place, CallMessage::Starting);
        tell(&mut window, place, CallMessage::Shared(Shared::Failed(words::Failure::ScreenSilent)));
        window
    };
    for scheme in design::Scheme::ALL {
        let toast = |drawn: &Drawn| {
            let said = WORDS.say(drawn.window.toast().expect("the share failed, and says so").said());
            let line = control(drawn, AccessibleRole::Text, &said);
            let away = control(drawn, AccessibleRole::Button, &WORDS.phrase(Phrase::Dismiss));
            crate::common::union(&[line, away])
        };
        strip("toast-share-again", scheme, &[cut(failed(), scheme, still, toast)]);
    }
}
