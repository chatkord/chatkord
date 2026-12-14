//! What the window knows of time: when it was last told, the wall clock, the time zone and the day, and when a wake is
//! next due.

use super::*;

/// How many messages may have changed what the window draws; equal before and after a message, nothing drawn did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Revision(u64);

impl Revision {
    pub(super) fn moved(&mut self) {
        self.0 = self.0.wrapping_add(1);
    }
}

/// The times the window was told, and where it is.
#[derive(Debug)]
pub(super) struct Times {
    /// The time the window was last told.
    pub(super) now: Instant,
    /// The wall clock when this window was last told, in seconds since the epoch; none before the first update.
    pub(super) wall: Option<i64>,
    /// The one wake the host keeps, as last asked: a later ask replaces it, so the same time is not asked again.
    pub(super) waking: Option<Instant>,
    /// Where what the window draws stands.
    pub(super) revision: Revision,
    /// Where what the rows of its lists show stands: a list saying where it is moves it not.
    pub(super) rows: Revision,
    /// The time zone messages' days and times are said in; UTC until the host says.
    pub(super) zone: chat::TimeZone,
    /// The day it is there; none until the host says, when every day line says its date.
    pub(super) today: Option<chat::Date>,
}

impl Times {
    /// The times of a window launched at `now`.
    pub(super) fn new(now: Instant) -> Times {
        Times {
            now,
            wall: None,
            waking: None,
            revision: Revision::default(),
            rows: Revision::default(),
            zone: chat::TimeZone::UTC,
            today: None,
        }
    }
}

impl Window {
    /// The day it is where the person is, once the host has said.
    pub fn today(&self) -> Option<chat::Date> {
        self.times.today
    }

    /// The time zone the person is in, which a list's times are said in.
    pub fn zone(&self) -> &chat::TimeZone {
        &self.times.zone
    }

    /// The time this window was last told, which a countdown is drawn from.
    pub fn now(&self) -> Instant {
        self.times.now
    }

    /// The wall clock when this window was last told, in seconds since the epoch, which a mute is measured by; none
    /// before the first update.
    pub fn wall(&self) -> Option<i64> {
        self.times.wall
    }

    /// Where what the window draws stands: a host lays the window out again only once this moved.
    pub fn revision(&self) -> Revision {
        self.times.revision
    }

    /// Where what the rows of its lists show stands: a front end builds a list's rows again only once this moved, and
    /// otherwise follows only where the list is.
    pub fn rows_revision(&self) -> Revision {
        self.times.rows
    }

    /// Whether what the window draws moved since `seen` (none: never seen), which is brought up to now: a host
    /// derives what it shows of the window outside it (the tray's menu, the launcher's badge, what is kept awake)
    /// again only then.
    pub fn moved_since(&self, seen: &mut Option<Revision>) -> bool {
        seen.replace(self.times.revision) != Some(self.times.revision)
    }

    /// The window is told `at`.
    pub(super) fn on_moment(&mut self, at: Moment) {
        self.times.now = at.now;
        self.times.wall = Some(at.wall);
    }

    /// The time zone the host says, told on to every server.
    pub(super) fn on_zone(&mut self, zone: chat::TimeZone) -> Vec<Ask> {
        self.times.zone = zone;
        self.tell_zone();
        Vec::new()
    }

    /// A time token as this reader's clock says it and its tooltip reads: its moment in the time zone the host said, and
    /// `R` from the wall clock of the last update; none where the moment is outside a calendar or the clock is not
    /// known, which leaves the token as it was written.
    pub fn time_said(&self, time: chat::Time) -> Option<chat::TimeSaid> {
        crate::reading::Reading { words: self.words(), zone: &self.times.zone, wall: self.times.wall }.said(time)
    }

    /// The day the host says it is.
    pub(super) fn on_today(&mut self, today: chat::Date) -> Vec<Ask> {
        self.times.today = Some(today);
        Vec::new()
    }

    /// A timer fired: a wake that is past is done, and a toast whose time is past goes.
    pub(super) fn on_tick(&mut self, at: Moment) -> Vec<Ask> {
        self.times.waking = self.times.waking.filter(|when| *when > at.now);
        self.desk.toast = self.desk.toast.take().filter(|toast| toast.shows(at.now));
        self.search.apply(at.now);
        self.tick_dialog(at.now);
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::ADA;
    use crate::harness::{Clock, ada_in_call, tell};

    fn said(window: &Window, time: chat::Time) -> Option<String> {
        window.time_said(time).map(|said| said.text)
    }

    #[test]
    fn a_time_token_is_said_in_the_reader_s_zone_and_relative_from_the_last_update() {
        let clock = Clock(Instant::now());
        let (mut window, _) = ada_in_call(&clock);
        let at = |style| chat::Time { seconds: 1_618_936_830, style: chat::TimeStyle::Moment(style) };
        assert_eq!(said(&window, at(chat::MomentStyle::ShortDateTime)).as_deref(), Some("20 April 2021 4:40 PM"));
        window.update(Message::Zone(chat::TimeZone::fixed(chat::offset(9))), clock.at());
        assert_eq!(said(&window, at(chat::MomentStyle::ShortDateTime)).as_deref(), Some("21 April 2021 1:40 AM"));
        window.update(Message::Zone(chat::TimeZone::fixed(chat::offset(-7))), clock.at());
        assert_eq!(said(&window, at(chat::MomentStyle::LongTime)).as_deref(), Some("9:40:30 AM"));
        let wall = clock.at().wall;
        let ago = chat::Time { seconds: wall - 7_300, style: chat::TimeStyle::Relative };
        assert_eq!(said(&window, ago).as_deref(), Some("2 hours ago"));
        let tip = window.time_said(ago).map(|said| said.tip).unwrap_or_default();
        assert!(tip.ends_with("\n2 hours ago"), "the relative time under the full one: {tip:?}");
        window.update(Message::Zone(chat::TimeZone::UTC), clock.at());
        let tuesday =
            chat::Time { seconds: 1_618_936_830, style: chat::TimeStyle::Moment(chat::MomentStyle::ShortTime) };
        let tip = window.time_said(tuesday).map(|said| said.tip).unwrap_or_default();
        assert!(
            tip.starts_with("Tuesday, 20 April 2021 4:40:30 PM\n"),
            "the full date and time to the second: {tip:?}"
        );
        let outside = chat::Time { seconds: i64::MAX, style: chat::TimeStyle::Moment(chat::MomentStyle::ShortTime) };
        assert_eq!(window.time_said(outside), None, "past what a calendar holds");
    }

    #[test]
    fn what_is_derived_from_the_window_is_derived_again_only_once_it_moved() {
        let clock = Clock(Instant::now());
        let (mut window, owls) = ada_in_call(&clock);
        let mut seen = None;
        assert!(window.moved_since(&mut seen), "never seen");
        assert!(!window.moved_since(&mut seen), "nothing told since");
        let silence = crate::RoomEvent::Levels(vec![(crate::harness::member(ADA), 0)]);
        tell(&mut window, &clock, owls, place::Message::Call(place::CallMessage::Room(silence)));
        assert!(!window.moved_since(&mut seen), "a level that changes nothing drawn");
        window.update(Message::Tick, clock.at());
        assert!(window.moved_since(&mut seen), "a message that may change what is drawn");
        assert!(!window.moved_since(&mut seen), "and once only");
    }
}
