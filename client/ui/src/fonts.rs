//! The bundled typefaces made the ones every screen reaches first: IBM Plex Sans for words, then Twemoji for emoji,
//! then IBM Plex Mono for the marks Plex Sans lacks (a box-drawing line), before the system's own, so a screen looks
//! the same on every system and an emoji is drawn in colour. A script they do not cover falls back to the system's.
//! The `.slint` imports no font: these are the only copies, registered here before the first window.

use slint::fontique_012::fontique::{self, GenericFamily};
use std::sync::Arc;

const SANS: &[u8] = include_bytes!("../assets/fonts/IBMPlexSans-Var.ttf");
const EMOJI: &[u8] = include_bytes!("../assets/fonts/Twemoji.Mozilla.ttf");
const MONO: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");

/// Puts the bundled fonts ahead of the system's in every family a screen reaches: what a text names and its
/// fallbacks (`SystemUi`, `SansSerif`) end with Twemoji, since a system's may draw an emoji in one colour, then IBM
/// Plex Mono, before any system font; an emoji is looked up in `Emoji` alone too, and a markdown code span, which Slint
/// sets in `Monospace`, leads with IBM Plex Mono. Called once before the first window.
pub fn install() {
    let mut fonts = slint::fontique_012::shared_collection();
    let mut register = |bytes: &'static [u8]| -> Vec<_> {
        fonts.register_fonts(fontique::Blob::new(Arc::new(bytes)), None).into_iter().map(|(id, _)| id).collect()
    };
    let (sans, emoji, mono) = (register(SANS), register(EMOJI), register(MONO));
    fonts.set_generic_families(GenericFamily::Emoji, emoji.iter().copied());
    let theirs: Vec<_> =
        fonts.generic_families(GenericFamily::Monospace).filter(|family| !mono.contains(family)).collect();
    fonts.set_generic_families(GenericFamily::Monospace, mono.iter().copied().chain(theirs));
    let ours: Vec<_> = sans.iter().chain(&emoji).chain(&mono).copied().collect();
    for generic in [GenericFamily::SystemUi, GenericFamily::SansSerif] {
        let theirs: Vec<_> = fonts.generic_families(generic).filter(|family| !ours.contains(family)).collect();
        fonts.set_generic_families(generic, ours.iter().copied().chain(theirs));
    }
}

#[cfg(test)]
mod tests {
    use super::{EMOJI, MONO, SANS};
    use design::Face;
    use parley::style::{FontFamily, FontFamilyName, FontWeight};
    use parley::{FontContext, Layout, LayoutContext, StyleProperty};
    use slint::fontique_012::fontique::GenericFamily;
    use std::borrow::Cow;

    /// The fonts as a window has them: the bundled ones installed over this machine's; then parley's context over the
    /// collection Slint draws from.
    fn fonts() -> FontContext {
        i_slint_backend_testing::init_no_event_loop();
        super::install();
        drop(crate::AppWindow::new());
        FontContext { collection: slint::fontique_012::shared_collection(), source_cache: Default::default() }
    }

    /// `words` set as Slint sets a `Text` naming `family` at `weight`.
    fn shaped(fonts: &mut FontContext, words: &str, family: &str, weight: f32) -> Layout<()> {
        let mut layouts = LayoutContext::<()>::new();
        let mut builder = layouts.ranged_builder(fonts, words, 1.0, false);
        builder.push_default(FontFamily::List(Cow::Owned(vec![
            FontFamilyName::Named(Cow::Owned(family.to_owned())),
            FontFamilyName::Generic(GenericFamily::SystemUi),
            FontFamilyName::Generic(GenericFamily::SansSerif),
        ])));
        builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
        builder.push_default(StyleProperty::FontSize(14.0));
        let mut layout: Layout<()> = builder.build(words);
        layout.break_all_lines(None);
        layout
    }

    /// The face of each run of `layout` in turn, a run of the same face beside it as one.
    fn faces(layout: &Layout<()>) -> Vec<&'static str> {
        let mut faces: Vec<_> = layout
            .lines()
            .flat_map(|line| line.runs().collect::<Vec<_>>())
            .map(|run| {
                let file = run.font().data.data();
                [(Face::Sans.family(), SANS), ("Twemoji", EMOJI), (Face::Mono.family(), MONO)]
                    .into_iter()
                    .find(|(_, ours)| *ours == file)
                    .map_or("a system font", |(name, _)| name)
            })
            .collect();
        faces.dedup();
        faces
    }

    #[test]
    fn the_bundled_faces_lead_every_family_a_text_falls_back_to() {
        let mut collection = fonts().collection;
        let named: Vec<Vec<Option<String>>> = [GenericFamily::SystemUi, GenericFamily::SansSerif, GenericFamily::Emoji]
            .into_iter()
            .map(|generic| {
                let led: Vec<_> = collection.generic_families(generic).take(2).collect();
                led.into_iter().map(|id| collection.family_name(id).map(str::to_owned)).collect()
            })
            .collect();
        let (sans, emoji) = (Some(Face::Sans.family().to_owned()), Some(Face::Emoji.family().to_owned()));
        assert_eq!(named[0], [sans.clone(), emoji.clone()], "system-ui");
        assert_eq!(named[1], [sans, emoji.clone()], "sans-serif");
        assert_eq!(named[2].first(), Some(&emoji), "emoji");
    }

    #[test]
    fn greek_cyrillic_and_code_are_set_in_the_bundled_faces() {
        let mut fonts = fonts();
        let (sans, mono) = (Face::Sans.family(), Face::Mono.family());
        for words in ["Καλημέρα κόσμε", "Привет, мир", "Ada"] {
            assert_eq!(faces(&shaped(&mut fonts, words, sans, 400.0)), [sans], "{words}");
        }
        assert_eq!(faces(&shaped(&mut fonts, "example.invalid:8443", mono, 400.0)), [mono]);
    }

    /// Slint sets a markdown code span in the generic monospace family: the bundled face leads it, never this
    /// machine's own.
    #[test]
    fn a_code_span_is_set_in_the_bundled_monospace_face() {
        let mut fonts = fonts();
        let mut layouts = LayoutContext::<()>::new();
        let mut builder = layouts.ranged_builder(&mut fonts, "d20", 1.0, false);
        builder.push_default(FontFamily::Single(FontFamilyName::Generic(GenericFamily::Monospace)));
        let mut layout: Layout<()> = builder.build("d20");
        layout.break_all_lines(None);
        assert_eq!(faces(&layout), [Face::Mono.family()]);
    }

    /// A mark Plex Sans lacks, a box-drawing line, is drawn from a bundled face, so it looks the same on every system:
    /// never a system font.
    #[test]
    fn a_mark_the_words_face_lacks_is_set_in_a_bundled_face() {
        let (sans, mono) = (Face::Sans.family(), Face::Mono.family());
        let mut fonts = fonts();
        assert_eq!(faces(&shaped(&mut fonts, "\u{2502} Long enough", sans, 400.0)), [mono, sans]);
    }

    /// This machine's own fonts are there too: one that covers an emoji in one colour never draws it first.
    #[test]
    fn an_emoji_is_set_in_the_colour_face_over_this_machines_fonts() {
        let mut fonts = fonts();
        let sans = Face::Sans.family();
        let line = shaped(&mut fonts, "ok 🙂 👍🏽 👨‍👩‍👧", sans, 400.0);
        assert_eq!(faces(&line), [sans, "Twemoji", sans, "Twemoji", sans, "Twemoji"]);
        assert_eq!(faces(&shaped(&mut fonts, "🙂", Face::Emoji.family(), 400.0)), ["Twemoji"], "a body's emoji run");
    }

    /// The bundled set covers every kind of emoji a body sets in it, a flag, a keycap and a symbol made an emoji too,
    /// so none falls to a system font.
    #[test]
    fn a_flag_a_keycap_and_a_symbol_made_an_emoji_are_set_in_the_colour_face() {
        let mut fonts = fonts();
        for emoji in ["\u{1F1EC}\u{1F1F7}", "#\u{FE0F}\u{20E3}", "\u{2764}\u{FE0F}"] {
            assert_eq!(faces(&shaped(&mut fonts, emoji, Face::Emoji.family(), 400.0)), ["Twemoji"], "{emoji}");
        }
    }

    /// One variable file serves every weight: each is set wider than the one before and drawn at its own place on
    /// the file's weight axis, so neither falls back to the file's default.
    #[test]
    fn each_weight_is_its_own() {
        let mut fonts = fonts();
        let set: Vec<Layout<()>> = design::Weight::ALL
            .iter()
            .map(|weight| shaped(&mut fonts, "Sign in to the server", Face::Sans.family(), f32::from(weight.number())))
            .collect();
        let widths: Vec<f32> = set.iter().map(Layout::full_width).collect();
        assert!(widths.windows(2).all(|pair| pair[0] < pair[1]), "{widths:?}");
        let axes: Vec<_> = set
            .iter()
            .filter_map(|layout| Some(layout.lines().next()?.runs().next()?.normalized_coords().to_vec()))
            .collect();
        assert_eq!(axes.len(), set.len());
        assert!(axes.windows(2).all(|pair| pair[0] != pair[1]), "{axes:?}");
    }
}
