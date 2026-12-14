//! A row's height guessed from its shape: a least-squares fit of the rows measured, a height for each kind of row,
//! one for each line of words and one for each part, with the width a line holds the one that fits them best.

use crate::shape::{FEATURES, Shape, WIDTHS};

/// How many measured rows the first guess weighs as: a twentieth of one, so nothing measured guesses it and keeps
/// the sums solvable, while a kind of row or a part is learnt from its first measure.
// Measured on the drawn channels of the heights tests: weighed as one row, a screen moved the total up to 3.2 %.
const PRIOR_ROWS: f64 = 0.05;

/// The running sums of the rows measured, their words wrapped at one width.
#[derive(Clone, Debug)]
struct Sums {
    xx: [[f64; FEATURES]; FEATURES],
    xy: [f64; FEATURES],
    yy: f64,
}

/// What the rows measured say of the height of a row of each shape.
#[derive(Clone, Debug)]
pub(crate) struct Fit {
    sums: Vec<Sums>,
    prior: [f64; FEATURES],
    weights: [f64; FEATURES],
    width: usize,
}

impl Fit {
    /// Nothing measured: every row guessed `first_guess` tall.
    pub(crate) fn new(first_guess: f32) -> Fit {
        let mut prior = [0.0; FEATURES];
        for (feature, weight) in prior.iter_mut().enumerate() {
            if Shape::is_kind(feature) {
                *weight = f64::from(first_guess);
            }
        }
        let empty = Sums { xx: [[0.0; FEATURES]; FEATURES], xy: [0.0; FEATURES], yy: 0.0 };
        Fit { sums: vec![empty; WIDTHS], prior, weights: prior, width: 0 }
    }

    /// Counts a row of `shape` measured `height` tall, or with `counted` false, takes one back; [`Fit::settle`] then
    /// moves the guesses.
    pub(crate) fn count(&mut self, shape: &Shape, height: f32, counted: bool) {
        let (sign, height) = (if counted { 1.0 } else { -1.0 }, f64::from(height));
        for (at, sums) in self.sums.iter_mut().enumerate() {
            let features = shape.features(at);
            for (row, x) in sums.xx.iter_mut().zip(features) {
                for (cell, y) in row.iter_mut().zip(features) {
                    *cell += sign * x * y;
                }
            }
            for (cell, x) in sums.xy.iter_mut().zip(features) {
                *cell += sign * x * height;
            }
            sums.yy += sign * height * height;
        }
    }

    /// Fits the rows counted at each width, and keeps the width whose fit leaves the least error; of equals, the
    /// narrowest, so long words are not guessed shorter than any measured.
    pub(crate) fn settle(&mut self) {
        let mut best: Option<(f64, usize, [f64; FEATURES])> = None;
        for (at, sums) in self.sums.iter().enumerate() {
            let mut a = sums.xx;
            let mut b = sums.xy;
            for (feature, prior) in self.prior.iter().enumerate() {
                a[feature][feature] += PRIOR_ROWS;
                b[feature] += PRIOR_ROWS * prior;
            }
            let Some(weights) = solve(a, b) else { continue };
            let fitted: f64 = (0..FEATURES)
                .map(|i| {
                    weights[i] * ((0..FEATURES).map(|j| sums.xx[i][j] * weights[j]).sum::<f64>() - 2.0 * sums.xy[i])
                })
                .sum();
            let error = sums.yy + fitted;
            if best.is_none_or(|(least, _, _)| error < least) {
                best = Some((error, at, weights));
            }
        }
        if let Some((_, width, weights)) = best {
            (self.width, self.weights) = (width, weights);
        }
    }

    /// The height of a row of `shape` not yet measured: at least a pixel.
    pub(crate) fn guess(&self, shape: &Shape) -> f32 {
        let height: f64 = shape.features(self.width).iter().zip(self.weights).map(|(x, weight)| x * weight).sum();
        #[expect(clippy::cast_possible_truncation, reason = "a row's height is far within an f32")]
        let height = height as f32;
        height.max(1.0)
    }
}

/// The `x` of `a x = b` for `a` symmetric and positive definite, by Cholesky's factoring; none where it is not.
fn solve(mut a: [[f64; FEATURES]; FEATURES], mut b: [f64; FEATURES]) -> Option<[f64; FEATURES]> {
    for j in 0..FEATURES {
        let pivot = a[j][j] - (0..j).map(|k| a[j][k] * a[j][k]).sum::<f64>();
        if pivot <= f64::EPSILON {
            return None;
        }
        a[j][j] = pivot.sqrt();
        for i in j + 1..FEATURES {
            a[i][j] = (a[i][j] - (0..j).map(|k| a[i][k] * a[j][k]).sum::<f64>()) / a[j][j];
        }
    }
    for i in 0..FEATURES {
        b[i] = (b[i] - (0..i).map(|k| a[i][k] * b[k]).sum::<f64>()) / a[i][i];
    }
    for i in (0..FEATURES).rev() {
        b[i] = (b[i] - (i + 1..FEATURES).map(|k| a[k][i] * b[k]).sum::<f64>()) / a[i][i];
    }
    Some(b)
}
