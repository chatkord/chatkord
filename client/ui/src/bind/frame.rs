//! The frame: what fills the window, and where its regions are, as `screens::Window::frame` lays them out.

use super::Held;
use super::said::phrase;
use crate::{
    AppWindow, Column, ContentShows, DialogShape, Frame, FrameShape, FrameView, Hang, Send, Showing, Split,
    SplitterPick, ZoomKey,
};
use choices::{LookPick, ZoomPick};
use screens::frame::{Fold, MembersColumn, PanePick, Room};
use screens::viewport::{Overlay, OverlayForm};
use screens::{Panel, Window, WindowMessage};
use slint::ComponentHandle;
use std::rc::Rc;
use words::Phrase;

/// What the content region shows for `window`.
pub(crate) fn content(window: &Window) -> ContentShows {
    if window.device().is_some() {
        return ContentShows::Settings;
    }
    let Some(place) = window.open() else { return ContentShows::Nothing };
    if place.settings().is_some() || place.account().is_some() {
        return ContentShows::Settings;
    }
    match place.panel() {
        Panel::Connecting
        | Panel::Lost
        | Panel::NotAnswering { .. }
        | Panel::Channels
        | Panel::Discussion
        | Panel::Threads
        | Panel::Conversations => ContentShows::Place,
        Panel::Call => ContentShows::Call,
        Panel::SignedOut | Panel::Deleted | Panel::KeyChanged | Panel::NewPassword => ContentShows::DoorPanel,
        Panel::Settings | Panel::Account => ContentShows::Settings,
    }
}

/// Where `column` shows, and how wide, zoomed by `zoom`.
fn column(column: Option<MembersColumn>, zoom: f32) -> (Column, f32) {
    match column {
        None => (Column::None, 0.0),
        Some(MembersColumn::Docked(width)) => (Column::Docked, width * zoom),
        Some(MembersColumn::Over(width)) => (Column::Over, width * zoom),
    }
}

/// The frame of `window` in `room`.
fn view(window: &Window, room: Room, zoom: f32) -> FrameView {
    let showing = if window.full_screen().is_some() {
        Showing::FullScreen
    } else if window.welcome_door().is_some() {
        Showing::Door
    } else {
        Showing::App
    };
    let frame = window.frame(room);
    let content = content(window);
    let place = window.open().filter(|_| !matches!(content, ContentShows::Settings | ContentShows::Nothing));
    let thread = place.and_then(|place| place.thread()).map(|_| frame.thread_column());
    let members = frame.members.filter(|_| place.is_some() && frame.members_shown(thread));
    let call_chat = place.and_then(|place| place.call_chat()).and(frame.call_chat);
    let (members, members_width) = column(members, zoom);
    let (call_chat, call_chat_width) = column(call_chat, zoom);
    let words = window.words();
    FrameView {
        showing,
        shape: match frame.fold {
            Fold::Docked => FrameShape::Docked,
            Fold::PaneDrawer => FrameShape::PaneDrawer,
            Fold::Drawer => FrameShape::Drawer,
        },
        rail: frame.fold != Fold::Drawer,
        pane: place.is_some() && frame.pane.is_some() && !frame.folded(),
        pane_width: frame.pane.unwrap_or(0.0) * zoom,
        pane_most: frame.pane_most * zoom,
        pane_splitter: phrase(words, Phrase::PaneWidth),
        drawer: place.is_some() && frame.drawer_open(),
        bar: window.bar(room).is_some(),
        top: frame.top * zoom,
        over_top: frame.top_room() * zoom,
        content,
        members,
        members_width,
        call_chat,
        call_chat_width,
        call_chat_splitter: phrase(words, Phrase::CallChatWidth),
    }
}

/// Sets the frame of `window` in `room`.
pub(super) fn show(window: &Window, ui: &AppWindow, room: Room, held: &Held) {
    let global = ui.global::<Frame<'_>>();
    super::update(&global.get_view(), view(window, room, held.zoom.get()), |now| global.set_view(now));
    let viewport = window.viewport(room);
    let dialogs = ui.global::<DialogShape<'_>>();
    let narrow = viewport.overlay(Overlay::Dialog) == OverlayForm::Narrow;
    if dialogs.get_narrow() != narrow {
        dialogs.set_narrow(narrow);
    }
    let hang = ui.global::<Hang<'_>>();
    super::update(&hang.get_edge(), viewport.overlay_edge() * held.zoom.get(), |edge| hang.set_edge(edge));
}

/// The message a splitter of `column` sends.
fn split(column: Split, pick: PanePick) -> WindowMessage {
    match column {
        Split::Pane => WindowMessage::Pane(pick),
        Split::CallChat => WindowMessage::CallChatWidth(pick),
    }
}

/// The frame's own callbacks, its splitters', and the window's zoom keys.
pub(super) fn wire(ui: &AppWindow, send: &Send, held: &Rc<Held>) {
    let global = ui.global::<Frame<'_>>();
    let sent = send.clone();
    global.on_close_drawer(move || sent(WindowMessage::CloseChannels));
    let sent = send.clone();
    global.on_close_members(move || sent(WindowMessage::CloseMembers));
    let sent = send.clone();
    global.on_close_call_chat(move || sent(WindowMessage::CloseCallChat));
    let (sent, kept) = (send.clone(), held.clone());
    global.on_split_to(move |column, width| {
        sent(split(column, PanePick::To(super::unzoomed(width, kept.zoom.get()))));
    });
    let sent = send.clone();
    global.on_split(move |column, pick| {
        let pick = match pick {
            SplitterPick::LetGo => PanePick::Let,
            SplitterPick::Narrower => PanePick::Narrower,
            SplitterPick::Wider => PanePick::Wider,
            SplitterPick::Reset => PanePick::Reset,
        };
        sent(split(column, pick));
    });
    let sent = send.clone();
    ui.on_zoom(move |key| {
        let step = match key {
            ZoomKey::In => ZoomPick::In,
            ZoomKey::Out => ZoomPick::Out,
            ZoomKey::Reset => ZoomPick::Reset,
        };
        sent(WindowMessage::Look(LookPick::Zoom(step)));
    });
}
