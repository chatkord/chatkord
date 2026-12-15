//! How the window is laid out in the room it has: the pane, its drawer and splitter, and settings folded.

use super::*;
use crate::viewport::{Input, Shape, Viewport};
use std::time::Instant;

/// Which of folded settings shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Folded {
    /// The list of pages.
    List,
    /// The page open.
    Page,
}

/// Which page of the mobile shape is over the navigation page: the content, or the person's own card.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MobilePage {
    /// What the pane and the content show: the navigation page while its drawer is open.
    #[default]
    Content,
    /// The person's own card, the bottom bar under it.
    You,
}

/// A tab of the mobile bottom bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    /// The navigation page: the rail and the pane.
    Home,
    /// The call the person is in, its page.
    Voice,
    /// The person's own card, where their status is set.
    You,
}

impl Tab {
    /// Its label.
    pub const fn phrase(self) -> Phrase {
        match self {
            Tab::Home => Phrase::TabHome,
            Tab::Voice => Phrase::TabVoice,
            Tab::You => Phrase::TabYou,
        }
    }
}

/// The mobile bottom bar: the tabs it shows and the one chosen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabs {
    /// The tabs, left to right: Voice only while a call is live.
    pub shown: Vec<Tab>,
    /// The page the bar is under.
    pub chosen: Tab,
}

/// How the window is laid out in the room it has.
#[derive(Debug)]
pub(super) struct Layout {
    /// Which page the mobile shape shows over the navigation page.
    pub(super) mobile: MobilePage,
    /// The room the window last gave its frame; none until the host first says it.
    pub(super) room: Option<Room>,
    /// What a person points with, as the host says; a pointer until told.
    pub(super) input: Input,
    /// The shape decided at the room last told: what the next room is decided from.
    pub(super) shape: Shape,
    /// Whether the pane's drawer is over the content while the frame is folded.
    pub(super) drawer: Drawer,
    /// Whether the members column is over the content where it cannot dock.
    pub(super) members_over: MembersOver,
    /// Whether a call's chat column is over the call where it cannot dock.
    pub(super) call_chat_over: MembersOver,
    /// While settings are folded, whether the list of pages shows or the page open.
    pub(super) settings: Folded,
    /// Where the floating card is, for as long as the window runs.
    pub(super) float_at: FloatAt,
    /// Whether the floating card was closed since the call's view was last shown.
    pub(super) away: Away,
    /// Whether the window shows on the display: not minimised, covered whole or in the tray.
    pub(super) shown: bool,
    /// The watched screens the call was last told the window shows nowhere.
    pub(super) told_unseen: Vec<(MemberId, Video)>,
    /// Files are dragged over the window.
    pub(super) dragging: bool,
    /// The row whose select is open on the person's settings.
    pub(super) settings_select: Option<crate::settings_catalogue::RowId>,
    /// Until when the unsaved changes bar flashes.
    pub(super) unsaved_flash: Option<Instant>,
    /// Where the open settings page is scrolled and where its sections start.
    pub(super) spy: super::spy::Spy,
    /// How far the mobile list of settings pages is scrolled, in logical pixels at zoom 1: kept while a page is open
    /// over it and until settings close.
    pub(super) list_scroll: f32,
}

impl Default for Layout {
    fn default() -> Layout {
        Layout {
            mobile: MobilePage::Content,
            room: None,
            input: Input::Pointer,
            shape: Shape::Desktop,
            drawer: Drawer::Shut,
            members_over: MembersOver::Shut,
            call_chat_over: MembersOver::Shut,
            settings: Folded::Page,
            float_at: FloatAt::HOME,
            away: Away::Shown,
            shown: true,
            told_unseen: Vec::new(),
            dragging: false,
            settings_select: None,
            unsaved_flash: None,
            spy: super::spy::Spy::default(),
            list_scroll: 0.0,
        }
    }
}

impl Window {
    /// The pane's channels list pressed closed: the drawer is put away.
    pub(super) fn on_close_channels(&mut self) -> Vec<Ask> {
        self.layout.drawer = Drawer::Shut;
        Vec::new()
    }

    /// Back to the list of settings pages, while they are folded.
    pub(super) fn on_settings_list(&mut self) -> Vec<Ask> {
        self.layout.settings = Folded::List;
        Vec::new()
    }

    /// The mobile list of settings pages scrolled to `by`.
    pub(super) fn on_list_scrolled(&mut self, by: f32) -> Vec<Ask> {
        self.layout.list_scroll = by.max(0.0);
        Vec::new()
    }

    /// How far the mobile list of settings pages was last scrolled, which it returns to when a page is left.
    pub fn settings_list_scroll(&self) -> f32 {
        self.layout.list_scroll
    }

    /// The viewport of `room`: the shape decided from the one at the room last told.
    pub fn viewport(&self, room: Room) -> Viewport {
        Viewport::after(self.layout.shape, room, self.layout.input)
    }

    /// Whether the window has the mobile shape now.
    pub fn mobile(&self) -> bool {
        self.layout.shape == Shape::Mobile
    }

    /// The long press the window offers: touch's, once the room is known.
    pub fn long_press(&self) -> Option<crate::viewport::LongPress> {
        self.layout.room.and_then(|room| self.viewport(room).long_press())
    }

    /// What a person points with on this device, told once at launch and again if the system changes it.
    pub fn set_input(&mut self, input: Input) {
        self.layout.input = input;
        if let Some(room) = self.layout.room {
            self.set_room(room);
        }
    }

    /// The room the window gives its frame now, told before each turn. Grown out of a folded shape, the drawer is put
    /// away, and grown to where a column docks, its place over the content, so neither opens again by itself when the
    /// window narrows.
    pub fn set_room(&mut self, room: Room) {
        let view = self.viewport(room);
        self.layout.room = Some(room);
        self.layout.shape = view.shape;
        if Frame::fold(view) == Fold::Docked {
            self.layout.drawer = Drawer::Shut;
        }
        if self.members_dock(room) {
            self.layout.members_over = MembersOver::Shut;
        }
        if self.call_chat_docks(room) {
            self.layout.call_chat_over = MembersOver::Shut;
        }
    }

    /// The frame in `room`: the room the view is drawn in, which the host also told [`Window::set_room`].
    pub fn frame(&self, room: Room) -> Frame {
        self.frame_with(room, self.members_ask())
    }

    /// The frame in `room` as the members' toggle reads it: the members in the column's place even while the search's
    /// results stand there, so the toggle shows and flips the members' own state.
    pub fn members_frame(&self, room: Room) -> Frame {
        self.frame_with(room, self.members_ask().map(|ask| MembersAsk { results: false, ..ask }))
    }

    /// The frame in `room` with the members column as `members` asks.
    fn frame_with(&self, room: Room, members: Option<MembersAsk>) -> Frame {
        let frame = Frame::of(self.viewport(room), self.pane_kept(), self.layout.drawer, members)
            .with_call_chat(room, self.call_chat_ask());
        let frame = frame.with_user_panel(self.account().is_some(), self.panel_card().map(|card| card.rows()));
        frame.with_bottom_bar(self.bottom_bar_shown())
    }

    /// Whether the search's results stand over the content in `room`, not beside it.
    pub(super) fn results_over(&self, room: Room) -> bool {
        let frame = self.frame(room);
        frame.results && matches!(frame.members, Some(crate::frame::MembersColumn::Over(_)))
    }

    /// The pane's kept width where the pane shows: the server shown has one, and Home has its list.
    fn pane_kept(&self) -> Option<PaneWidth> {
        let shown = self.seat_shown() || self.open().is_some_and(Place::shows_pane);
        shown.then_some(self.voice.look.pane)
    }

    /// Whether the mobile bottom bar shows: on the navigation page and on the person's own card, never over a page
    /// of settings or a call shown whole.
    fn bottom_bar_shown(&self) -> bool {
        self.layout.shape == Shape::Mobile
            && !self.places.is_empty()
            && self.full_screen().is_none()
            && !self.page_shown()
            && (self.layout.mobile == MobilePage::You || self.layout.drawer == Drawer::Open)
    }

    /// The bottom bar's tabs while it shows.
    pub fn tabs(&self) -> Option<Tabs> {
        if !self.bottom_bar_shown() {
            return None;
        }
        let calling = self.places.iter().any(Place::calling);
        let shown = [Some(Tab::Home), calling.then_some(Tab::Voice), Some(Tab::You)].into_iter().flatten().collect();
        let chosen = if self.layout.mobile == MobilePage::You { Tab::You } else { Tab::Home };
        Some(Tabs { shown, chosen })
    }

    /// A tab of the bottom bar pressed.
    pub(super) fn on_tab(&mut self, tab: Tab, at: Moment) -> Vec<Ask> {
        match tab {
            Tab::Home => {
                self.layout.mobile = MobilePage::Content;
                self.layout.drawer = Drawer::Open;
                Vec::new()
            }
            Tab::Voice => {
                self.layout.mobile = MobilePage::Content;
                self.layout.drawer = Drawer::Shut;
                self.go_to_call(at)
            }
            Tab::You => {
                self.layout.mobile = MobilePage::You;
                self.layout.drawer = Drawer::Shut;
                Vec::new()
            }
        }
    }

    /// The person's own card as a sheet while the You tab is chosen: with the username and no
    /// roles.
    pub fn you(&self) -> Option<PersonCard> {
        if self.layout.mobile != MobilePage::You {
            return None;
        }
        let place = self.account()?;
        let open = PersonOpen {
            place: place.id(),
            user_id: place.me()?.clone(),
            from: PersonFrom::AccountBar,
            picking: None,
            noting: None,
        };
        let mut card = self.card_of(&open)?;
        card.roles = None;
        card.username = place.identity().map(str::to_owned);
        Some(card)
    }

    /// What a call's chat column asks of the frame: beside the call the open server shows, never over a screen shown
    /// whole, nor a device page.
    fn call_chat_ask(&self) -> Option<CallChatAsk> {
        let place = self
            .open()
            .filter(|place| place.panel() == Panel::Call && self.full_screen().is_none() && self.device().is_none())?;
        let cards = place.call().map_or(0, |call| call.cards().len());
        Some(CallChatAsk { kept: self.voice.look.call_chat, over: self.layout.call_chat_over, cards })
    }

    /// Whether a call's chat column, opened, docks in `room`.
    fn call_chat_docks(&self, room: Room) -> bool {
        let opened = self.call_chat_ask().map(|ask| CallChatAsk {
            kept: choices::CallChat { shown: choices::CallChatShown::Open, ..ask.kept },
            over: MembersOver::Shut,
            ..ask
        });
        self.frame(room).with_call_chat(room, opened).call_chat_docks()
    }

    /// The call header's Chat button: open or closed, kept, beside the call where the column docks and over it where
    /// it cannot. Open, it stands in the members column's place, which returns when it closes.
    pub(super) fn toggle_call_chat(&mut self) -> Vec<Ask> {
        if !self.layout.room.is_some_and(|room| self.call_chat_docks(room)) {
            self.layout.call_chat_over = self.layout.call_chat_over.toggled();
            self.voice.look.call_chat.shown = match self.layout.call_chat_over {
                MembersOver::Open => choices::CallChatShown::Open,
                MembersOver::Shut => choices::CallChatShown::Closed,
            };
            return vec![Ask::Keep(Keep::Look(self.voice.look))];
        }
        self.voice.look.call_chat.shown = self.voice.look.call_chat.shown.toggled();
        vec![Ask::Keep(Keep::Look(self.voice.look))]
    }

    /// The call's chat put away, wherever it shows, and kept closed.
    pub(super) fn close_call_chat(&mut self) -> Vec<Ask> {
        self.layout.call_chat_over = MembersOver::Shut;
        match self.voice.look.call_chat.shown {
            choices::CallChatShown::Open => {
                self.voice.look.call_chat.shown = choices::CallChatShown::Closed;
                vec![Ask::Keep(Keep::Look(self.voice.look))]
            }
            choices::CallChatShown::Closed => Vec::new(),
        }
    }

    /// A call's chat column's splitter moved, by a drag or a key: kept once a drag is let go.
    pub(super) fn call_chat_width(&mut self, pick: PanePick) -> Vec<Ask> {
        let now = self.voice.look.call_chat.width.px();
        let width = match pick {
            PanePick::To(px) => {
                self.voice.look.call_chat.width = choices::CallChatWidth::new(px);
                return Vec::new();
            }
            PanePick::Let => self.voice.look.call_chat.width,
            PanePick::Narrower => choices::CallChatWidth::new(now - PANE_STEP),
            PanePick::Wider => choices::CallChatWidth::new(now + PANE_STEP),
            PanePick::Reset => choices::CallChatWidth::START,
        };
        self.voice.look.call_chat.width = width;
        vec![Ask::Keep(Keep::Look(self.voice.look))]
    }

    /// What the members column asks of the frame: shown beside everything a signed-in server's content area shows, the
    /// call and the empty panel included, never over a screen shown whole, nor a device page.
    fn members_ask(&self) -> Option<MembersAsk> {
        if self.seat_shown() {
            return self.seat_results_ask();
        }
        // A device page stands over the open place, whose column is not drawn then and must not narrow the page.
        let place = self.open().filter(|place| place.signed_in() && self.device().is_none())?;
        let call = match place.panel() {
            Panel::Call if self.full_screen().is_none() => Some(place.call().map_or(0, |call| call.cards().len())),
            Panel::Channels | Panel::Discussion | Panel::Threads => None,
            Panel::Call
            | Panel::Connecting
            | Panel::Lost
            | Panel::NotAnswering { .. }
            | Panel::SignedOut
            | Panel::Deleted
            | Panel::KeyChanged
            | Panel::NewPassword
            | Panel::Settings
            | Panel::Account => return None,
        };
        // Results the search sheet holds stand in it alone.
        let results = self.results_open() && self.search_sheet().is_none();
        Some(MembersAsk { kept: self.voice.look.members, over: self.layout.members_over, call, results })
    }

    /// What a conversation's search asks of the frame in Home's seat: the column for its results while they are open,
    /// and nothing otherwise, as a seat holds no members.
    fn seat_results_ask(&self) -> Option<MembersAsk> {
        if self.device().is_some() {
            return None;
        }
        let (place, _) = self.finding()?;
        if !place.signed_in() || !self.results_open() || self.search_sheet().is_some() {
            return None;
        }
        Some(MembersAsk { kept: self.voice.look.members, over: self.layout.members_over, call: None, results: true })
    }

    /// The place whose search the window shows now, and the pane it searches: the open server's, or the conversation
    /// that Home's or Favourites' seat shows.
    pub fn finding(&self) -> Option<(&Place, crate::Pane)> {
        let seat = match self.desk.showing {
            Some(Showing::Home) => self.desk.home.open.as_ref().map(|(id, _)| *id),
            Some(Showing::Favourites) => self.desk.favourites.open.as_ref().map(|(id, _)| *id),
            Some(Showing::Server(_)) | None => None,
        };
        match seat {
            Some(id) => self.place(id).map(|place| (place, crate::Pane::Home)),
            None => self.open().map(|place| (place, crate::Pane::Content)),
        }
    }

    /// The members column's toggle: open or closed, kept, beside the content where it docks and over it where it
    /// cannot.
    pub(super) fn toggle_members(&mut self) -> Vec<Ask> {
        // One column at a time beside a call: asked for while the chat shows, the members take its place.
        if self.layout.room.is_some_and(|room| self.frame(room).call_chat.is_some()) {
            let mut asks = self.close_call_chat();
            if self.layout.room.is_some_and(|room| self.members_frame(room).members.is_none()) {
                asks.extend(self.flip_members());
            }
            return asks;
        }
        self.flip_members()
    }

    /// Whether the members column, opened, docks in `room`.
    fn members_dock(&self, room: Room) -> bool {
        let docked = self.members_ask().map(|ask| MembersAsk {
            kept: Members { shown: MembersShown::Open },
            results: false,
            ..ask
        });
        Frame::of(self.viewport(room), self.pane_kept(), self.layout.drawer, docked).members_dock()
    }

    /// The members column opened where it is closed and closed where it is open.
    fn flip_members(&mut self) -> Vec<Ask> {
        if !self.layout.room.is_some_and(|room| self.members_dock(room)) {
            self.layout.members_over = self.layout.members_over.toggled();
            self.voice.look.members.shown = match self.layout.members_over {
                MembersOver::Open => MembersShown::Open,
                MembersOver::Shut => MembersShown::Closed,
            };
            return vec![Ask::Keep(Keep::Look(self.voice.look))];
        }
        self.voice.look.members.shown = self.voice.look.members.shown.toggled();
        vec![Ask::Keep(Keep::Look(self.voice.look))]
    }

    /// The members column over the content put away, and kept closed.
    pub(super) fn close_members(&mut self) -> Vec<Ask> {
        if self.layout.members_over == MembersOver::Shut {
            return Vec::new();
        }
        self.layout.members_over = MembersOver::Shut;
        self.voice.look.members.shown = MembersShown::Closed;
        vec![Ask::Keep(Keep::Look(self.voice.look))]
    }

    /// What settings show in `frame`: the list beside the page at the desktop shape, else the list or the page, as the
    /// person last went.
    pub fn settings_shown(&self, frame: &Frame) -> SettingsShown {
        match (frame.view.shape, self.layout.settings) {
            (Shape::Desktop, _) => SettingsShown::Beside,
            (Shape::Mobile, Folded::List) => SettingsShown::List,
            (Shape::Mobile, Folded::Page) => SettingsShown::Page,
        }
    }

    /// Where Appearance shows its preview in `frame`: beside the choices where both fit the page, else under them.
    pub fn preview_shown(&self, frame: &Frame) -> PreviewShown {
        if frame.settings_page(self.settings_shown(frame)) >= PREVIEW_BESIDE_FROM {
            PreviewShown::Beside
        } else {
            PreviewShown::Under
        }
    }

    /// What a tab with its own list shows in the page: on desktop always the editor (the list is in the sidebar's place
    /// or put away), on mobile the list, or the editor once a row is chosen; none while no such tab is open.
    pub fn editor_shown(&self, frame: &Frame) -> Option<EditorShown> {
        let place = self.open()?;
        let step_editor = match (place.roles(), place.channel_window().and_then(|open| open.access())) {
            (Some(roles), _) => matches!(roles.step(), crate::roles::Step::Role),
            (None, Some(access)) => matches!(access.step(), crate::channel_window::access::Step::Editor),
            (None, None) => return None,
        };
        Some(match (self.settings_shown(frame), step_editor) {
            (SettingsShown::Beside, _) | (_, true) => EditorShown::Editor,
            (SettingsShown::List | SettingsShown::Page, false) => EditorShown::List,
        })
    }

    /// Whether the pane is in a drawer in the room last told.
    pub(super) fn folded(&self) -> bool {
        self.layout.room.is_some_and(|room| Frame::fold(self.viewport(room)) != Fold::Docked)
    }

    /// What the content shows: the open server, its panel, the channel of its call, and this device's page over them.
    pub(super) fn showing(&self) -> (Option<Showing>, Option<Panel>, Option<ChannelId>, Option<DevicePage>) {
        let open = self.open();
        let call = open.and_then(Place::call).map(|call| call.channel.id.clone());
        (self.desk.showing, open.map(Place::panel), call, self.hardware.device)
    }

    /// The pane's width set to `px`, held where the content keeps its least in the room last told.
    pub(super) fn pane_to(&mut self, px: f32) {
        let most = self.layout.room.map_or(design::PANE_MOST, |room| self.frame(room).pane_most);
        self.voice.look.pane = PaneWidth::new(px.min(most));
    }

    /// The drawer opened, or shut when it is open.
    pub(super) fn toggle_channels(&mut self) -> Vec<Ask> {
        self.layout.drawer = match self.layout.drawer {
            Drawer::Shut => Drawer::Open,
            Drawer::Open => Drawer::Shut,
        };
        Vec::new()
    }

    /// The splitter moved, by a drag or a key: kept once a drag is let go.
    pub(super) fn pane(&mut self, pick: PanePick) -> Vec<Ask> {
        let now = self.voice.look.pane.px();
        match pick {
            PanePick::To(px) => {
                self.pane_to(px);
                return Vec::new();
            }
            PanePick::Let => {}
            PanePick::Narrower => self.pane_to(now - PANE_STEP),
            PanePick::Wider => self.pane_to(now + PANE_STEP),
            PanePick::Reset => self.voice.look.pane = PaneWidth::default(),
        }
        vec![Ask::Keep(Keep::Look(self.voice.look))]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{Clock, id, in_call, tell, two_signed_in};

    const NARROW: Room = Room { width: 480.0, height: 360.0 };

    const WIDE: Room = Room { width: 1280.0, height: 800.0 };

    #[test]
    fn on_desktop_the_roles_list_stands_in_the_sidebar_and_back_to_settings_puts_it_away() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::placed_holding(
            &clock,
            crate::harness::ADMIN_PLACE,
            proto::rules::Grants::from_words(&["MANAGE_ROLES"]),
        );
        window.set_room(WIDE);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(crate::Page::Roles)));
        assert_eq!(window.editor_shown(&window.frame(WIDE)), Some(EditorShown::Editor));
        let panel = |window: &Window| window.open().and_then(Place::settings).map(crate::ServerSettings::overrides);
        assert_eq!(panel(&window), Some(crate::OverridePanel::Shown));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::BackToSettings));
        assert_eq!(panel(&window), Some(crate::OverridePanel::Dismissed));
        assert_eq!(window.editor_shown(&window.frame(WIDE)), Some(EditorShown::Editor), "the editor stays in the page");
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::ShowOverrides));
        assert_eq!(panel(&window), Some(crate::OverridePanel::Shown));
    }

    #[test]
    fn the_role_list_returns_after_back_to_settings_by_back_to_roles_and_by_a_press_on_roles() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::placed_holding(
            &clock,
            crate::harness::ADMIN_PLACE,
            proto::rules::Grants::from_words(&["MANAGE_ROLES"]),
        );
        window.set_room(WIDE);
        let panel = |window: &Window| window.open().and_then(Place::settings).map(crate::ServerSettings::overrides);
        let page = |message| place::Message::Page(message);
        tell(&mut window, &clock, owls, page(place::PageMessage::Settings(crate::Page::Roles)));
        tell(&mut window, &clock, owls, page(place::PageMessage::BackToSettings));
        assert_eq!(panel(&window), Some(crate::OverridePanel::Dismissed));
        tell(&mut window, &clock, owls, page(place::PageMessage::ShowOverrides));
        assert_eq!(panel(&window), Some(crate::OverridePanel::Shown), "Back to roles");
        tell(&mut window, &clock, owls, page(place::PageMessage::BackToSettings));
        assert_eq!(panel(&window), Some(crate::OverridePanel::Dismissed));
        let todo = tell(&mut window, &clock, owls, page(place::PageMessage::Settings(crate::Page::Roles)));
        assert_eq!(panel(&window), Some(crate::OverridePanel::Shown), "a press on Roles");
        assert!(todo.is_empty(), "and reads nothing again: {todo:?}");
    }

    #[test]
    fn on_mobile_roles_shows_the_list_then_the_editor() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::placed_holding(
            &clock,
            crate::harness::ADMIN_PLACE,
            proto::rules::Grants::from_words(&["MANAGE_ROLES"]),
        );
        crate::harness::roles_listed(&mut window, &clock, owls);
        window.set_room(NARROW);
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(crate::Page::Roles)));
        let narrow = window.frame(NARROW);
        assert_eq!(window.editor_shown(&narrow), Some(EditorShown::List));
        let member = crate::harness::role_id(crate::harness::MEMBER_ROLE);
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::Roles(crate::RolesMessage::Choose(member))),
        );
        assert_eq!(window.editor_shown(&narrow), Some(EditorShown::Editor));
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Roles(crate::RolesMessage::Back)));
        assert_eq!(window.editor_shown(&narrow), Some(EditorShown::List));
    }

    #[test]
    fn a_tab_with_its_own_list_shows_the_editor_on_desktop_and_the_list_then_a_row_on_mobile() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::placed_holding(
            &clock,
            crate::harness::ADMIN_PLACE,
            proto::rules::Grants::from_words(&["MANAGE_ROLES"]),
        );
        let narrow =
            Frame::of(Viewport::first(Room { width: 360.0, height: 800.0 }, Input::Pointer), None, Drawer::Shut, None);
        assert_eq!(window.editor_shown(&narrow), None, "no such tab open");
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::Settings(crate::Page::Roles)));
        let wide = window.frame(Room { width: 1440.0, height: 900.0 });
        assert_eq!(window.editor_shown(&wide), Some(EditorShown::Editor));
        assert_eq!(window.editor_shown(&narrow), Some(EditorShown::List));
    }

    #[test]
    fn the_appearance_preview_goes_beside_the_choices_exactly_where_the_page_between_its_gutters_has_its_room() {
        let clock = Clock(Instant::now());
        let window = two_signed_in(&clock);
        let room = |width: f32| Room { width, height: 800.0 };
        let at = |width: f32| window.preview_shown(&window.frame(room(width)));
        let from = (640..2000).map(|width| width as f32).find(|width| at(*width) == PreviewShown::Beside);
        let from = from.expect("a window that keeps the preview beside the choices");
        let page = |width: f32| window.frame(room(width)).settings_page(SettingsShown::Beside);
        assert!(page(from) >= PREVIEW_BESIDE_FROM);
        assert_eq!(at(from + 200.0), PreviewShown::Beside);
        assert_eq!(at(from - 1.0), PreviewShown::Under);
        assert_eq!(at(NARROW.width), PreviewShown::Under);
    }

    fn drawer_open(window: &Window, room: Room) -> bool {
        window.frame(room).drawer_open()
    }

    #[test]
    fn a_server_picked_in_the_rail_while_the_pane_is_a_drawer_opens_its_channels_and_the_open_one_toggles_them() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.set_room(NARROW);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        window.update(Message::Rail(books), clock.at());
        assert_eq!(window.open().map(Place::id), Some(books));
        assert!(drawer_open(&window, NARROW), "another server opens on its channels");
        window.update(Message::Rail(books), clock.at());
        assert!(!drawer_open(&window, NARROW), "the open server's picture puts them away");
        window.update(Message::Rail(books), clock.at());
        assert!(drawer_open(&window, NARROW), "and brings them back");
        window.update(Message::Rail(owls), clock.at());
        assert!(drawer_open(&window, NARROW), "a third server keeps them open, now its own");
        window.set_room(WIDE);
        window.update(Message::Rail(books), clock.at());
        assert_eq!(window.open().map(Place::id), Some(books));
        assert!(!drawer_open(&window, WIDE), "a docked pane has no drawer to open");
    }

    #[test]
    fn a_server_picked_in_the_rail_leaves_every_page() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.set_room(WIDE);
        let (owls, books) = (id(&window, 0), id(&window, 1));
        let page = |message| place::Message::Page(message);
        let opens = [
            Message::At(owls, page(place::PageMessage::OpenAccount(crate::AccountPage::Account))),
            Message::OpenDevice(DevicePage::Appearance),
        ];
        for open in opens {
            window.update(Message::Open(owls), clock.at());
            window.update(open, clock.at());
            assert!(window.page_shown());
            window.update(Message::Rail(owls), clock.at());
            assert!(!window.page_shown(), "the open server's picture only leaves");
            assert_eq!(window.open().unwrap().panel(), Panel::Discussion);
        }
        window.update(Message::Pick(owls, Pick::Page(crate::settings::Page::Overview)), clock.at());
        tell(&mut window, &clock, books, page(place::PageMessage::OpenAccount(crate::AccountPage::Account)));
        window.update(Message::Rail(books), clock.at());
        assert_eq!(window.open().map(Place::id), Some(books));
        assert_eq!(window.open().unwrap().panel(), Panel::Discussion, "another server opens on its first channel");
        assert_eq!(window.place(owls).unwrap().panel(), Panel::Discussion, "and the one left keeps no page open");
    }

    #[test]
    fn a_choice_that_changes_the_content_and_growing_out_of_the_fold_put_the_drawer_away() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        window.set_room(NARROW);
        window.update(Message::ToggleChannels, clock.at());
        assert!(drawer_open(&window, NARROW));
        in_call(&mut window, &clock, owls);
        assert!(!drawer_open(&window, NARROW), "joining a channel shows the call");
        window.update(Message::ToggleChannels, clock.at());
        window.update(Message::CloseChannels, clock.at());
        assert!(!drawer_open(&window, NARROW), "the scrim or Escape");
        window.update(Message::ToggleChannels, clock.at());
        let folded = Room { width: crate::frame::DOCKS_FROM - 1.0, ..NARROW };
        window.set_room(folded);
        assert!(drawer_open(&window, folded), "still folded");
        window.set_room(Room { width: crate::viewport::DESKTOP_FROM, ..NARROW });
        window.set_room(NARROW);
        assert!(!drawer_open(&window, NARROW), "docked once, it does not come back by itself");
    }

    #[test]
    fn the_splitter_keeps_a_drag_once_let_go_and_never_takes_the_contents_least() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let room = Room { width: 800.0, height: 600.0 };
        window.set_room(room);
        assert!(window.update(Message::Pane(PanePick::To(300.0)), clock.at()).is_empty(), "nothing kept mid-drag");
        assert_eq!(window.look().pane.whole(), 300);
        assert_eq!(window.frame(room).pane, Some(300.0));
        window.update(Message::Pane(PanePick::To(5000.0)), clock.at());
        let most = 800.0 - design::RAIL_WIDTH - 2.0 * design::BORDER_WIDTH - design::CONTENT_LEAST;
        assert_eq!(window.look().pane.px(), most, "the content keeps its least");
        let kept = window.update(Message::Pane(PanePick::Let), clock.at());
        assert!(matches!(&kept[..], [Ask::Keep(Keep::Look(look))] if look.pane.px() == most), "{kept:?}");
        window.update(Message::Pane(PanePick::Narrower), clock.at());
        assert_eq!(window.look().pane.px(), most - PANE_STEP);
        window.update(Message::Pane(PanePick::Wider), clock.at());
        window.update(Message::Pane(PanePick::Wider), clock.at());
        assert_eq!(window.look().pane.px(), most, "a key at the end holds");
        let reset = window.update(Message::Pane(PanePick::Reset), clock.at());
        assert_eq!(window.look().pane, PaneWidth::default());
        assert!(matches!(&reset[..], [Ask::Keep(Keep::Look(_))]), "{reset:?}");
    }

    #[test]
    fn the_members_toggle_is_kept_docked_and_over_the_content_alike() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.set_room(WIDE);
        assert_eq!(window.frame(WIDE).members, Some(crate::frame::MembersColumn::Docked(design::MEMBERS_WIDTH)));
        let kept = window.update(Message::ToggleMembers, clock.at());
        assert!(
            matches!(&kept[..], [Ask::Keep(Keep::Look(look))] if look.members.shown == MembersShown::Closed),
            "{kept:?}"
        );
        assert_eq!(window.frame(WIDE).members, None);
        window.update(Message::ToggleMembers, clock.at());
        let narrow = Room { width: 800.0, height: 600.0 };
        window.set_room(narrow);
        assert_eq!(window.frame(narrow).members, None, "no room beside the content");
        let over = window.update(Message::ToggleMembers, clock.at());
        assert!(
            matches!(&over[..], [Ask::Keep(Keep::Look(look))] if look.members.shown == MembersShown::Open),
            "over the content, the same choice: {over:?}"
        );
        assert_eq!(window.frame(narrow).members, Some(crate::frame::MembersColumn::Over(design::MEMBERS_WIDTH)));
        window.update(Message::CloseMembers, clock.at());
        assert_eq!(window.frame(narrow).members, None);
        assert_eq!(window.look().members.shown, MembersShown::Closed, "put away, kept closed");
        assert!(window.update(Message::CloseMembers, clock.at()).is_empty(), "shut already, nothing to keep");
        window.set_room(WIDE);
        let owls = id(&window, 0);
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.frame(WIDE).members, None, "a page over the channels shows none");
    }

    #[test]
    fn the_members_column_closed_in_a_narrow_window_stays_closed_once_it_widens() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let narrow = Room { width: 800.0, height: 600.0 };
        window.set_room(narrow);
        window.update(Message::ToggleMembers, clock.at());
        let shut = window.update(Message::ToggleMembers, clock.at());
        assert!(
            matches!(&shut[..], [Ask::Keep(Keep::Look(look))] if look.members.shown == MembersShown::Closed),
            "{shut:?}"
        );
        window.set_room(WIDE);
        assert_eq!(window.frame(WIDE).members, None, "closed by the toggle");
        window.update(Message::ToggleMembers, clock.at());
        window.set_room(narrow);
        window.update(Message::ToggleMembers, clock.at());
        let closed = window.update(Message::CloseMembers, clock.at());
        assert!(matches!(&closed[..], [Ask::Keep(_)]), "{closed:?}");
        window.set_room(WIDE);
        assert_eq!(window.frame(WIDE).members, None, "closed by a press beside it");
        window.update(Message::ToggleMembers, clock.at());
        assert!(window.frame(WIDE).members_dock(), "open again");
        window.set_room(narrow);
        assert_eq!(window.frame(narrow).members, None, "narrowed, it goes, and does not come back over the content");
    }

    #[test]
    fn the_call_chat_closed_over_the_call_stays_closed_once_the_window_widens() {
        let clock = Clock(Instant::now());
        let (mut window, _) = crate::harness::ada_in_call(&clock);
        let narrow = Room { width: 800.0, height: 600.0 };
        window.set_room(narrow);
        window.update(Message::ToggleCallChat, clock.at());
        assert!(
            window
                .frame(narrow)
                .call_chat
                .is_some_and(|column| !matches!(column, crate::frame::MembersColumn::Docked(_)))
        );
        let closed = window.update(Message::CloseCallChat, clock.at());
        assert!(
            matches!(&closed[..], [Ask::Keep(Keep::Look(look))] if look.call_chat.shown == choices::CallChatShown::Closed),
            "{closed:?}"
        );
        let wide = Room { width: 1440.0, height: 900.0 };
        window.set_room(wide);
        assert_eq!(window.frame(wide).call_chat, None, "closed over the call, closed beside it");
    }

    #[test]
    fn the_members_column_stands_beside_every_view_of_a_signed_in_server() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        crate::harness::every_switch_on(&mut window, &clock, owls);
        window.set_room(WIDE);
        let docked = Some(crate::frame::MembersColumn::Docked(design::MEMBERS_WIDTH));
        assert_eq!(window.open().map(Place::panel), Some(Panel::Discussion));
        assert_eq!(window.frame(WIDE).members, docked, "a text channel");
        tell(&mut window, &clock, owls, place::Message::Talk(place::TalkMessage::Show(place::Roll::Threads)));
        assert_eq!(window.frame(WIDE).members, docked, "the list of threads");
        in_call(&mut window, &clock, owls);
        assert_eq!(window.open().map(Place::panel), Some(Panel::Call));
        assert_eq!(window.frame(WIDE).members, docked, "the call");
        let mut window = two_signed_in(&clock);
        window.set_room(WIDE);
        assert_eq!(window.open().map(Place::panel), Some(Panel::Discussion), "the first text channel opens");
        assert_eq!(window.frame(WIDE).members, docked, "the first text channel");
    }

    #[test]
    fn an_open_search_fills_the_members_column_with_its_results_and_closing_or_clearing_it_gives_the_members_back() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        crate::harness::every_switch_on(&mut window, &clock, owls);
        window.set_room(WIDE);
        let search = place::Message::Search;
        let docked = Some(crate::frame::MembersColumn::Docked(design::MEMBERS_WIDTH));
        assert_eq!(window.frame(WIDE).members, docked);
        assert!(!window.frame(WIDE).results);
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Type("dice".into())));
        assert!(!window.frame(WIDE).results, "typing alone asks no column");
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Run));
        let frame = window.frame(WIDE);
        assert_eq!(frame.members, Some(crate::frame::MembersColumn::Docked(design::SEARCH_RESULTS_WIDTH)));
        assert!(frame.results);
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Close));
        assert_eq!((window.frame(WIDE).members, window.frame(WIDE).results), (docked, false));
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Run));
        assert!(window.frame(WIDE).results);
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Clear));
        assert_eq!((window.frame(WIDE).members, window.frame(WIDE).results), (docked, false), "clearing closes it");
    }

    #[test]
    fn a_conversation_in_homes_seat_has_no_members_and_its_open_search_stands_in_the_column() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        crate::harness::every_switch_on(&mut window, &clock, owls);
        window.set_room(WIDE);
        let told = crate::harness::conversation_wire("c-bo", Some("bo"), true);
        crate::harness::conversation_told(&mut window, &clock, owls, told);
        window.update(Message::Home, clock.at());
        window.update(Message::HomeOpen(owls, terms::ConversationId::parse("c-bo").expect("an id")), clock.at());
        assert_eq!(window.frame(WIDE).members, None, "a seat holds no members");
        let search = place::Message::HomeSearch;
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Type("dice".into())));
        assert_eq!(window.frame(WIDE).members, None, "typing alone asks no column");
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Run));
        let frame = window.frame(WIDE);
        assert_eq!(frame.members, Some(crate::frame::MembersColumn::Docked(design::SEARCH_RESULTS_WIDTH)));
        assert!(frame.results);
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Close));
        assert_eq!(window.frame(WIDE).members, None, "closed, the seat has none again");
    }

    #[test]
    fn the_members_toggle_under_open_results_flips_and_shows_the_members_own_state_which_closing_them_gives_back() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = crate::harness::chatting(&clock);
        crate::harness::every_switch_on(&mut window, &clock, owls);
        window.set_room(WIDE);
        let search = place::Message::Search;
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Type("dice".into())));
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Run));
        assert!(window.members_frame(WIDE).members.is_some(), "the toggle reads the members, open");
        window.update(Message::ToggleMembers, clock.at());
        assert!(window.frame(WIDE).results, "the results stay");
        assert_eq!(window.members_frame(WIDE).members, None, "the toggle reads them closed");
        assert_eq!(window.voice.look.members.shown, MembersShown::Closed);
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Close));
        assert_eq!(window.frame(WIDE).members, None, "closed as the toggle left them");
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Run));
        window.update(Message::ToggleMembers, clock.at());
        tell(&mut window, &clock, owls, search(crate::SearchMessage::Close));
        let docked = Some(crate::frame::MembersColumn::Docked(design::MEMBERS_WIDTH));
        assert_eq!(window.frame(WIDE).members, docked, "open again");
    }

    #[test]
    fn the_cog_opens_the_list_when_folded_and_a_named_page_opens_the_page() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        let narrow = Frame::of(Viewport::first(NARROW, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        let wide = Frame::of(Viewport::first(WIDE, Input::Pointer), Some(PaneWidth::LEAST), Drawer::Shut, None);
        window.update(Message::OpenSettings, clock.at());
        assert_eq!(window.settings_shown(&narrow), SettingsShown::List, "the cog: the list");
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.settings_shown(&narrow), SettingsShown::Page, "a named page: the page");
        assert_eq!(window.settings_shown(&wide), SettingsShown::Beside);
        window.update(Message::SettingsList, clock.at());
        assert_eq!(window.settings_shown(&narrow), SettingsShown::List);
        assert_eq!(window.settings_shown(&wide), SettingsShown::Beside, "wide, the list is always beside");
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.settings_shown(&narrow), SettingsShown::Page, "a page picked in the list");
        window.update(Message::SettingsList, clock.at());
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.settings_shown(&narrow), SettingsShown::Page, "the page already open, picked again");
    }

    #[test]
    fn the_settings_list_keeps_its_scroll_while_a_page_is_open_and_loses_it_when_settings_close() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        window.update(Message::OpenSettings, clock.at());
        window.update(Message::ListScrolled(240.0), clock.at());
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        assert_eq!(window.settings_list_scroll(), 240.0, "a page open over the list");
        window.update(Message::SettingsList, clock.at());
        assert_eq!(window.settings_list_scroll(), 240.0, "back from the page");
        window.update(Message::ListScrolled(-5.0), clock.at());
        assert_eq!(window.settings_list_scroll(), 0.0, "never above the top");
        window.update(Message::ListScrolled(90.0), clock.at());
        window.update(Message::CloseDevice, clock.at());
        tell(&mut window, &clock, owls, place::Message::Page(place::PageMessage::CloseAccount));
        assert_eq!(window.settings_list_scroll(), 0.0, "settings opened again start at the top");
    }

    #[test]
    fn settings_keep_their_phone_shape_until_the_window_is_desktop_wide_again() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        let owls = id(&window, 0);
        tell(
            &mut window,
            &clock,
            owls,
            place::Message::Page(place::PageMessage::OpenAccount(crate::AccountPage::Account)),
        );
        let at = |window: &Window, width: f32| {
            let room = Room { width, height: 800.0 };
            window.settings_shown(&window.frame(room))
        };
        window.set_room(Room { width: 600.0, height: 800.0 });
        assert_eq!(at(&window, 700.0), SettingsShown::Page);
        window.set_room(Room { width: 700.0, height: 800.0 });
        assert_eq!(at(&window, 700.0), SettingsShown::Page);
        window.set_room(Room { width: 768.0, height: 800.0 });
        assert_eq!(at(&window, 768.0), SettingsShown::Beside);
        window.set_room(Room { width: 700.0, height: 800.0 });
        assert_eq!(at(&window, 700.0), SettingsShown::Beside);
        window.set_room(Room { width: 639.0, height: 800.0 });
        assert_eq!(at(&window, 639.0), SettingsShown::Page);
    }

    #[test]
    fn touch_keeps_the_window_mobile_at_any_width() {
        let clock = Clock(Instant::now());
        let mut window = two_signed_in(&clock);
        window.set_room(WIDE);
        window.set_input(Input::Touch);
        assert_eq!(window.viewport(WIDE).shape, Shape::Mobile);
        assert_eq!(window.frame(WIDE).fold, Fold::Drawer);
        assert!(window.viewport(WIDE).long_press().is_some());
    }
}
