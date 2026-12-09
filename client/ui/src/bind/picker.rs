//! The emoji picker as Slint draws it, wherever it opens: a message's reactions, the composer, the custom status.
//! What it lists is the core's `Picking`; this keeps the lists and what each tab and cell stands for.

use super::Held;
use super::place_held::{phrase, said};
use crate::{PickerCellView, PickerTabKind, PickerTabView, PickerView};
use screens::chat::ReactionEmoji;
use screens::chat::emoji::{self, Group};
use screens::{PickFor, PickerSection, Picking, Place, Window};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;
use words::{Phrase, Sentence};

/// What an emoji picker holds that Slint may not: its tabs and cells, and what each picks.
pub(super) struct PickerHold {
    /// The picker's tabs and cells.
    tabs: Rc<VecModel<PickerTabView>>,
    /// The section each tab is for.
    sections: Vec<PickerSection>,
    cells: Rc<VecModel<PickerCellView>>,
    /// What each cell picks, none for a heading.
    emoji: Vec<Option<ReactionEmoji>>,
    /// Where each section starts in the list, in unzoomed pixels, and the one the core has in view.
    tops: Vec<(f32, PickerSection)>,
    in_view: Option<PickerSection>,
}

impl PickerHold {
    /// Nothing listed.
    pub(super) fn new() -> PickerHold {
        PickerHold {
            tabs: Rc::new(VecModel::default()),
            sections: Vec::new(),
            cells: Rc::new(VecModel::default()),
            emoji: Vec::new(),
            tops: Vec::new(),
            in_view: None,
        }
    }

    /// The picker is closed: it lists nothing.
    pub(super) fn clear(&mut self) {
        self.sections.clear();
        self.emoji.clear();
        self.tops.clear();
        self.in_view = None;
        super::rows(&self.tabs, std::iter::empty());
        super::rows(&self.cells, std::iter::empty());
    }

    /// The section a tab pressed stands for, by its place among the tabs.
    pub(super) fn tab(&self, index: i32) -> Option<PickerSection> {
        self.sections.get(usize::try_from(index).ok()?).copied()
    }

    /// What the cell pressed picks, by its place in the list; none for a heading.
    pub(super) fn picked(&self, index: i32) -> Option<ReactionEmoji> {
        self.emoji.get(usize::try_from(index).ok()?).cloned().flatten()
    }

    /// The section scrolled into view at `offset` (unzoomed), while it is not the one the core has in view already.
    pub(super) fn scrolled_to(&self, offset: f32) -> Option<PickerSection> {
        let seen = self.tops.iter().rev().find(|(top, _)| *top <= offset + 1.0).or(self.tops.first())?.1;
        (self.in_view != Some(seen)).then_some(seen)
    }
}

/// A part of the picker's list: its section's heading, none for a search's matches, and its cells with what each picks.
type PickerGroup = (Option<PickerSection>, Vec<(PickerCellView, ReactionEmoji)>);

/// The tabs the picker lists: what was picked lately, the server's own, and the groups that have a tab.
const TABBED: [Group; 6] = [
    Group::SmileysAndEmotion,
    Group::PeopleAndBody,
    Group::AnimalsAndNature,
    Group::FoodAndDrink,
    Group::Activities,
    Group::Objects,
];

/// The tab of a picker section.
fn tab_kind(section: PickerSection) -> PickerTabKind {
    match section {
        PickerSection::Recent => PickerTabKind::Recent,
        PickerSection::Server => PickerTabKind::Server,
        PickerSection::Group(Group::SmileysAndEmotion) => PickerTabKind::Smileys,
        PickerSection::Group(Group::PeopleAndBody) => PickerTabKind::People,
        PickerSection::Group(Group::AnimalsAndNature) => PickerTabKind::Nature,
        PickerSection::Group(Group::FoodAndDrink) => PickerTabKind::Food,
        PickerSection::Group(Group::Activities) => PickerTabKind::Activities,
        PickerSection::Group(Group::Objects | Group::TravelAndPlaces | Group::Symbols | Group::Flags) => {
            PickerTabKind::Objects
        }
    }
}

/// The name of an emoji group.
const fn group_name(group: Group) -> Phrase {
    match group {
        Group::SmileysAndEmotion => Phrase::EmojiGroupSmileys,
        Group::PeopleAndBody => Phrase::EmojiGroupPeople,
        Group::AnimalsAndNature => Phrase::EmojiGroupNature,
        Group::FoodAndDrink => Phrase::EmojiGroupFood,
        Group::TravelAndPlaces => Phrase::EmojiGroupTravel,
        Group::Activities => Phrase::EmojiGroupActivities,
        Group::Objects => Phrase::EmojiGroupObjects,
        Group::Symbols => Phrase::EmojiGroupSymbols,
        Group::Flags => Phrase::EmojiGroupFlags,
    }
}

/// The emoji picker of `place`, open where `picking` is, its lists kept in `hold`.
pub(super) fn view(
    window: &Window,
    place: &Place,
    picking: Option<&Picking>,
    hold: &mut PickerHold,
    held: &Held,
) -> PickerView {
    let words = window.words();
    let Some(picking) = picking else {
        hold.clear();
        return PickerView::default();
    };
    let picks = window.emoji_picks();
    let custom = place.emoji().all();
    let mut sections = Vec::new();
    if !picks.recent().is_empty() {
        sections.push(PickerSection::Recent);
    }
    if !custom.is_empty() {
        sections.push(PickerSection::Server);
    }
    sections.extend(TABBED.map(PickerSection::Group));
    let server = super::place_held::server_avatar(place, false, &mut held.pictures.borrow_mut());
    let label = |section: PickerSection| match section {
        PickerSection::Recent => phrase(words, Phrase::EmojiRecent),
        PickerSection::Server => said(place.server().shown()),
        PickerSection::Group(group) => phrase(words, group_name(group)),
    };
    super::rows(
        &hold.tabs,
        sections.iter().map(|section| PickerTabView {
            kind: tab_kind(*section),
            label: label(*section),
            chosen: *section == picking.section,
            server: server.clone(),
        }),
    );
    let tone = picks.tone;
    let unicode = |each: &'static emoji::Emoji| {
        let toned = emoji::toned(each, tone);
        (
            PickerCellView {
                glyph: said(toned.as_str()),
                label: said(words.say(&Sentence::EmojiName(each.name().to_owned()))),
                ..PickerCellView::default()
            },
            ReactionEmoji::Unicode(toned.as_str().to_owned()),
        )
    };
    let server = |own: &screens::ServerEmoji| {
        (
            PickerCellView {
                picture: super::place_chat::slot(held, own.file, design::Radius::None),
                pictured: place.file_ready(&own.file),
                label: said(own.written()),
                ..PickerCellView::default()
            },
            ReactionEmoji::Custom(own.id.clone()),
        )
    };
    // The list: every section one after the other, each under its heading; a search is one list of what it finds.
    let mut groups: Vec<PickerGroup> = Vec::new();
    if picking.query.is_empty() {
        for section in &sections {
            let cells: Vec<_> = match section {
                PickerSection::Recent => picks
                    .recent()
                    .iter()
                    .filter_map(|picked| match picked {
                        ReactionEmoji::Unicode(glyph) => emoji::known(glyph).map(unicode),
                        ReactionEmoji::Custom(id) => custom.iter().find(|own| own.id == *id).map(server),
                    })
                    .collect(),
                PickerSection::Server => custom.iter().map(server).collect(),
                PickerSection::Group(group) => emoji::in_group(*group).map(unicode).collect(),
            };
            groups.push((Some(*section), cells));
        }
    } else {
        let wanted = picking.query.to_lowercase();
        let mut found: Vec<_> =
            custom.iter().filter(|own| own.name.as_str().to_lowercase().contains(&wanted)).map(server).collect();
        found.extend(emoji::search(&picking.query).map(unicode));
        groups.push((None, found));
    }
    let none = if groups.iter().all(|(_, cells)| cells.is_empty()) && !picking.query.is_empty() {
        phrase(words, Phrase::NoEmojiMatch)
    } else {
        SharedString::default()
    };
    let columns = design::EMOJI_GRID_COLUMNS;
    let (mut heads, mut rows) = (0_i32, 0_i32);
    let mut entries: Vec<(PickerCellView, Option<ReactionEmoji>)> = Vec::new();
    let mut tops = Vec::new();
    for (section, cells) in groups {
        if cells.is_empty() {
            continue;
        }
        if let Some(section) = section {
            let counted = |count: i32| f32::from(i16::try_from(count).unwrap_or(0));
            tops.push((counted(heads) * design::EMOJI_PICKER_HEADING + counted(rows) * design::EMOJI_CELL, section));
            entries.push((PickerCellView { heading: label(section), heads, rows, ..PickerCellView::default() }, None));
            heads += 1;
        }
        let count = cells.len();
        for (at, (cell, emoji)) in cells.into_iter().enumerate() {
            let counted = |part: usize| i32::try_from(part).unwrap_or(0);
            entries.push((
                PickerCellView { heads, rows: rows + counted(at / columns), col: counted(at % columns), ..cell },
                Some(emoji),
            ));
        }
        rows += i32::try_from(count.div_ceil(columns)).unwrap_or(0);
    }
    let zoom = held.zoom.get();
    let jump_to = tops.iter().find(|(_, section)| *section == picking.section).map_or(0.0, |(top, _)| *top) * zoom;
    hold.sections = sections;
    hold.tops = tops;
    hold.in_view = Some(picking.section);
    hold.emoji = entries.iter().map(|(_, emoji)| emoji.clone()).collect();
    super::rows(&hold.cells, entries.into_iter().map(|(cell, _)| cell));
    let sample = emoji::known("\u{270B}").map_or("\u{270B}", |hand| emoji::toned(hand, tone).as_str());
    PickerView {
        open: true,
        for_message: matches!(picking.target, PickFor::Message(_)),
        label: phrase(
            words,
            match picking.target {
                PickFor::Message(_) => Phrase::AddReaction,
                PickFor::Composer => Phrase::Emoji,
                PickFor::Status => Phrase::ChooseAnEmoji,
            },
        ),
        search: phrase(words, Phrase::FindEmoji),
        query: said(&picking.query),
        tone: said(sample),
        tone_label: phrase(words, Phrase::SkinTone),
        tabs: ModelRc::from(hold.tabs.clone()),
        cells: ModelRc::from(hold.cells.clone()),
        columns: i32::try_from(columns).unwrap_or(1),
        heads,
        rows,
        jump: i32::try_from(picking.jump).unwrap_or(i32::MAX),
        jump_to,
        none,
    }
}
