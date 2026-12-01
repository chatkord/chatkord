//! Which rows of a long list to build: those in and around the viewport, between blank spaces for the rest. A row's
//! height is known only once laid out, so until then it is guessed from its shape by what the rows measured so far
//! say of theirs, and a row no shape was told of at their average. Heights are kept by row, so a page read above moves
//! nothing measured.

use std::collections::HashMap;

use crate::fit::Fit;
use crate::rows::RowKey;
use crate::shape::Shape;

/// What to build for a scroll position: the rows `first..end`, and the `before` and `after` pixels round them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Window {
    /// The first row built.
    pub first: usize,
    /// One past the last row built.
    pub end: usize,
    /// The height of the rows above, drawn as one space.
    pub before: f32,
    /// The height of the rows below, drawn as one space.
    pub after: f32,
}

/// Where a list is scrolled, kept by a row so what the reader sees stays put while rows are measured, read or let go
/// elsewhere: at the newest end, or with the viewport's bottom `offset` pixels below the top of `row`.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Scroll {
    /// At the newest end, following what arrives.
    #[default]
    Newest,
    /// The viewport's bottom at the foot of a row, all of it shown whatever height it is measured at.
    Foot(RowKey),
    /// The viewport's bottom inside or at the bottom of a row.
    At {
        /// The row.
        row: RowKey,
        /// Pixels from the row's top down to the viewport's bottom, so a row that grows, wrapped narrower, keeps
        /// what was read of it in place.
        offset: f32,
    },
}

/// A row's measured height, and the shape it was measured at, by which it is counted in the fit.
#[derive(Clone, Copy, Debug)]
struct Measure {
    height: f32,
    shape: Option<Shape>,
}

/// The measured heights of a list's rows, and the guess for the rest.
#[derive(Clone, Debug)]
pub struct Heights {
    measured: HashMap<RowKey, Measure>,
    shapes: HashMap<RowKey, Shape>,
    fit: Fit,
    sum: f32,
    first_guess: f32,
}

impl Heights {
    /// No row measured; until one is, each is guessed `first_guess` tall.
    pub fn new(first_guess: f32) -> Heights {
        Heights { measured: HashMap::new(), shapes: HashMap::new(), fit: Fit::new(first_guess), sum: 0.0, first_guess }
    }

    /// The height of a row no shape was told of: the average measured.
    fn unshaped(&self) -> f32 {
        if self.measured.is_empty() {
            self.first_guess
        } else {
            let count = self.measured.len() as f32;
            self.sum / count
        }
    }

    /// The height of `row`: measured, or guessed.
    pub fn height(&self, row: &RowKey) -> f32 {
        match (self.measured.get(row), self.shapes.get(row)) {
            (Some(measure), _) => measure.height,
            (None, Some(shape)) => self.fit.guess(shape),
            (None, None) => self.unshaped(),
        }
    }

    /// The shapes of the list's rows now, each a row's guess until it is measured; a row's measure keeps the shape it
    /// was measured at.
    pub fn shaped(&mut self, shapes: Vec<(RowKey, Shape)>) {
        self.shapes = shapes.into_iter().collect();
    }

    /// Remembers a measure; answers whether it moved the row by a pixel or more, a change that shows.
    pub fn measured(&mut self, row: RowKey, height: f32) -> bool {
        let before = self.height(&row);
        let shape = self.shapes.get(&row).copied();
        let replaced = self.measured.insert(row, Measure { height, shape });
        if let Some(old) = replaced {
            self.sum -= old.height;
            if let Some(shape) = old.shape {
                self.fit.count(&shape, old.height, false);
            }
        }
        self.sum += height;
        if let Some(shape) = shape {
            self.fit.count(&shape, height, true);
        }
        if shape.is_some() || replaced.is_some_and(|old| old.shape.is_some()) {
            self.fit.settle();
        }
        (height - before).abs() >= 1.0
    }

    /// Forgets every row not in `kept`, so a list let go of its far end holds no heights for it.
    pub fn retain(&mut self, kept: &[RowKey]) {
        let kept: std::collections::HashSet<&RowKey> = kept.iter().collect();
        let mut gone = false;
        self.measured.retain(|row, measure| {
            let keep = kept.contains(row);
            if !keep && let Some(shape) = measure.shape {
                self.fit.count(&shape, measure.height, false);
                gone = true;
            }
            keep
        });
        if gone {
            self.fit.settle();
        }
        self.sum = self.measured.values().map(|measure| measure.height).sum();
    }

    /// The whole height of `rows`.
    pub fn total(&self, rows: &[RowKey]) -> f32 {
        rows.iter().map(|row| self.height(row)).sum()
    }

    /// Where the list is scrolled when the viewport's bottom is `from_end` pixels above the end of `rows`: within half
    /// a pixel of it is the newest end.
    pub fn scroll(&self, rows: &[RowKey], from_end: f32) -> Scroll {
        if from_end < 0.5 {
            return Scroll::Newest;
        }
        let mut below = 0.0;
        for row in rows.iter().rev() {
            let height = self.height(row);
            if below + height > from_end {
                return Scroll::At { row: row.clone(), offset: below + height - from_end };
            }
            below += height;
        }
        match rows.first() {
            Some(top) => Scroll::At { row: top.clone(), offset: 0.0 },
            None => Scroll::Newest,
        }
    }

    /// How far above the end of `rows` the viewport's bottom is when the list is scrolled to `at`; none when its row
    /// is not among them.
    pub fn distance(&self, rows: &[RowKey], at: &Scroll) -> Option<f32> {
        match at {
            Scroll::Newest => Some(0.0),
            Scroll::Foot(row) => {
                let held = rows.iter().position(|each| each == row)?;
                Some(rows.get(held + 1..).map_or(0.0, |below| self.total(below)))
            }
            Scroll::At { row, offset } => {
                let held = rows.iter().position(|each| each == row)?;
                let below = rows.get(held + 1..).map_or(0.0, |below| self.total(below));
                Some((self.height(row) - offset).max(0.0) + below)
            }
        }
    }

    /// The rows to build of `rows` for a viewport `height` tall whose bottom is `from_end` above the list's end,
    /// `overscan` pixels more each side.
    pub fn window(&self, rows: &[RowKey], from_end: f32, height: f32, overscan: f32) -> Window {
        let offset = (self.total(rows) - height - from_end).max(0.0);
        let (from, to) = ((offset - overscan).max(0.0), offset + height + overscan);
        let (mut top, mut first) = (0.0, 0);
        while let Some(row) = rows.get(first)
            && top + self.height(row) <= from
        {
            top += self.height(row);
            first += 1;
        }
        let (mut bottom, mut end) = (top, first);
        while let Some(row) = rows.get(end)
            && bottom < to
        {
            bottom += self.height(row);
            end += 1;
        }
        let after = rows.get(end..).map_or(0.0, |rest| rest.iter().map(|row| self.height(row)).sum());
        Window { first, end, before: top, after }
    }

    /// [`Heights::window`], widened to build every row of `kept` too: rows holding a selection keep their widgets, so
    /// the selection outlives a scroll that takes them out of view.
    pub fn window_keeping(
        &self,
        rows: &[RowKey],
        from_end: f32,
        height: f32,
        overscan: f32,
        kept: &[RowKey],
    ) -> Window {
        self.widened(rows, self.window(rows, from_end, height, overscan), kept)
    }

    /// [`Heights::window_keeping`], which leaves `stood`, the rows built until now, built while they reach `margin`
    /// pixels past the view each side and reach no further than a view moving inside them leaves them: a view moving inside them builds nothing,
    /// and a row at their edge is not built and let go by turns.
    #[expect(clippy::too_many_arguments, reason = "where the view is, how far round it to build, and what stands")]
    pub fn window_standing(
        &self,
        rows: &[RowKey],
        from_end: f32,
        height: f32,
        overscan: f32,
        margin: f32,
        stood: Option<std::ops::Range<usize>>,
        kept: &[RowKey],
    ) -> Window {
        let stands = stood.filter(|stood| stood.start < stood.end && stood.end <= rows.len()).and_then(|stood| {
            let window = self.spanning(rows, stood.start, stood.end);
            let top = (self.total(rows) - height - from_end).max(0.0);
            let reaches = (window.first == 0 || window.before <= top - margin)
                && (window.end == rows.len() || window.after <= from_end - margin);
            let edge = |at: usize| rows.get(at).map_or(0.0, |row| self.height(row));
            // As far as rows built `overscan` round a view reach once it has moved until `margin` is left.
            let far = 2.0 * overscan - margin;
            let tight = window.before + edge(window.first) >= top - far
                && window.after + edge(window.end - 1) >= from_end - far;
            (reaches && tight).then_some(window)
        });
        self.widened(rows, stands.unwrap_or_else(|| self.window(rows, from_end, height, overscan)), kept)
    }

    /// The window of the rows `first..end` and the room the rest take.
    fn spanning(&self, rows: &[RowKey], first: usize, end: usize) -> Window {
        let sum = |range: &[RowKey]| range.iter().map(|row| self.height(row)).sum();
        Window { first, end, before: rows.get(..first).map_or(0.0, sum), after: rows.get(end..).map_or(0.0, sum) }
    }

    /// `window` reaching every row of `kept` too.
    fn widened(&self, rows: &[RowKey], window: Window, kept: &[RowKey]) -> Window {
        let held = rows.iter().enumerate().filter(|(_, row)| kept.contains(row)).map(|(at, _)| at);
        let (Some(low), Some(high)) = (held.clone().min(), held.max()) else { return window };
        self.spanning(rows, window.first.min(low), window.end.max(high + 1))
    }
}

#[cfg(test)]
mod laid_out;

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows measured by when a channel of [`laid_out::channel`] has had a row of each part measured.
    const LEARNT: usize = 150;

    /// The channels of [`laid_out::channel`] drawn.
    const SEEDS: u64 = 8;
    fn keys(count: usize) -> Vec<RowKey> {
        (1..=count as u64).map(RowKey::Message).collect()
    }

    #[test]
    fn a_scroll_and_its_distance_from_the_end_are_one_position() {
        let rows = keys(100);
        let mut heights = Heights::new(50.0);
        for row in &rows {
            heights.measured(row.clone(), 50.0);
        }
        heights.measured(RowKey::Message(98), 120.0);
        assert_eq!(heights.scroll(&rows, 0.0), Scroll::Newest);
        for from_end in [10.0, 49.0, 50.0, 170.0, 171.0, 1_234.5] {
            let at = heights.scroll(&rows, from_end);
            assert_eq!(heights.distance(&rows, &at), Some(from_end), "{from_end}: {at:?}");
        }
        let at = heights.scroll(&rows, 300.0);
        heights.measured(RowKey::Message(99), 90.0);
        let moved = heights.distance(&rows, &at).expect("held");
        assert_eq!(moved, 340.0, "a row measured below moves the distance, never the row in view");
        let Scroll::At { row, .. } = &at else { panic!("scrolled up: {at:?}") };
        heights.measured(row.clone(), heights.height(row) + 30.0);
        let grown = heights.distance(&rows, &at).expect("held");
        assert_eq!(grown, 370.0, "the row in view grown, as wrapped by a narrower window, keeps its top where it was");
        assert_eq!(heights.distance(&rows[..50], &at), None, "a row not held");
    }

    #[test]
    fn a_list_resting_on_a_row_shows_all_of_it_whatever_its_height() {
        let rows = keys(10);
        let mut heights = Heights::new(50.0);
        for row in &rows {
            heights.measured(row.clone(), 50.0);
        }
        let at = Scroll::Foot(rows[4].clone());
        assert_eq!(heights.distance(&rows, &at), Some(250.0), "five rows below it");
        heights.measured(rows[4].clone(), 400.0);
        assert_eq!(heights.distance(&rows, &at), Some(250.0), "its foot is still the view's bottom once measured");
    }

    #[test]
    fn what_is_built_covers_the_viewport_and_the_spaces_make_up_the_rest() {
        let (rows, heights) = (keys(1_000), Heights::new(50.0));
        for from_end in [0.0, 137.0, 24_000.0, 49_000.0] {
            let w = heights.window(&rows, from_end, 600.0, 200.0);
            let built: f32 = rows[w.first..w.end].iter().map(|row| heights.height(row)).sum();
            assert!((w.before + built + w.after - heights.total(&rows)).abs() < 0.01, "the whole list at {from_end}");
            let top = (heights.total(&rows) - 600.0 - from_end).max(0.0);
            assert!(w.before <= top && w.before + built >= (top + 600.0).min(heights.total(&rows)), "{from_end}");
            assert!(w.end - w.first < 40, "a window of a thousand rows built {} of them", w.end - w.first);
        }
    }

    #[test]
    fn a_page_read_above_moves_nothing_at_the_bottom() {
        let mut heights = Heights::new(50.0);
        let rows = keys(200);
        for row in &rows[150..] {
            heights.measured(row.clone(), 80.0);
        }
        let shown = heights.window(&rows[100..], 0.0, 600.0, 0.0);
        let after_page = heights.window(&rows, 0.0, 600.0, 0.0);
        assert_eq!(after_page.end - after_page.first, shown.end - shown.first);
        assert_eq!(rows[100 + shown.first], rows[after_page.first], "the same rows are at the bottom");
    }

    #[test]
    fn a_measure_replaces_the_guess_and_moves_the_guess_for_the_rest() {
        let mut heights = Heights::new(50.0);
        let rows = keys(10);
        assert!((heights.total(&rows) - 500.0).abs() < 0.01);
        assert!(heights.measured(rows[0].clone(), 90.0), "far from the guess: a change");
        assert!((heights.height(&rows[1]) - 90.0).abs() < 0.01, "the rest guessed at the average measured");
        assert!(!heights.measured(rows[0].clone(), 90.4), "less than a pixel is not worth a redraw");
        heights.measured(rows[1].clone(), 30.0);
        assert!((heights.height(&rows[2]) - 60.2).abs() < 0.01);
        heights.retain(&rows[1..2]);
        assert!((heights.height(&rows[2]) - 30.0).abs() < 0.01, "a let-go row's height leaves the average");
    }

    #[test]
    fn rows_holding_a_selection_are_built_wherever_the_viewport_is() {
        let (rows, heights) = (keys(1_000), Heights::new(50.0));
        let near_end = heights.window(&rows, 0.0, 600.0, 0.0);
        let kept = [rows[10].clone(), rows[12].clone()];
        let window = heights.window_keeping(&rows, 0.0, 600.0, 0.0, &kept);
        assert_eq!((window.first, window.end), (10, near_end.end), "from the first held row to the viewport");
        let built: f32 = rows[window.first..window.end].iter().map(|row| heights.height(row)).sum();
        assert!((window.before + built + window.after - heights.total(&rows)).abs() < 0.01);
        assert_eq!(heights.window_keeping(&rows, 0.0, 600.0, 0.0, &[]), near_end, "nothing held: the plain window");
    }

    #[test]
    fn the_end_of_the_list_and_an_empty_one_are_windows() {
        let (rows, heights) = (keys(100), Heights::new(40.0));
        let w = heights.window(&rows, 0.0, 600.0, 100.0);
        assert_eq!(w.end, 100);
        assert!(w.after.abs() < 0.01);
        assert_eq!(heights.window(&[], 0.0, 600.0, 100.0), Window { first: 0, end: 0, before: 0.0, after: 0.0 });
        assert_eq!(heights.window(&rows, 1.0e9, 600.0, 0.0).first, 0, "scrolled past the top: the top");
    }

    /// `laid`'s rows measured as a list opened at its end and scrolled up through it lays them out, its shapes told or
    /// not: the rows of the first 3,000 pixels, a tall view's, then `screen` rows at a time. How far each screen moved
    /// the list's total, as a share of the whole, with how many rows were measured by then.
    fn scrolled_through(laid: &laid_out::Laid, shaped: bool, screen: usize) -> Vec<(usize, f32)> {
        let mut heights = Heights::new(44.0);
        if shaped {
            heights.shaped(laid.shapes.clone());
        }
        let whole: f32 = laid.heights.iter().sum();
        let mut newest_first = (0..laid.keys.len()).rev().peekable();
        let mut opened = 0.0;
        while let Some(at) = newest_first.next_if(|_| opened < 3_000.0) {
            heights.measured(laid.keys[at].clone(), laid.heights[at]);
            opened += laid.heights[at];
        }
        let mut total = heights.total(&laid.keys);
        let rest: Vec<usize> = newest_first.collect();
        let moves = rest
            .chunks(screen)
            .map(|page| {
                for &at in page {
                    heights.measured(laid.keys[at].clone(), laid.heights[at]);
                }
                let now = heights.total(&laid.keys);
                let moved = (now - total).abs() / whole;
                total = now;
                (laid.keys.len() - page[page.len() - 1], moved)
            })
            .collect();
        assert!((total - whole).abs() < 0.5, "measured whole, the total is the layout's");
        moves
    }

    /// A list's total moves as rows are measured while a guess is wrong: by shape, mostly until a row carrying each
    /// part has been measured, and then far less than by the average, which a tall row moves at any time.
    #[test]
    fn a_guess_from_a_rows_shape_holds_the_total_steady_as_rows_are_measured() {
        let (mut worst, mut worst_averaged, mut mean, mut mean_averaged) = (0.0_f32, 0.0_f32, 0.0, 0.0);
        let later = |moves: Vec<(usize, f32)>| {
            let later: Vec<f32> =
                moves.into_iter().filter(|(measured, _)| *measured > LEARNT).map(|(_, moved)| moved).collect();
            (later.iter().copied().fold(0.0, f32::max), later.iter().sum::<f32>() / later.len() as f32)
        };
        for seed in 1..=SEEDS {
            let laid = laid_out::channel(1_000, seed);
            let (most, average) = later(scrolled_through(&laid, true, 12));
            let (most_averaged, average_averaged) = later(scrolled_through(&laid, false, 12));
            (worst, worst_averaged) = (worst.max(most), worst_averaged.max(most_averaged));
            (mean, mean_averaged) = (mean + average / SEEDS as f32, mean_averaged + average_averaged / SEEDS as f32);
        }
        println!(
            "past {LEARNT} rows a screen moves the total by shape {mean:.5} on average, {worst:.5} at most; by the average {mean_averaged:.5}, {worst_averaged:.5}"
        );
        assert!(worst < 0.025, "a screen measured moved the whole list's height by {worst}");
        assert!(
            worst < worst_averaged && mean * 8.0 < mean_averaged,
            "by shape {mean} {worst}, by the average {mean_averaged} {worst_averaged}"
        );
    }

    /// One-line messages and, one in eight, a message of 29 lines: once the first screen is measured, the rest is
    /// guessed whole.
    #[test]
    fn a_channel_of_one_and_many_lines_is_guessed_whole_from_its_first_screen() {
        let laid = laid_out::lines(1_000);
        let most =
            |shaped: bool| scrolled_through(&laid, shaped, 12).into_iter().map(|(_, moved)| moved).fold(0.0, f32::max);
        let (by_shape, by_average) = (most(true), most(false));
        println!("a screen moves the total by shape {by_shape:.5} at most, by the average {by_average:.5}");
        assert!(by_shape < 0.001 && by_shape * 100.0 < by_average, "by shape {by_shape}, by the average {by_average}");
    }

    /// A row of a shape that three rows or more measured alike, which decides its height, is guessed at it.
    #[test]
    fn an_unmeasured_row_is_guessed_near_what_rows_of_its_shape_measured() {
        let laid = laid_out::channel(1_000, 11);
        let mut heights = Heights::new(44.0);
        heights.shaped(laid.shapes.clone());
        let half = laid.keys.len() / 2;
        for at in half..laid.keys.len() {
            heights.measured(laid.keys[at].clone(), laid.heights[at]);
        }
        let (mut compared, mut worst) = (0, 0.0_f32);
        for at in 0..half {
            let twins: Vec<f32> = (half..laid.keys.len())
                .filter(|&other| laid.shapes[other].1 == laid.shapes[at].1)
                .map(|other| laid.heights[other])
                .collect();
            let alike = |first: &&f32| twins.len() >= 3 && twins.iter().all(|twin| (twin - **first).abs() < 0.5);
            let Some(&first) = twins.first().filter(alike) else {
                continue;
            };
            worst = worst.max((heights.height(&laid.keys[at]) - first).abs());
            compared += 1;
        }
        let off: f32 = (0..half).map(|at| (heights.height(&laid.keys[at]) - laid.heights[at]).abs()).sum();
        println!(
            "{compared} rows of a shape measured alike, guessed {worst:.2} px off at most; every row {:.2} px on average",
            off / half as f32
        );
        assert!(compared > 100, "{compared}");
        assert!(worst < 4.0, "a row guessed {worst} px from what its shape measured");
    }

    #[test]
    fn measuring_a_tall_row_leaves_a_short_rows_guess() {
        let laid = laid_out::channel(400, 3);
        let tallest = (0..laid.keys.len()).max_by(|&a, &b| laid.heights[a].total_cmp(&laid.heights[b])).expect("rows");
        let messages = (0..laid.keys.len()).filter(|&at| matches!(laid.keys[at], RowKey::Message(_)));
        let shortest = messages.min_by(|&a, &b| laid.heights[a].total_cmp(&laid.heights[b])).expect("a message");
        assert!(laid.heights[tallest] > 200.0, "tall: {}", laid.heights[tallest]);
        let moved = |shaped: bool| {
            let mut heights = Heights::new(44.0);
            if shaped {
                heights.shaped(laid.shapes.clone());
            }
            for at in (0..laid.keys.len()).rev().take(100).filter(|&at| at != tallest && at != shortest) {
                heights.measured(laid.keys[at].clone(), laid.heights[at]);
            }
            let short = heights.height(&laid.keys[shortest]);
            heights.measured(laid.keys[tallest].clone(), laid.heights[tallest]);
            (heights.height(&laid.keys[shortest]) - short).abs()
        };
        let (by_shape, by_average) = (moved(true), moved(false));
        assert!(by_shape < 0.5, "a {} px row measured moved a short row's guess {by_shape}", laid.heights[tallest]);
        assert!(by_average > 1.0, "the average moves it {by_average}");
    }

    #[test]
    fn with_nothing_measured_a_shaped_row_is_the_first_guess() {
        let laid = laid_out::channel(50, 5);
        let mut heights = Heights::new(44.0);
        heights.shaped(laid.shapes.clone());
        assert!(laid.keys.iter().all(|row| (heights.height(row) - 44.0).abs() < 0.01));
    }
}
