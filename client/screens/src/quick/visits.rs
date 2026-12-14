//! Where the person goes: how often and how lately each channel, conversation and server was opened, which ranks what
//! the quick switcher lists. Kept for the run, newest first.

use super::Subject;

/// How many visits are kept.
const KEPT: usize = 200;
/// How much less each older visit weighs than the one after it.
const FADE: f32 = 0.95;
/// How many visits make a place one the person goes to often.
const OFTEN: usize = 3;

/// The visits of a run, newest first.
#[derive(Clone, Debug, Default)]
pub struct Visits {
    log: Vec<Subject>,
}

impl Visits {
    /// `subject` opened now.
    pub fn visit(&mut self, subject: Subject) {
        self.log.insert(0, subject);
        self.log.truncate(KEPT);
    }

    /// What was visited, each once, newest first.
    pub fn newest(&self) -> Vec<&Subject> {
        let mut seen: Vec<&Subject> = Vec::new();
        for subject in &self.log {
            if !seen.contains(&subject) {
                seen.push(subject);
            }
        }
        seen
    }

    /// The share of all the visits' weight that `subject` holds, 0 for one never visited, never past 1.
    pub fn share(&self, subject: &Subject) -> f32 {
        let weigh =
            |(at, held): (usize, &Subject)| (held == subject).then(|| FADE.powi(i32::try_from(at).unwrap_or(0)));
        let total: f32 = (0..self.log.len()).map(|at| FADE.powi(i32::try_from(at).unwrap_or(0))).sum();
        if total == 0.0 {
            return 0.0;
        }
        (self.log.iter().enumerate().filter_map(weigh).sum::<f32>() / total).min(1.0)
    }

    /// Whether `subject` was opened often.
    pub fn often(&self, subject: &Subject) -> bool {
        self.log.iter().filter(|held| *held == subject).count() >= OFTEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::place::PlaceId;

    fn at(n: u64) -> Subject {
        Subject::Server(PlaceId(n))
    }

    #[test]
    fn the_newest_visit_comes_first_and_each_place_once() {
        let mut visits = Visits::default();
        for n in [1, 2, 1, 3] {
            visits.visit(at(n));
        }
        assert_eq!(visits.newest(), [&at(3), &at(1), &at(2)]);
    }

    #[test]
    fn a_place_visited_more_and_later_holds_a_larger_share() {
        let mut visits = Visits::default();
        for n in [1, 1, 2, 1, 1] {
            visits.visit(at(n));
        }
        assert!(visits.share(&at(1)) > visits.share(&at(2)));
        assert_eq!(visits.share(&at(9)), 0.0);
        assert!(visits.share(&at(1)) <= 1.0);
        assert!(visits.often(&at(1)) && !visits.often(&at(2)));
    }

    #[test]
    fn no_visit_leaves_no_share() {
        assert_eq!(Visits::default().share(&at(1)), 0.0);
    }
}
