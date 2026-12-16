//! How this account keeps the server's channel list: which categories it folded and whether it hides muted channels,
//! kept at the server for the account and told to its devices. A change is shown at once and sent as only what it
//! changed, so a device holding an older view never undoes another's.

use super::*;
use proto::chatkord_v1 as wire;
use std::collections::BTreeSet;

/// The account's view of the channel list, whole.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ListView {
    /// The categories folded; one that no longer exists is never told.
    pub folded: BTreeSet<CategoryId>,
    /// Muted channels are left out of the list unless open, joined or speaking.
    pub hide_muted: bool,
    /// Its revision as the server keeps it: 0 while no change of it was kept.
    pub revision: u64,
}

impl ListView {
    /// The view the wire states; an id out of shape is a server not keeping the protocol, and is passed over.
    pub fn read(told: &wire::ChannelListView) -> ListView {
        ListView {
            folded: told.folded.iter().filter_map(|id| CategoryId::parse(id)).collect(),
            hide_muted: told.hide_muted,
            revision: told.revision,
        }
    }
}

/// What a place holds of the view: it as last kept, and the changes sent and not yet answered.
#[derive(Clone, Debug, Default)]
pub(crate) struct Held {
    /// The view as shown; where the server keeps none, as this run made it.
    pub(crate) kept: ListView,
    /// The sets sent and not answered: what the server tells meanwhile waits for the last answer, which holds it all.
    sent: u32,
}

/// What the server says of the view.
#[derive(Clone, Debug)]
pub enum ViewMessage {
    /// The view, read, or why not.
    Read(Result<ListView, LinkError>),
    /// The view as the server tells it now, whole, from another device or this.
    Changed(ListView),
    /// The server's answer to a change: the view as kept.
    Set(Result<ListView, LinkError>),
}

impl Place {
    /// Whether this server keeps the channel list's view with the account, as its greeting said.
    pub fn keeps_view(&self) -> bool {
        self.served.offers(wire::Feature::ChannelListView)
    }

    /// The categories folded here.
    pub fn folded(&self) -> &BTreeSet<CategoryId> {
        &self.view.kept.folded
    }

    /// Whether muted channels are left out of the list.
    pub fn hides_muted(&self) -> bool {
        self.view.kept.hide_muted
    }

    /// Whether the list has categories and every one is folded.
    pub fn all_folded(&self) -> bool {
        let categories = self.categories();
        !categories.is_empty() && categories.iter().all(|id| self.view.kept.folded.contains(id))
    }

    /// The categories the list holds, in its order; none while it is not read.
    fn categories(&self) -> Vec<CategoryId> {
        let Some(Lobby::Ready(listed)) = self.lobby() else { return Vec::new() };
        listed
            .in_order()
            .iter()
            .filter_map(|entry| match entry {
                ListEntry::Category(category) => Some(category.id.clone()),
                ListEntry::Text(_) | ListEntry::Voice(_) | ListEntry::Link(_) => None,
            })
            .collect()
    }

    /// The ask that reads the view, where the server keeps it.
    pub(super) fn read_view(&self) -> Option<Ask> {
        self.keeps_view().then(ops::get_view)
    }

    /// A category's header pressed: it folds, or opens.
    pub(super) fn fold(&mut self, category: CategoryId) -> Vec<Ask> {
        if self.view.kept.folded.contains(&category) {
            self.change(&[], &[category], None)
        } else {
            self.change(&[category], &[], None)
        }
    }

    /// "Collapse all categories", or "Expand all categories" once every one is folded: one change of them all.
    pub(super) fn fold_all(&mut self) -> Vec<Ask> {
        let categories = self.categories();
        if self.all_folded() { self.change(&[], &categories, None) } else { self.change(&categories, &[], None) }
    }

    /// Muted channels left out of the list, or listed again.
    pub(super) fn hide_muted(&mut self, hide: bool) -> Vec<Ask> {
        if self.keeps_view() { self.change(&[], &[], Some(hide)) } else { Vec::new() }
    }

    /// `fold` folded, `unfold` opened and `hide_muted` set, shown at once; what the server keeps is told only what
    /// changed, and only where it keeps a view: elsewhere the folds stand for this run.
    fn change(&mut self, fold: &[CategoryId], unfold: &[CategoryId], hide_muted: Option<bool>) -> Vec<Ask> {
        let kept = &mut self.view.kept;
        let fold: Vec<CategoryId> = fold.iter().filter(|id| kept.folded.insert((*id).clone())).cloned().collect();
        let unfold: Vec<CategoryId> = unfold.iter().filter(|id| kept.folded.remove(*id)).cloned().collect();
        let hide_muted = hide_muted.filter(|hide| std::mem::replace(&mut kept.hide_muted, *hide) != *hide);
        if !self.keeps_view() || (fold.is_empty() && unfold.is_empty() && hide_muted.is_none()) {
            return Vec::new();
        }
        self.view.sent += 1;
        vec![ops::set_view(&fold, &unfold, hide_muted)]
    }

    /// The server's word on the view: taken whole when this device takes it (`takes`); a refused change is said
    /// and the view read again, which puts it back.
    pub(super) fn on_view(&mut self, message: ViewMessage, told: &mut Option<Told>) -> Vec<Ask> {
        let said = |why: &LinkError| Some(Told::Toast(Telling::of(design::Status::Danger, failure::said(why))));
        match message {
            ViewMessage::Read(Ok(view)) | ViewMessage::Changed(view) => {
                if self.takes(&view) {
                    self.view.kept = view;
                }
                Vec::new()
            }
            ViewMessage::Read(Err(why)) => {
                *told = said(&why);
                Vec::new()
            }
            ViewMessage::Set(answer) => {
                self.view.sent = self.view.sent.saturating_sub(1);
                match answer {
                    Ok(view) => {
                        if self.takes(&view) {
                            self.view.kept = view;
                        }
                        Vec::new()
                    }
                    Err(why) => {
                        *told = said(&why);
                        self.read_view().into_iter().collect()
                    }
                }
            }
        }
    }

    /// Whether a view is taken: none while a change of this device's is in flight, for its answer holds it all; then,
    /// where the server keeps a revision, none older than the held one, so an older view told after a newer undoes
    /// nothing. One as old as the held is taken: a refused change shown at once is put back by the view read again.
    fn takes(&self, view: &ListView) -> bool {
        self.view.sent == 0
            && (!self.served.offers(wire::Feature::ChannelListViewRevision) || view.revision >= self.view.kept.revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::harness::{self, Clock, refused, sends, tell};
    use proto::chatkord_v1::{CategorySummary, ChannelKind, ChannelSummary, ChannelsSummary, ErrorCode};
    use proto::rules::Grants;

    fn category(id: &str) -> CategoryId {
        CategoryId::parse(id).expect("an id")
    }

    fn view(folded: &[&str], hide_muted: bool) -> ListView {
        ListView { folded: folded.iter().map(|id| category(id)).collect(), hide_muted, ..Default::default() }
    }

    /// A server offering `offers` whose list holds the categories `chat` and `games`.
    fn serving(clock: &Clock, offers: &[wire::Feature]) -> (crate::Window, crate::PlaceId) {
        let (mut window, owls) = harness::holding(clock, Grants::default());
        if !offers.is_empty() {
            harness::offering(&mut window, clock, owls, offers);
        }
        let channel = |id: &str, category: &str| ChannelSummary {
            channel_id: id.into(),
            name: id.into(),
            kind: ChannelKind::Text.into(),
            timeline_id: format!("t-{id}"),
            category_id: Some(category.into()),
            ..Default::default()
        };
        let summary = ChannelsSummary {
            categories: (0..)
                .zip(["chat", "games"])
                .map(|(position, id)| CategorySummary { category_id: id.into(), name: id.into(), position })
                .collect(),
            channels: vec![channel("general", "chat"), channel("quake", "games")],
            version: 1,
            ..Default::default()
        };
        let listed = crate::place::LobbyMessage::Channels(Ok(Box::new(crate::listed(&summary))));
        tell(&mut window, clock, owls, crate::place::Message::Lobby(listed));
        (window, owls)
    }

    fn set(fold: &[&str], unfold: &[&str], hide_muted: Option<bool>) -> wire::SetChannelListView {
        let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
        wire::SetChannelListView { fold: ids(fold), unfold: ids(unfold), hide_muted }
    }

    fn folded(window: &crate::Window, owls: crate::PlaceId) -> Vec<String> {
        window.place(owls).expect("place").folded().iter().map(|id| id.as_str().to_owned()).collect()
    }

    #[test]
    fn a_fold_is_shown_at_once_and_sent_as_only_what_it_changed() {
        let clock = Clock(std::time::Instant::now());
        let (mut window, owls) = serving(&clock, &[wire::Feature::ChannelListView]);
        let todo = tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category("chat"))),
        );
        assert!(matches!(&todo[..], [crate::Ask::At(_, ask)] if sends(ask, set(&["chat"], &[], None))), "{todo:?}");
        assert_eq!(folded(&window, owls), ["chat"]);
        let todo = tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category("chat"))),
        );
        assert!(matches!(&todo[..], [crate::Ask::At(_, ask)] if sends(ask, set(&[], &["chat"], None))), "{todo:?}");
        assert!(folded(&window, owls).is_empty());
    }

    #[test]
    fn the_view_read_on_sign_in_and_one_told_from_another_device_are_taken_whole() {
        let clock = Clock(std::time::Instant::now());
        let (mut window, owls) = serving(&clock, &[wire::Feature::ChannelListView]);
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Read(Ok(view(&["games"], true)))));
        assert_eq!(folded(&window, owls), ["games"]);
        assert!(window.place(owls).expect("place").hides_muted());
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Changed(view(&["chat"], false))));
        assert_eq!(folded(&window, owls), ["chat"]);
        assert!(!window.place(owls).expect("place").hides_muted());
    }

    #[test]
    fn what_the_server_tells_while_a_change_is_in_flight_waits_for_its_answer() {
        let clock = Clock(std::time::Instant::now());
        let (mut window, owls) = serving(&clock, &[wire::Feature::ChannelListView]);
        tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category("chat"))),
        );
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Changed(view(&[], false))));
        assert_eq!(folded(&window, owls), ["chat"], "not undone by an older telling");
        tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::View(ViewMessage::Set(Ok(view(&["chat", "games"], false)))),
        );
        assert_eq!(folded(&window, owls), ["chat", "games"], "the answer holds another device's fold too");
    }

    #[test]
    fn an_older_view_told_after_a_newer_undoes_nothing() {
        let clock = Clock(std::time::Instant::now());
        let features = [wire::Feature::ChannelListView, wire::Feature::ChannelListViewRevision];
        let (mut window, owls) = serving(&clock, &features);
        let at = |folded: &[&str], revision: u64| ListView {
            folded: folded.iter().map(|id| category(id)).collect(),
            hide_muted: false,
            revision,
        };
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Changed(at(&["chat"], 2))));
        assert_eq!(folded(&window, owls), ["chat"]);
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Changed(at(&["games"], 1))));
        assert_eq!(folded(&window, owls), ["chat"], "a telling older than the held view undoes nothing");
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Set(Ok(at(&["games"], 1)))));
        assert_eq!(folded(&window, owls), ["chat"], "not even the device's own answer, when it is older");
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Changed(at(&[], 3))));
        assert!(folded(&window, owls).is_empty(), "a newer telling is taken whole");
    }

    #[test]
    fn with_revisions_a_change_in_flight_waits_for_its_answer_and_a_refused_one_is_put_back() {
        let clock = Clock(std::time::Instant::now());
        let features = [wire::Feature::ChannelListView, wire::Feature::ChannelListViewRevision];
        let (mut window, owls) = serving(&clock, &features);
        let at = |folded: &[&str], revision: u64| ListView {
            folded: folded.iter().map(|id| category(id)).collect(),
            hide_muted: false,
            revision,
        };
        let fold = |id: &str| crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category(id)));
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Read(Ok(at(&[], 1)))));
        tell(&mut window, &clock, owls, fold("chat"));
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Changed(at(&["games"], 2))));
        assert_eq!(folded(&window, owls), ["chat"], "another device's telling waits for this one's answer");
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Set(Ok(at(&["chat", "games"], 3)))));
        assert_eq!(folded(&window, owls), ["chat", "games"], "the answer holds it all");

        tell(&mut window, &clock, owls, fold("chat"));
        let refused = ViewMessage::Set(Err(refused(ErrorCode::InvalidRequest)));
        tell(&mut window, &clock, owls, crate::place::Message::View(refused));
        assert_eq!(folded(&window, owls), ["games"], "shown as sent until the server's view is read");
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Read(Ok(at(&["chat", "games"], 3)))));
        assert_eq!(folded(&window, owls), ["chat", "games"], "the refused change is put back by the view read again");
    }

    #[test]
    fn collapse_all_folds_every_category_in_one_change_and_expand_all_opens_them() {
        let clock = Clock(std::time::Instant::now());
        let (mut window, owls) = serving(&clock, &[wire::Feature::ChannelListView]);
        tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category("games"))),
        );
        let todo = tell(&mut window, &clock, owls, crate::place::Message::Lobby(crate::place::LobbyMessage::FoldAll));
        assert!(matches!(&todo[..], [crate::Ask::At(_, ask)] if sends(ask, set(&["chat"], &[], None))), "{todo:?}");
        assert!(window.place(owls).expect("place").all_folded());
        let todo = tell(&mut window, &clock, owls, crate::place::Message::Lobby(crate::place::LobbyMessage::FoldAll));
        assert!(
            matches!(&todo[..], [crate::Ask::At(_, ask)] if sends(ask, set(&[], &["chat", "games"], None))),
            "{todo:?}"
        );
        assert!(folded(&window, owls).is_empty());
    }

    #[test]
    fn a_refused_change_is_said_and_the_view_read_again() {
        let clock = Clock(std::time::Instant::now());
        let (mut window, owls) = serving(&clock, &[wire::Feature::ChannelListView]);
        tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category("chat"))),
        );
        let todo = tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::View(ViewMessage::Set(Err(refused(ErrorCode::InvalidRequest)))),
        );
        assert!(
            todo.iter().any(|ask| matches!(ask, crate::Ask::At(_, ask) if sends(ask, wire::GetChannelListView {}))),
            "{todo:?}"
        );
        tell(&mut window, &clock, owls, crate::place::Message::View(ViewMessage::Read(Ok(view(&[], false)))));
        assert!(folded(&window, owls).is_empty(), "put back as the server keeps it");
    }

    #[test]
    fn a_server_that_offers_no_view_is_never_asked_and_its_folds_stand_for_the_run() {
        let clock = Clock(std::time::Instant::now());
        let (mut window, owls) = serving(&clock, &[]);
        let todo = tell(
            &mut window,
            &clock,
            owls,
            crate::place::Message::Lobby(crate::place::LobbyMessage::Fold(category("chat"))),
        );
        assert!(todo.is_empty(), "{todo:?}");
        assert_eq!(folded(&window, owls), ["chat"]);
        assert!(!window.place(owls).expect("place").keeps_view());
        let todo =
            tell(&mut window, &clock, owls, crate::place::Message::Lobby(crate::place::LobbyMessage::HideMuted(true)));
        assert!(todo.is_empty() && !window.place(owls).expect("place").hides_muted(), "{todo:?}");
    }
}
