//! The order the quick switcher lists a typed query's matches in: by how well the name fits, by how often and lately it
//! was opened, and among equal fits what is unread or mentions the account first.

use super::matching::{fit, fold, left_over};
use super::{EACH, MOST, Mode, Subject, Visits};

/// What a candidate is, which sets how its name is scored and how many of its kind a mixed search lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A member with no conversation.
    Person,
    /// A conversation.
    Conversation,
    /// A text channel.
    Text,
    /// A voice channel.
    Voice,
    /// A server, or Home.
    Server,
    /// A settings page.
    Page,
    /// The Favourites place.
    Favourites,
}

impl Kind {
    /// The group a mixed search caps at five: people and conversations are one.
    fn group(self) -> usize {
        match self {
            Kind::Person | Kind::Conversation => 0,
            Kind::Text | Kind::Voice => 1,
            Kind::Server => 2,
            Kind::Page | Kind::Favourites => 3,
        }
    }
}

/// Something the switcher may list: what it opens and the names it is searched by.
#[derive(Clone, Debug)]
pub(crate) struct Candidate<'a> {
    /// What it opens.
    pub subject: Subject,
    /// What it is.
    pub kind: Kind,
    /// The names it is searched by: the best of them counts.
    pub names: Vec<&'a str>,
    /// The names of what holds it, a channel's server and category, which words left over from its own may fit.
    pub around: Vec<&'a str>,
    /// Something in it is unread.
    pub unread: bool,
    /// Something in it mentions this account.
    pub mentioned: bool,
}

/// The lift among equal fits: a mention beats an unread, and neither beats a worse fit.
const MENTIONED: f32 = 0.5;
/// See [`MENTIONED`].
const UNREAD: f32 = 0.25;
/// A conversation open with a person ranks above the person alone.
const CONVERSING: f32 = 0.1;
/// What words left over fit in the places around a channel count for, at most.
const AROUND_MOST: f32 = 6.0;
/// What a channel opened often gains, up to a start's score.
const OFTEN_GAIN: f32 = 3.0;

impl Candidate<'_> {
    /// How well it fits `query`, none when it does not; `voice_lowered` is a search not for voice channels.
    fn score(&self, query: &str, voice_lowered: bool, visits: &Visits) -> Option<f32> {
        let share = visits.share(&self.subject);
        let named = match self.kind {
            Kind::Person | Kind::Conversation => {
                let best = self.names.iter().filter_map(|name| fit(query, name)).max()?;
                best.score_of_person() + if self.kind == Kind::Conversation { CONVERSING } else { 0.0 }
            }
            Kind::Text | Kind::Voice => {
                let mut score = self.channel_fit(query)?;
                if self.kind == Kind::Voice && voice_lowered {
                    score = (score - 1.0).max(0.5);
                }
                if visits.often(&self.subject) {
                    score = if score >= 7.0 { 10.0 } else { (score + OFTEN_GAIN).min(7.0) };
                }
                score
            }
            Kind::Server | Kind::Page | Kind::Favourites => {
                self.names.iter().filter_map(|name| fit(query, name)).max()?.score()
            }
        };
        let lift = if self.mentioned {
            MENTIONED
        } else if self.unread {
            UNREAD
        } else {
            0.0
        };
        Some(named * (1.0 + share) + lift)
    }

    /// A channel's fit: its name scored, and the words of a longer query its name does not hold fitted to the names
    /// around it at half weight.
    fn channel_fit(&self, query: &str) -> Option<f32> {
        let name = self.names.first()?;
        if let Some(fitted) = fit(query, name) {
            return Some(fitted.score());
        }
        let rest = left_over(query, name);
        let held = fold(query).split_whitespace().count() - rest.len();
        if rest.is_empty() || held == 0 {
            return None;
        }
        let beside = self.around.iter().filter_map(|around| fit(&rest.join(" "), around)).max()?;
        Some(fit(&held_words(query, name), name)?.score() + (beside.score() / 2.0).min(AROUND_MOST))
    }
}

/// The words of `query` that `name` holds, joined.
fn held_words(query: &str, name: &str) -> String {
    let left = left_over(query, name);
    fold(query).split_whitespace().filter(|word| !left.iter().any(|gone| gone == word)).collect::<Vec<_>>().join(" ")
}

/// The candidates `query` fits, best first, as `mode` lists them: a mixed search at most five of each kind, unless one
/// kind alone fits, then up to a hundred of it.
pub(crate) fn rank<'a, 'b>(
    query: &str,
    mode: Mode,
    candidates: &'b [Candidate<'a>],
    visits: &Visits,
) -> Vec<&'b Candidate<'a>> {
    let wanted = |kind: Kind| match mode {
        Mode::Everything => true,
        Mode::People | Mode::Everyone => matches!(kind, Kind::Person | Kind::Conversation),
        Mode::Text => kind == Kind::Text,
        Mode::Voice => kind == Kind::Voice,
        Mode::Servers => kind == Kind::Server,
    };
    let mut scored: Vec<(f32, String, &Candidate<'_>)> = candidates
        .iter()
        .filter(|candidate| wanted(candidate.kind))
        .filter_map(|candidate| {
            let score = candidate.score(query, mode != Mode::Voice, visits)?;
            Some((score, candidate.names.first().map(|name| fold(name)).unwrap_or_default(), candidate))
        })
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let groups =
        scored.iter().map(|(_, _, candidate)| candidate.kind.group()).collect::<std::collections::BTreeSet<_>>();
    let each = if mode == Mode::Everything && groups.len() > 1 { EACH } else { MOST };
    let mut taken = [0usize; 4];
    scored
        .into_iter()
        .filter(|(_, _, candidate)| {
            let count = &mut taken[candidate.kind.group()];
            *count += 1;
            *count <= each
        })
        .map(|(_, _, candidate)| candidate)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::PlaceId;

    fn channel(n: u64, name: &str, kind: Kind) -> Candidate<'_> {
        Candidate {
            subject: Subject::Channel(PlaceId(n), crate::harness::channel_id(name)),
            kind,
            names: vec![name],
            around: vec!["Night Owls", "Hangouts"],
            unread: false,
            mentioned: false,
        }
    }

    fn names<'a>(found: &[&Candidate<'a>]) -> Vec<&'a str> {
        found.iter().map(|candidate| candidate.names[0]).collect()
    }

    #[test]
    fn a_better_fit_ranks_above_a_worse_one_and_ties_go_by_name() {
        let pool =
            [channel(1, "my-general", Kind::Text), channel(2, "general", Kind::Text), channel(3, "gen-x", Kind::Text)];
        let found = rank("gen", Mode::Everything, &pool, &Visits::default());
        assert_eq!(names(&found), ["gen-x", "general", "my-general"]);
    }

    #[test]
    fn among_equal_fits_a_mention_lifts_above_an_unread_above_neither_but_never_above_a_better_fit() {
        let mut pool =
            [channel(1, "gen-a", Kind::Text), channel(2, "gen-b", Kind::Text), channel(3, "gen-c", Kind::Text)];
        pool[2].mentioned = true;
        pool[1].unread = true;
        assert_eq!(names(&rank("gen", Mode::Text, &pool, &Visits::default())), ["gen-c", "gen-b", "gen-a"]);
        let mut worse = [channel(1, "my-gen", Kind::Text), channel(2, "gen", Kind::Text)];
        worse[0].mentioned = true;
        assert_eq!(names(&rank("gen", Mode::Text, &worse, &Visits::default())), ["gen", "my-gen"]);
    }

    #[test]
    fn a_place_opened_often_ranks_above_one_never_opened() {
        let pool = [channel(1, "gen-a", Kind::Text), channel(2, "gen-b", Kind::Text)];
        let mut visits = Visits::default();
        for _ in 0..4 {
            visits.visit(pool[1].subject.clone());
        }
        assert_eq!(names(&rank("gen", Mode::Text, &pool, &visits)), ["gen-b", "gen-a"]);
    }

    #[test]
    fn words_left_over_fit_the_names_around_a_channel_at_half_weight() {
        let pool = [channel(1, "general", Kind::Text)];
        let found = rank("general owls", Mode::Everything, &pool, &Visits::default());
        assert_eq!(names(&found), ["general"]);
        assert!(rank("general zzz", Mode::Everything, &pool, &Visits::default()).is_empty());
    }

    #[test]
    fn a_voice_channel_ranks_a_point_below_a_text_one_unless_voice_is_what_is_asked_for() {
        let pool = [channel(1, "lounge", Kind::Voice), channel(2, "lounge", Kind::Text)];
        let kinds =
            |mode| rank("lounge", mode, &pool, &Visits::default()).iter().map(|found| found.kind).collect::<Vec<_>>();
        assert_eq!(kinds(Mode::Everything), [Kind::Text, Kind::Voice]);
        assert_eq!(kinds(Mode::Voice), [Kind::Voice], "only voice");
    }

    #[test]
    fn a_mixed_search_lists_five_of_each_kind_and_one_kind_alone_up_to_a_hundred() {
        let labels: Vec<String> = (0..8).map(|n| format!("gen-{n}")).collect();
        let many: Vec<Candidate<'_>> = (0..).zip(&labels).map(|(n, label)| channel(n, label, Kind::Text)).collect();
        assert_eq!(rank("gen", Mode::Everything, &many, &Visits::default()).len(), 8, "one kind alone");
        let mut mixed = many;
        mixed.push(Candidate {
            subject: Subject::Home,
            kind: Kind::Server,
            names: vec!["generous"],
            around: Vec::new(),
            unread: false,
            mentioned: false,
        });
        let found = rank("gen", Mode::Everything, &mixed, &Visits::default());
        assert_eq!(found.iter().filter(|candidate| candidate.kind == Kind::Text).count(), EACH);
        assert_eq!(found.len(), EACH + 1);
    }

    #[test]
    fn a_conversation_ranks_above_the_same_name_as_a_person_alone() {
        let who = |kind| Candidate {
            subject: Subject::Home,
            kind,
            names: vec!["Mira"],
            around: Vec::new(),
            unread: false,
            mentioned: false,
        };
        let pool = [who(Kind::Person), who(Kind::Conversation)];
        let found = rank("mir", Mode::People, &pool, &Visits::default());
        assert_eq!(
            found.iter().map(|candidate| candidate.kind).collect::<Vec<_>>(),
            [Kind::Conversation, Kind::Person]
        );
    }
}
