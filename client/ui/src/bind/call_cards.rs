//! The call's cards: each person's tile and each screen, as `screens::Card` says it, with what a person may do to
//! each kept beside it by place, since no id goes into Slint.

use super::call::{Ctx, Kept, said};
use crate::picture::{Painted, Pictures};
use crate::{AvatarView, CardFace, CardView, Glyph, MarksView, Opens, ToolView};
use proto::video::Video;
use screens::{
    Card, CardTool, Connection, Lens, Over, Pinned, PlaceMessage, Preview, Received, ShareState, Tile, WindowMessage,
};
use slint::{ModelRc, SharedString};
use terms::MemberId;
use words::{Phrase, Sentence};

/// What a person may do to the card at a place of `Call.cards`, as the messages to send.
#[derive(Default)]
pub(super) struct Acts {
    /// What each tool of its bar sends.
    pub(super) tools: Vec<WindowMessage>,
    /// A right press or the menu key.
    pub(super) menu: Option<WindowMessage>,
    /// A double-click.
    pub(super) full: Option<WindowMessage>,
    /// Resume on its veil.
    pub(super) resume: Option<WindowMessage>,
    /// Stop sharing.
    pub(super) stop: Option<WindowMessage>,
    /// Whose screen it is, which the wheel and the drag of a zoomed one are about.
    pub(super) screen: Option<MemberId>,
}

/// The face of a person with no picture, the user glyph in their colour.
pub(super) fn face(ctx: &Ctx<'_>, tile: &Tile, pictures: &mut Pictures) -> (AvatarView, slint::Color) {
    let look = ctx.person(tile.colour);
    let chosen = tile
        .user_id
        .as_ref()
        .and_then(|user_id| ctx.place.picture_of(user_id))
        .map(|file| pictures.slot(&Painted::Picture { picture: file, radius: design::Radius::Full, faint: false }));
    let (glyph, letters, letters_share) = super::place_held::standing(screens::Stand::person());
    let avatar = AvatarView {
        name: said(&tile.name),
        letters,
        letters_share,
        glyph,
        fill: super::call::rgb(look.fill),
        ink: super::call::rgb(look.on_fill),
        square: false,
        faint: 1.0,
        pictured: chosen.is_some(),
        picture: chosen.unwrap_or_default(),
    };
    (avatar, super::call::rgb(look.ground))
}

/// What a person's pill says besides their name, in the order of the design.
fn marks(ctx: &Ctx<'_>, tile: &Tile) -> MarksView {
    let mut view = MarksView::default();
    if tile.sharing {
        let live = screens::SeatMark::Live;
        view.live = live.word().map(|word| said(ctx.words.phrase(word))).unwrap_or_default();
        view.live_tip = said(ctx.words.phrase(live.tip()));
    }
    match tile.connection {
        Connection::Connected => {
            view.muted = tile.muted;
            view.deafened = tile.deafened;
            // A mute for everyone is not the person's own: it is said in words, so nothing rests on the colour.
            if tile.held.muted && !tile.own() {
                view.word = said(ctx.words.phrase(Phrase::PresenceMutedByAdmin));
            }
        }
        // Nothing else about them is true until the connection is whole: its word stands alone.
        Connection::Connecting | Connection::Failed | Connection::Reconnecting => {
            if let Some(badge) = tile.badges().first() {
                view.word = said(ctx.words.phrase(screens::presence_phrase(*badge)));
            }
        }
    }
    view
}

/// A bare card of `face` named `name`; what it holds is set by its caller.
pub(super) fn bare(face: CardFace, name: String, middle: String) -> CardView {
    CardView {
        face,
        said: said(&name),
        name: said(name),
        middle: said(middle),
        ground: slint::Color::default(),
        ringed: false,
        avatar: AvatarView::default(),
        marks: MarksView::default(),
        pictured: false,
        picture: 0,
        cover: false,
        reconnecting: SharedString::default(),
        behind: SharedString::default(),
        unheard: SharedString::default(),
        paused: false,
        paused_said: SharedString::default(),
        resume: SharedString::default(),
        zoom: SharedString::default(),
        zoomed: false,
        menu: false,
        full: false,
        about_open: false,
        tool_open: false,
        stop: SharedString::default(),
        tools: ModelRc::default(),
    }
}

/// The veil a paused picture wears, and what its Resume sends.
fn pause(ctx: &Ctx<'_>, view: &mut CardView, acts: &mut Acts, pin: Pinned) {
    view.paused = true;
    view.paused_said = said(ctx.words.phrase(Phrase::Paused));
    view.resume = said(ctx.words.phrase(Phrase::ResumeStream));
    acts.resume = Some(ctx.at(screens::CallMessage::TogglePause(pin)));
}

/// A person's card.
fn person(ctx: &Ctx<'_>, tile: &Tile, pictures: &mut Pictures) -> (CardView, Acts) {
    let mut acts = Acts::default();
    let (avatar, ground) = face(ctx, tile, pictures);
    let mut view = bare(CardFace::Person, tile.name.clone(), String::new());
    view.said = said(tile.said(ctx.words));
    view.ground = ground;
    view.avatar = avatar;
    view.ringed = tile.ringed();
    view.marks = marks(ctx, tile);
    let other = tile.user_id.as_ref().filter(|_| !tile.own);
    // Another person's camera in its own window leaves their card saying so, as a screen's does.
    if other.is_some_and(|user_id| ctx.call.is_out(user_id, Video::Camera)) {
        view.face = CardFace::Out;
        view.middle = said(ctx.words.say(&Sentence::CameraOut(tile.name.clone())));
    } else if tile.camera.pictured() {
        let painted = match other {
            Some(user_id) => Painted::Camera { user_id: user_id.clone() },
            None => Painted::OwnCamera(ctx.place.mirror(), design::TILE_RADIUS),
        };
        view.pictured = true;
        view.picture = pictures.slot(&painted);
        view.cover = true;
    }
    if let Some(user_id) = other {
        acts.menu = Some(WindowMessage::PersonMenu(ctx.place.id(), user_id.clone()));
        view.menu = true;
        if tile.camera == screens::CameraSeen::Paused {
            pause(ctx, &mut view, &mut acts, Pinned::Person(user_id.clone()));
        }
    }
    view.about_open = tile.own && ctx.call.open() == Some(Over::OwnCamera);
    (view, acts)
}

/// This account's own screen, going out.
fn own_screen(ctx: &Ctx<'_>, preview: Preview, pictures: &mut Pictures) -> (CardView, Acts) {
    let mut acts = Acts::default();
    let title = ctx.words.phrase(Phrase::YourScreen).to_string();
    let view = match preview {
        Preview::Shown => {
            let mut view = bare(CardFace::Picture, title, String::new());
            view.pictured = true;
            view.picture = pictures.slot(&Painted::OwnScreen(design::TILE_RADIUS));
            view.about_open = ctx.call.open() == Some(Over::OwnPicture);
            view
        }
        Preview::Waiting => bare(CardFace::Starting, title, ctx.words.phrase(Phrase::ShareStarting).to_string()),
        Preview::Unshown => {
            let mut view = bare(CardFace::Own, title, ctx.words.phrase(Phrase::OwnScreenUnshown).to_string());
            view.stop = said(ctx.words.phrase(Phrase::StopSharing));
            acts.stop = Some(ctx.at(screens::CallMessage::ToggleShare));
            view
        }
    };
    (view, acts)
}

/// Someone else's screen: offered, playing here, in a window of its own, or not shown.
fn screen(
    ctx: &Ctx<'_>,
    sharer: &Tile,
    user_id: &MemberId,
    received: &Received,
    pictures: &mut Pictures,
) -> (CardView, Acts) {
    let mut acts = Acts::default();
    let title = ctx.words.say(&Sentence::ScreenOf(sharer.name.clone()));
    let call = ctx.call;
    let view = match received {
        // A picture paused before it was watched has none to hold, and only Resume starts it.
        Received::Waiting if call.is_paused(user_id, Video::Screen) => {
            let mut view = bare(CardFace::Picture, title, String::new());
            pause(ctx, &mut view, &mut acts, Pinned::Screen(user_id.clone()));
            view
        }
        Received::Waiting => bare(CardFace::Starting, title, ctx.words.phrase(Phrase::ShareWaiting).to_string()),
        Received::Playing(_) if call.is_out(user_id, Video::Screen) => {
            bare(CardFace::Out, title, ctx.words.say(&Sentence::ScreenOut(sharer.name.clone())))
        }
        Received::Playing(card) => {
            let zoom = call.zoom(user_id);
            let mut view = bare(CardFace::Picture, title, String::new());
            let painted = Painted::Screen {
                user_id: user_id.clone(),
                lens: zoom.unwrap_or(Lens::WHOLE),
                corners: design::TILE_RADIUS,
            };
            view.pictured = true;
            view.picture = pictures.slot(&painted);
            if card.state == ShareState::Reconnecting {
                view.reconnecting = said(ctx.words.say(&Sentence::ReconnectingTo(sharer.name.clone())));
            }
            view.zoom = zoom.map(|lens| said(ctx.words.percent(lens.percent()))).unwrap_or_default();
            view.zoomed = zoom.is_some();
            view.full = true;
            acts.full = Some(ctx.at(screens::CallMessage::FullScreen(user_id.clone())));
            // A right-click opens the popover of its sound, as one on a person opens theirs; a sound not carried has
            // none to set.
            if call.shares_sound(user_id) && call.unheard(user_id).is_none() {
                view.menu = true;
                acts.menu = Some(ctx.at(screens::CallMessage::ShareSound(user_id.clone())));
            }
            if let Some(failed) = call.unheard(user_id) {
                view.unheard = said(ctx.words.say(&words::failure::of(failed)));
            }
            if card.state == ShareState::Behind {
                view.behind = said(ctx.words.phrase(Phrase::CantKeepUp));
            }
            if card.state == ShareState::Paused {
                pause(ctx, &mut view, &mut acts, Pinned::Screen(user_id.clone()));
            }
            view.about_open = call.about() == Some(user_id);
            acts.screen = Some(user_id.clone());
            view
        }
        Received::Unshown(failed) => bare(CardFace::Unshown, title, ctx.words.say(&words::failure::of(failed))),
    };
    (view, acts)
}

/// The control of `card`'s bar that the model's `tool` stands for, and what it sends; none where the card has nothing
/// for it to act on.
fn tool(
    ctx: &Ctx<'_>,
    card: &Card<'_>,
    pin: &Pinned,
    member: Option<&MemberId>,
    tool: CardTool,
) -> Option<(Glyph, Phrase, WindowMessage, bool)> {
    let call = ctx.call;
    let id = ctx.place.id();
    let at = |message: screens::CallMessage| WindowMessage::At(id, PlaceMessage::Call(message));
    Some(match tool {
        CardTool::About => match card {
            Card::OwnScreen(_) => (Glyph::Info, Phrase::AboutPicture, at(screens::CallMessage::ToggleOwnInfo), false),
            Card::Screen { user_id, .. } => {
                (Glyph::Info, Phrase::AboutPicture, at(screens::CallMessage::ToggleInfo((*user_id).clone())), false)
            }
            Card::Person(tile) if tile.own => {
                (Glyph::Info, Phrase::AboutPicture, at(screens::CallMessage::ToggleOwnCameraInfo), false)
            }
            Card::Person(_) => return None,
        },
        CardTool::PictureInPicture => {
            let video = match card {
                Card::Person(_) => Video::Camera,
                Card::Screen { .. } | Card::OwnScreen(_) => Video::Screen,
            };
            (
                Glyph::PictureInPicture,
                Phrase::PictureInPicture,
                at(screens::CallMessage::PopOut(member?.clone(), video)),
                false,
            )
        }
        CardTool::ClosePictureInPicture => {
            (Glyph::PictureInPicture, Phrase::ClosePictureInPicture, at(screens::CallMessage::PopIn), false)
        }
        CardTool::Volume => match card {
            Card::Person(_) => (Glyph::Volume, Phrase::Volume, WindowMessage::PersonMenu(id, member?.clone()), false),
            // A paused screen's sound is paused with it, so its Volume waits for Resume.
            Card::Screen { received, .. } => (
                Glyph::Volume,
                Phrase::Volume,
                at(screens::CallMessage::ShareSound(member?.clone())),
                matches!(received, Received::Playing(held) if held.state == ShareState::Paused),
            ),
            Card::OwnScreen(_) => return None,
        },
        CardTool::Pause => {
            (Glyph::Pause, Phrase::PauseStream, at(screens::CallMessage::TogglePause(pin.clone())), false)
        }
        CardTool::Resume => {
            (Glyph::Play, Phrase::ResumeStream, at(screens::CallMessage::TogglePause(pin.clone())), false)
        }
        CardTool::Zoom => {
            let member = member?;
            let (glyph, said) = if call.zoom(member).is_some() {
                (Glyph::ZoomOut, Phrase::StopZooming)
            } else {
                (Glyph::ZoomIn, Phrase::ZoomPicture)
            };
            (glyph, said, at(screens::CallMessage::ToggleZoom(member.clone())), false)
        }
        CardTool::FullScreen => {
            (Glyph::Maximize, Phrase::FullScreen, at(screens::CallMessage::FullScreen(member?.clone())), false)
        }
        CardTool::Pin if call.pinned() == Some(pin) => {
            (Glyph::PinOff, Phrase::UnpinScreen, at(screens::CallMessage::Unpin), false)
        }
        CardTool::Pin => (Glyph::Pin, Phrase::PinScreen, at(screens::CallMessage::Pin(pin.clone())), false),
        CardTool::StopSharing => {
            (Glyph::ScreenShareOff, Phrase::StopSharing, at(screens::CallMessage::ToggleShare), false)
        }
    })
}

/// What a tool that sends `message` opens: the member's menu is shut or open by whether it is open on that member.
fn opens_of(ctx: &Ctx<'_>, message: &WindowMessage) -> Opens {
    let WindowMessage::PersonMenu(place, user_id) = message else { return Opens::None };
    let open = ctx.window.person_menu().is_some_and(|menu| menu.open.place == *place && menu.open.user_id == *user_id);
    if open { Opens::Open } else { Opens::Shut }
}

/// Every card of `ctx`'s call in the order the model gives them, and what a person may do to each, kept in `kept`.
pub(super) fn cards(ctx: &Ctx<'_>, kept: &mut Kept, pictures: &mut Pictures) -> Vec<CardView> {
    let mut views = Vec::new();
    let mut acts_of = Vec::new();
    for (at, card) in ctx.call.cards().into_iter().enumerate() {
        let (mut view, mut acts) = match card {
            Card::Person(tile) => person(ctx, tile, pictures),
            Card::OwnScreen(preview) => own_screen(ctx, preview, pictures),
            Card::Screen { sharer, user_id, received } => screen(ctx, sharer, user_id, received, pictures),
        };
        let member = match card {
            Card::Person(tile) => tile.user_id.as_ref(),
            Card::Screen { user_id, .. } => Some(user_id),
            Card::OwnScreen(_) => None,
        };
        let tools: Vec<(ToolView, WindowMessage)> = match card.pin() {
            None => Vec::new(),
            Some(pin) => ctx
                .call
                .card_tools(&card)
                .into_iter()
                .filter_map(|each| tool(ctx, &card, &pin, member, each))
                .map(|(glyph, said_by, message, held)| {
                    let opens = opens_of(ctx, &message);
                    (ToolView { glyph, label: said(ctx.words.phrase(said_by)), held, opens }, message)
                })
                .collect(),
        };
        let (shown, sends): (Vec<ToolView>, Vec<WindowMessage>) = tools.into_iter().unzip();
        view.tool_open = shown.iter().any(|tool| tool.opens == Opens::Open);
        acts.tools = sends;
        view.tools = ModelRc::from(kept.tools_at(at));
        super::rows(&kept.tools_at(at), shown);
        views.push(view);
        acts_of.push(acts);
    }
    kept.acts = acts_of;
    views
}
