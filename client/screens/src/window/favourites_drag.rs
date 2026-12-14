//! A favourite or a category of Favourites' list dragged to another place in it: what the drop would change, which
//! the list shows while it is allowed, and the change itself, made on each server that holds it.

use super::favourites::FavouriteItem;
use super::*;
use crate::place::{Edit, FavouritesMessage, Target};

/// Where a dragged favourite or category is dropped, by a row or a heading of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FavouriteDrop {
    /// Just above a favourite's row.
    Above(PlaceId, Target),
    /// Just below a favourite's row.
    Below(PlaceId, Target),
    /// On a category's heading: a favourite goes to that category's end, a category goes above it.
    Heading(String),
    /// Just below a category's heading: a category goes below it.
    BelowHeading(String),
}

impl FavouritesView<'_> {
    /// The rows listed together with `row` on its server, in order, and where they go to its end.
    fn siblings(&self, row: &(PlaceId, &Target)) -> Option<(Vec<&FavouriteItem<'_>>, Option<&str>)> {
        let same = |items: &[FavouriteItem<'_>]| items.iter().any(|item| (item.place, &item.target) == *row);
        if same(&self.loose) {
            return Some((self.loose.iter().filter(|item| item.place == row.0).collect(), None));
        }
        let section = self.sections.iter().find(|section| same(&section.rows))?;
        Some((section.rows.iter().filter(|item| item.place == row.0).collect(), Some(section.name.as_str())))
    }

    /// The change on a server that dropping the favourite `target` of `place` makes, or none where it changes
    /// nothing or the drop is on another server's row.
    pub fn favourite_drop(&self, place: PlaceId, target: &Target, onto: &FavouriteDrop) -> Option<(PlaceId, Edit)> {
        let edit = match onto {
            FavouriteDrop::Heading(name) => Edit::MoveIn { target: target.clone(), category: Some(name.clone()) },
            FavouriteDrop::BelowHeading(_) => return None,
            FavouriteDrop::Above(at, row) | FavouriteDrop::Below(at, row) => {
                if *at != place {
                    return None;
                }
                let (listed, category) = self.siblings(&(*at, row))?;
                let index = listed.iter().position(|item| item.target == *row)?;
                let below = matches!(onto, FavouriteDrop::Below(..));
                let gap = index + usize::from(below);
                let own = listed.iter().position(|item| item.target == *target);
                if own.is_some_and(|own| own == gap || own + 1 == gap) {
                    return None;
                }
                match listed.get(gap) {
                    Some(next) => Edit::Before { target: target.clone(), before: next.target.clone() },
                    None => Edit::MoveIn { target: target.clone(), category: category.map(str::to_owned) },
                }
            }
        };
        Some((place, edit))
    }

    /// The categories `name` is dropped before, as the name of the category it lands above, or last.
    fn category_before(&self, onto: &FavouriteDrop) -> Option<Option<&str>> {
        let names: Vec<&str> = self.sections.iter().map(|section| section.name.as_str()).collect();
        match onto {
            FavouriteDrop::Heading(name) => names.iter().position(|held| held == name).map(|at| Some(names[at])),
            FavouriteDrop::BelowHeading(name) => {
                names.iter().position(|held| held == name).map(|at| names.get(at + 1).copied())
            }
            FavouriteDrop::Above(..) | FavouriteDrop::Below(..) => None,
        }
    }
}

impl Window {
    /// Whether the favourite `target` of `place` may be dropped there.
    pub fn may_drop_favourite(&self, place: PlaceId, target: &Target, onto: &FavouriteDrop) -> bool {
        self.favourites().is_some_and(|view| view.favourite_drop(place, target, onto).is_some())
    }

    /// Whether the category `name` may be dropped there.
    pub fn may_drop_category(&self, name: &str, onto: &FavouriteDrop) -> bool {
        self.favourites().is_some_and(|view| {
            view.category_before(onto)
                .is_some_and(|before| before != Some(name) && !self.category_stays(&view, name, before))
        })
    }

    fn category_stays(&self, view: &FavouritesView<'_>, name: &str, before: Option<&str>) -> bool {
        let names: Vec<&str> = view.sections.iter().map(|section| section.name.as_str()).collect();
        let at = names.iter().position(|held| *held == name);
        let to = before.and_then(|before| names.iter().position(|held| *held == before)).unwrap_or(names.len());
        at.is_none_or(|at| to == at || to == at + 1)
    }

    pub(super) fn on_favourites_drop(
        &mut self,
        place: PlaceId,
        target: &Target,
        onto: &FavouriteDrop,
        at: Moment,
    ) -> Vec<Ask> {
        let edit = self.merged_favourites().favourite_drop(place, target, onto);
        edit.map(|(place, edit)| self.on_favourite_edit(place, edit, at)).unwrap_or_default()
    }

    /// The category `name` moved on every server that holds it: before the category of the name the drop names where
    /// that server holds one, else last.
    pub(super) fn on_favourites_drop_category(&mut self, name: &str, onto: &FavouriteDrop, at: Moment) -> Vec<Ask> {
        let before = self.merged_favourites().category_before(onto).map(|before| before.map(str::to_owned));
        let Some(before) = before else { return Vec::new() };
        self.desk.menu = None;
        let moves: Vec<(PlaceId, Edit)> = self
            .places
            .iter()
            .filter_map(|place| {
                let held = place.favourites().ready()?;
                let named = |wanted: &str| held.kept.categories.iter().position(|folder| folder.name == wanted);
                let index = named(name)?;
                Some((place.id(), Edit::MoveCategory { index, before: before.as_deref().and_then(named) }))
            })
            .collect();
        moves
            .into_iter()
            .flat_map(|(id, edit)| self.at(id, place::Message::Favourites(FavouritesMessage::Do(edit)), at))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::Clock;
    use crate::window::favourites::tests::{channel, offering, place_of, read};
    use std::time::Instant;

    #[test]
    fn a_drop_on_a_row_goes_before_the_next_or_last_and_on_a_heading_to_its_end_never_to_another_servers_row() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        window.update(Message::Favourites, clock.at());
        read(&mut window, &clock, owls, place_of(&["general", "lounge"], &[("Games", &[])]));
        read(&mut window, &clock, books, place_of(&["general"], &[]));
        let view = window.merged_favourites();
        let (general, lounge) = (channel("general"), channel("lounge"));
        assert_eq!(
            view.favourite_drop(owls, &lounge, &FavouriteDrop::Above(owls, general.clone())),
            Some((owls, Edit::Before { target: lounge.clone(), before: general.clone() }))
        );
        assert_eq!(
            view.favourite_drop(owls, &general, &FavouriteDrop::Below(owls, lounge.clone())),
            Some((owls, Edit::MoveIn { target: general.clone(), category: None })),
            "below the last goes to the end"
        );
        assert_eq!(view.favourite_drop(owls, &general, &FavouriteDrop::Above(owls, lounge.clone())), None, "no move");
        assert_eq!(view.favourite_drop(owls, &general, &FavouriteDrop::Above(books, general.clone())), None);
        assert_eq!(
            view.favourite_drop(owls, &general, &FavouriteDrop::Heading("Games".into())),
            Some((owls, Edit::MoveIn { target: general, category: Some("Games".into()) }))
        );
    }

    #[test]
    fn a_category_dropped_moves_on_each_server_that_holds_it_and_not_onto_itself() {
        let clock = Clock(Instant::now());
        let (mut window, owls, books) = offering(&clock);
        window.update(Message::Favourites, clock.at());
        read(&mut window, &clock, owls, place_of(&[], &[("Games", &[]), ("Work", &[])]));
        read(&mut window, &clock, books, place_of(&[], &[("Work", &[]), ("Games", &[])]));
        assert!(window.may_drop_category("Work", &FavouriteDrop::Heading("Games".into())));
        assert!(!window.may_drop_category("Games", &FavouriteDrop::Heading("Games".into())));
        assert!(!window.may_drop_category("Games", &FavouriteDrop::BelowHeading("Games".into())));
        assert!(!window.may_drop_category("Games", &FavouriteDrop::Heading("Work".into())), "already just above it");
        let todo = window
            .update(Message::FavouritesDropCategory("Work".into(), FavouriteDrop::Heading("Games".into())), clock.at());
        assert!(!todo.is_empty(), "a server holding it is asked: {todo:?}");
    }
}
