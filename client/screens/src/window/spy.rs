//! Which headed section of the open settings page is in view, from the tops the front end measured and how far the page
//! is scrolled, and what a press on a section's row scrolls to.

use super::*;
use crate::settings_catalogue::SectionId;

/// A section counts as in view once its top is this far above the scroll.
pub(crate) const OFFSET: f32 = 24.0;

/// The slack, in logical pixels, within which a scroll equals a position.
pub(crate) const EPSILON: f32 = 2.0;

/// A scroll the front end glides to, or jumps to where less movement is asked for: to `offset`, the `serial`th asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScrollTo {
    /// How far down the page, in logical pixels at zoom 1.
    pub offset: f32,
    /// How many scrolls were asked of the front end in all, this one included: a new one is a new number.
    pub serial: u32,
}

/// What the front end tells of the open page's scroll, and what a person pressed in its section tree.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SpyMessage {
    /// A section's top in the page, as laid out, in logical pixels at zoom 1.
    Top(SectionId, f32),
    /// The page scrolled: how far, how far it can, and how tall the view is.
    Scrolled {
        /// How far down the page is scrolled.
        by: f32,
        /// How far it can be scrolled.
        reach: f32,
        /// How tall the view is.
        height: f32,
    },
    /// A section's row pressed in the tree: the page scrolls to it.
    Section(SectionId),
    /// The current page's row pressed again: its tree folds, or unfolds.
    Fold,
}

/// Where the open page is scrolled and where each of its headed sections starts, as the front end measured them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Spy {
    target: Option<SettingsTarget>,
    tops: Vec<(SectionId, f32)>,
    scrolled: f32,
    reach: f32,
    height: f32,
    pinned: Option<Pinned>,
    folded: bool,
    scroll: Option<ScrollTo>,
}

/// A section pressed in the tree, held as the one in view while the page glides from `from` to `at` and then stays there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pinned {
    id: SectionId,
    from: f32,
    at: f32,
}

impl Pinned {
    /// Whether a page scrolled `by` is still on the glide's way, or where it ended, within [`EPSILON`].
    fn holds(&self, by: f32) -> bool {
        let (low, high) = if self.from <= self.at { (self.from, self.at) } else { (self.at, self.from) };
        (low - EPSILON..=high + EPSILON).contains(&by)
    }
}

/// The scroll at which each section is in view: its top less [`OFFSET`], except that the sections the scroll cannot
/// reach share the last stretch of the scroll between them, so that the last of them is in view at the page's end.
fn thresholds(tops: &[(SectionId, f32)], reach: f32, height: f32) -> Vec<(SectionId, f32)> {
    let raw: Vec<(SectionId, f32)> = tops.iter().map(|(id, top)| (*id, top - OFFSET)).collect();
    let (Some(last), true) = (raw.last().map(|(_, at)| *at), reach > 0.0) else { return raw };
    let Some(first) = raw.iter().position(|(_, at)| *at > reach - EPSILON) else { return raw };
    let span = last - reach;
    if span <= 0.0 {
        return raw
            .into_iter()
            .enumerate()
            .map(|(at, (id, was))| (id, if at >= first { reach } else { was }))
            .collect();
    }
    let floor = if first == 0 { 0.0 } else { raw[first - 1].1.clamp(0.0, reach) };
    let zone = span.min((height - OFFSET).max(0.0)).min(reach - floor);
    raw.into_iter()
        .enumerate()
        .map(|(at, (id, was))| {
            if at < first {
                return (id, was);
            }
            let share = ((was - reach) / span).clamp(0.0, 1.0);
            (id, reach - zone * (1.0 - share))
        })
        .collect()
}

/// The section in view: the last whose threshold the scroll has reached, the first when none has been.
pub(crate) fn active(tops: &[(SectionId, f32)], scrolled: f32, reach: f32, height: f32) -> Option<SectionId> {
    let thresholds = thresholds(tops, reach, height);
    let first = thresholds.first().map(|(id, _)| *id)?;
    let reached = thresholds.iter().rev().find(|(_, at)| *at <= scrolled + EPSILON).map(|(id, _)| *id);
    Some(reached.unwrap_or(first))
}

impl Spy {
    /// The page the spy reads is `target` now: a different page's tops, pin and fold are put away.
    pub(crate) fn page(&mut self, target: Option<SettingsTarget>) {
        if self.target == target {
            return;
        }
        *self = Spy { target, scroll: self.scroll, ..Spy::default() };
    }

    /// What the front end said, or a person pressed.
    pub(crate) fn update(&mut self, message: SpyMessage) {
        match message {
            SpyMessage::Top(id, top) => {
                match self.tops.iter_mut().find(|(held, _)| *held == id) {
                    Some(held) => held.1 = top,
                    None => self.tops.push((id, top)),
                }
                self.tops.sort_by(|a, b| a.1.total_cmp(&b.1));
            }
            SpyMessage::Scrolled { by, reach, height } => {
                self.scrolled = by;
                self.reach = reach;
                self.height = height;
                self.pinned = self.pinned.filter(|pinned| pinned.holds(by)).map(|pinned| {
                    // Arrived: from here on only a scroll within the slack keeps it.
                    if (by - pinned.at).abs() <= EPSILON { Pinned { from: pinned.at, ..pinned } } else { pinned }
                });
            }
            SpyMessage::Section(id) => {
                let Some((_, top)) = self.tops.iter().find(|(held, _)| *held == id) else { return };
                let offset = (top - OFFSET).clamp(0.0, self.reach.max(0.0));
                self.pinned = Some(Pinned { id, from: self.scrolled, at: offset });
                let serial = self.scroll.map_or(0, |asked| asked.serial) + 1;
                self.scroll = Some(ScrollTo { offset, serial });
            }
            SpyMessage::Fold => self.folded = !self.folded,
        }
    }

    /// The section in view: a pressed one while the page glides to it and stays there, else the one the scroll is in.
    pub(crate) fn current(&self) -> Option<SectionId> {
        match self.pinned {
            Some(pinned) if pinned.holds(self.scrolled) => Some(pinned.id),
            Some(_) | None => active(&self.tops, self.scrolled, self.reach, self.height),
        }
    }

    /// Whether a press on the current page's row folded its tree.
    pub(crate) fn folded(&self) -> bool {
        self.folded
    }

    /// Whether what the spy holds was measured on `target`, the page open now.
    pub(crate) fn reads(&self, target: Option<SettingsTarget>) -> bool {
        self.target == target
    }

    /// The last scroll asked of the front end.
    pub(crate) fn scroll(&self) -> Option<ScrollTo> {
        self.scroll
    }
}

impl Window {
    /// The headed section of the open settings page in view; none before the front end measured any.
    pub fn current_section(&self) -> Option<SectionId> {
        let spy = &self.layout.spy;
        spy.reads(self.settings_target()).then(|| spy.current()).flatten()
    }

    /// The scroll the front end is to carry out, when it is a new one by its serial.
    pub fn settings_scroll(&self) -> Option<ScrollTo> {
        self.layout.spy.scroll()
    }

    /// What the front end told of the page's scroll, or a press in the section tree. What is drawn moves only where
    /// the section in view, the fold or the scroll asked did.
    pub(super) fn on_spy(&mut self, message: SpyMessage) -> Vec<Ask> {
        let before =
            (self.current_section(), self.layout.spy.reads(self.settings_target()) && self.layout.spy.folded());
        let target = self.settings_target();
        let scroll = self.layout.spy.scroll();
        self.layout.spy.page(target);
        self.layout.spy.update(message);
        let after = (self.current_section(), self.layout.spy.folded());
        if before != after || scroll != self.layout.spy.scroll() {
            self.times.revision.moved();
        }
        Vec::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: SectionId = SectionId::ProfileCustomization;
    const B: SectionId = SectionId::SignInDetails;
    const C: SectionId = SectionId::DangerZone;
    const D: SectionId = SectionId::Preview;

    fn tops() -> Vec<(SectionId, f32)> {
        vec![(A, 0.0), (B, 500.0), (C, 1000.0), (D, 1500.0)]
    }

    #[test]
    fn the_section_in_view_is_the_last_whose_top_less_24_is_scrolled_past() {
        let tops = [(A, 0.0), (B, 524.0), (C, 1124.0)];
        assert_eq!(active(&tops, 497.0, 0.0, 400.0), Some(A));
        assert_eq!(active(&tops, 500.0, 0.0, 400.0), Some(B), "its top less 24, reached");
        assert_eq!(active(&tops, 498.0, 0.0, 400.0), Some(B), "within the 2 px of slack");
        assert_eq!(active(&tops, 1100.0, 0.0, 400.0), Some(C));
    }

    #[test]
    fn none_scrolled_past_is_the_first() {
        assert_eq!(active(&[(A, 300.0), (B, 900.0)], 0.0, 0.0, 400.0), Some(A));
        assert_eq!(active(&[], 0.0, 0.0, 400.0), None);
    }

    #[test]
    fn sections_the_scroll_cannot_reach_spread_over_its_last_part() {
        // The page scrolls 600 at most, so the last two sections (tops 1000 and 1500) could never be scrolled to.
        let (reach, height) = (600.0, 400.0);
        assert_eq!(active(&tops(), 600.0, reach, height), Some(D), "the end of the page is the last section");
        assert_eq!(active(&tops(), 560.0, reach, height), Some(C), "a little before it, the one before");
        assert_eq!(active(&tops(), 100.0, reach, height), Some(A));
        assert_eq!(active(&tops(), 480.0, reach, height), Some(B), "reachable sections keep their own tops");
    }

    #[test]
    fn a_pressed_section_holds_while_the_scroll_stays_within_2() {
        let mut spy = Spy::default();
        for (id, top) in tops() {
            spy.update(SpyMessage::Top(id, top));
        }
        spy.update(SpyMessage::Scrolled { by: 0.0, reach: 600.0, height: 400.0 });
        spy.update(SpyMessage::Section(C));
        assert_eq!(spy.current(), Some(C), "pressed, so current before the page has moved");
        spy.update(SpyMessage::Scrolled { by: 600.0, reach: 600.0, height: 400.0 });
        assert_eq!(
            spy.current(),
            Some(C),
            "the page arrived where the press put it, where the last section is in view"
        );
        spy.update(SpyMessage::Scrolled { by: 598.0, reach: 600.0, height: 400.0 });
        assert_eq!(spy.current(), Some(C), "within 2 of the pin");
        spy.update(SpyMessage::Scrolled { by: 100.0, reach: 600.0, height: 400.0 });
        assert_eq!(spy.current(), Some(A), "farther, the pin is dropped");
        spy.update(SpyMessage::Scrolled { by: 600.0, reach: 600.0, height: 400.0 });
        assert_eq!(spy.current(), Some(D), "and does not come back");
    }

    #[test]
    fn a_pressed_section_holds_through_the_glide_past_the_sections_between() {
        let mut spy = Spy::default();
        for (id, top) in tops() {
            spy.update(SpyMessage::Top(id, top));
        }
        spy.update(SpyMessage::Scrolled { by: 600.0, reach: 600.0, height: 400.0 });
        spy.update(SpyMessage::Section(A));
        for by in [500.0, 300.0, 100.0, 0.0] {
            spy.update(SpyMessage::Scrolled { by, reach: 600.0, height: 400.0 });
            assert_eq!(spy.current(), Some(A), "gliding up past {by}");
        }
        spy.update(SpyMessage::Scrolled { by: 480.0, reach: 600.0, height: 400.0 });
        assert_eq!(spy.current(), Some(B), "arrived, a scroll back down is a person's own");
        spy.update(SpyMessage::Section(C));
        spy.update(SpyMessage::Scrolled { by: 300.0, reach: 600.0, height: 400.0 });
        assert_eq!(spy.current(), Some(A), "a scroll off the glide's way drops the pin before it arrives");
    }

    #[test]
    fn a_press_scrolls_to_its_top_less_24_clamped_to_the_reach() {
        let mut spy = Spy::default();
        for (id, top) in tops() {
            spy.update(SpyMessage::Top(id, top));
        }
        spy.update(SpyMessage::Scrolled { by: 0.0, reach: 600.0, height: 400.0 });
        spy.update(SpyMessage::Section(B));
        assert_eq!(spy.scroll(), Some(ScrollTo { offset: 476.0, serial: 1 }));
        spy.update(SpyMessage::Section(D));
        assert_eq!(spy.scroll(), Some(ScrollTo { offset: 600.0, serial: 2 }), "past the reach, the reach");
        spy.update(SpyMessage::Section(A));
        assert_eq!(spy.scroll(), Some(ScrollTo { offset: 0.0, serial: 3 }), "the first never scrolls above the page");
    }

    #[test]
    fn another_page_puts_the_tops_and_the_fold_away() {
        let mut spy = Spy::default();
        spy.page(Some(SettingsTarget::Profile));
        spy.update(SpyMessage::Top(A, 10.0));
        spy.update(SpyMessage::Fold);
        assert!(spy.folded());
        spy.page(Some(SettingsTarget::Profile));
        assert!(spy.folded(), "the same page keeps it");
        spy.page(Some(SettingsTarget::Account));
        assert!(!spy.folded());
        assert_eq!(spy.current(), None);
    }
}
