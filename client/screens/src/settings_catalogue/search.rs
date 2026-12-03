//! Fluxer's score for a search over the settings: how well a query's words fit one item.

/// The words of `query`: lower-cased, trimmed, split on runs of whitespace.
pub fn query_words(query: &str) -> Vec<String> {
    query.split_whitespace().map(str::to_lowercase).collect()
}

/// What one item is searched by, in the window's language.
#[derive(Clone, Debug)]
pub struct Searched<'a> {
    /// The item's name.
    pub label: &'a str,
    /// The words under it, if any.
    pub description: Option<&'a str>,
    /// The words it is also found by.
    pub keywords: Vec<&'a str>,
}

/// Fluxer's score: for each word, the label exact 100, by prefix 50, inside 25; each keyword exact 80, by prefix 40,
/// inside 20; 10 if the description holds it. A word scoring 0 makes the whole 0, else the sum over words.
pub fn score(item: &Searched<'_>, words: &[String]) -> u32 {
    let label = item.label.to_lowercase();
    let description = item.description.map(str::to_lowercase);
    let keywords: Vec<String> = item.keywords.iter().map(|each| each.to_lowercase()).collect();
    let mut total = 0;
    for word in words {
        let mut got = fit(&label, word, [100, 50, 25]);
        got += keywords.iter().map(|each| fit(each, word, [80, 40, 20])).sum::<u32>();
        if description.as_deref().is_some_and(|text| text.contains(word.as_str())) {
            got += 10;
        }
        if got == 0 {
            return 0;
        }
        total += got;
    }
    total
}

fn fit(text: &str, word: &str, [exact, prefix, inside]: [u32; 3]) -> u32 {
    if text == word {
        exact
    } else if text.starts_with(word) {
        prefix
    } else if text.contains(word) {
        inside
    } else {
        0
    }
}

/// A keywords text split on commas, each trimmed, empties dropped.
pub fn keywords(text: &str) -> Vec<&str> {
    text.split(',').map(str::trim).filter(|each| !each.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(label: &str) -> Searched<'_> {
        Searched { label, description: None, keywords: Vec::new() }
    }

    fn words(text: &str) -> Vec<String> {
        query_words(text)
    }

    #[test]
    fn a_label_scores_100_exact_50_by_prefix_25_inside() {
        let item = said("Theme");
        assert_eq!(score(&item, &words("theme")), 100);
        assert_eq!(score(&item, &words("the")), 50);
        assert_eq!(score(&item, &words("hem")), 25);
    }

    #[test]
    fn each_keyword_adds_80_40_or_20_and_a_description_10() {
        let item = Searched {
            label: "Zoom",
            description: Some("Disable animations"),
            keywords: keywords("App zoom, Zoom, Scale"),
        };
        assert_eq!(score(&item, &words("zoom")), 100 + 20 + 80);
        assert_eq!(score(&item, &words("scale")), 80);
        assert_eq!(score(&item, &words("anim")), 10);
    }

    #[test]
    fn every_word_must_match() {
        let item = said("Reduce motion");
        assert_eq!(score(&item, &words("reduce motion")), 75);
        assert_eq!(score(&item, &words("reduce zebra")), 0);
    }

    #[test]
    fn a_query_is_lower_cased_trimmed_and_split_on_runs_of_space() {
        assert_eq!(query_words("  Dark   MODE "), ["dark", "mode"]);
    }

    #[test]
    fn keywords_split_on_commas_and_drop_empties() {
        assert_eq!(keywords("A, b,, c "), ["A", "b", "c"]);
    }
}
