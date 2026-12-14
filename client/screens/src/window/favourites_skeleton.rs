//! The loading skeleton the empty Favourites list shows beside its welcome: four categories of 3, 5, 4 and 6
//! bars, whose widths are drawn once from a fixed seed so the list never changes between draws.

/// How many bars each category of the skeleton has.
const CATEGORY_BARS: [usize; 4] = [3, 5, 4, 6];
/// A heading's label bar is this share of the row's width at least, and this much more at most.
const HEADING_SHARE: (f32, f32) = (0.28, 0.24);
/// A row's label bar, likewise.
const ROW_SHARE: (f32, f32) = (0.34, 0.40);
/// What the widths are drawn from.
const SEED: u32 = 0x9e37_79b9;

/// One category of the skeleton.
#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonCategory {
    /// The heading's label bar, as a share of the list's width.
    pub heading: f32,
    /// Each row's label bar, as a share of the list's width.
    pub rows: Vec<f32>,
}

/// The skeleton's categories, in order.
pub fn favourites_skeleton() -> Vec<SkeletonCategory> {
    let mut state = SEED;
    let mut draw = |(least, range): (f32, f32)| {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        // 24 bits of the draw are exact in an f32.
        least + range * ((state >> 8) as f32 / (1u32 << 24) as f32)
    };
    CATEGORY_BARS
        .iter()
        .map(|&bars| SkeletonCategory {
            heading: draw(HEADING_SHARE),
            rows: (0..bars).map(|_| draw(ROW_SHARE)).collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_skeleton_is_four_categories_of_three_five_four_and_six_bars_always_the_same() {
        let skeleton = favourites_skeleton();
        assert_eq!(skeleton.iter().map(|category| category.rows.len()).collect::<Vec<_>>(), [3, 5, 4, 6]);
        assert_eq!(skeleton, favourites_skeleton());
        assert!(skeleton.iter().all(|category| (0.28..=0.52).contains(&category.heading)));
        assert!(skeleton.iter().flat_map(|category| &category.rows).all(|share| (0.34..=0.74).contains(share)));
    }
}
