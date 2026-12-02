//! Probes for laying a message body out in Rust with parley over Slint's own fonts: that a run is as wide as
//! Slint's `Text` of it, and that re-breaking many bodies at a new width is cheap.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::print_stdout,
    missing_docs,
    reason = "a test crate: a failed step is the test failing, and a probe prints what it measured"
)]

use parley::style::{FontFamily, FontFamilyName, FontWeight};
use parley::{
    FontContext, InlineBox, InlineBoxKind, Layout, LayoutContext, PositionedLayoutItem, StyleProperty, VerticalAlign,
};
use slint::ComponentHandle;
use slint::fontique_012::fontique::GenericFamily;
use slint::platform::WindowEvent;
use std::borrow::Cow;
use std::time::Instant;

mod probe {
    //! A bare `Text`, whose measured width the Rust side must reproduce.
    slint::slint! {
        #[edition = "1.19"]
        export component Probe inherits Window {
            in property <string> run;
            in property <string> family;
            in property <length> size;
            in property <int> weight;
            out property <length> measured: text.preferred-width;
            out property <length> tall: text.preferred-height;
            text := Text {
                text: root.run;
                font-family: root.family;
                font-size: root.size;
                font-weight: root.weight;
            }
        }
    }
}

const SANS: &str = design::Face::Sans.family();
const MONO: &str = design::Face::Mono.family();
const MESSAGE_SIZE: f32 = design::TypeStyle::Message.size();
const MESSAGE_LINE: f32 = design::TypeStyle::Message.line_height();

/// The testing backend with the bundled fonts the window installs, then parley's context over the same collection
/// Slint draws from.
fn fonts() -> FontContext {
    i_slint_backend_testing::init_no_event_loop();
    ui::fonts::install();
    FontContext { collection: slint::fontique_012::shared_collection(), source_cache: Default::default() }
}

/// The families Slint asks for: the one named, then the system's.
fn families(family: &str) -> FontFamily<'static> {
    FontFamily::List(Cow::Owned(vec![
        FontFamilyName::Named(Cow::Owned(family.to_owned())),
        FontFamilyName::Generic(GenericFamily::SystemUi),
        FontFamilyName::Generic(GenericFamily::SansSerif),
    ]))
}

/// A one-line run's advance in logical pixels, shaped the way `i-slint-core`'s `shaping.rs` shapes a `Text`.
fn advance(
    lcx: &mut LayoutContext<()>,
    fcx: &mut FontContext,
    run: &str,
    family: &str,
    size: f32,
    weight: f32,
    scale: f32,
) -> f32 {
    let mut builder = lcx.ranged_builder(fcx, run, scale, false);
    builder.push_default(families(family));
    builder.push_default(StyleProperty::FontWeight(FontWeight::new(weight)));
    builder.push_default(StyleProperty::FontSize(size));
    let mut layout: Layout<()> = builder.build(run);
    layout.break_all_lines(None);
    layout.full_width() / scale
}

#[test]
fn parley_advance_equals_slint_text_width_at_every_scale() {
    let mut fcx = fonts();
    let mut lcx = LayoutContext::<()>::new();
    // (what it is, text, family, size, weight): words in the message style, code in the mono one.
    let runs: [(&str, &str, &str, f32, i32); 9] = [
        ("latin word", "Hello", SANS, MESSAGE_SIZE, 400),
        ("kerning pairs", "AVAWAY To", SANS, MESSAGE_SIZE, 400),
        (
            "long sentence",
            "The quick brown fox jumps over the lazy dog, then waits for the next message to arrive.",
            SANS,
            MESSAGE_SIZE,
            400,
        ),
        ("bold", "Bold words, semi and full", SANS, MESSAGE_SIZE, 700),
        ("semi-bold", "Author Name", SANS, MESSAGE_SIZE, 600),
        ("cjk", "你好,世界。これは日本語です", SANS, MESSAGE_SIZE, 400),
        ("arabic", "مرحبا بالعالم", SANS, MESSAGE_SIZE, 400),
        ("mono", "let value = 42; // code", MONO, design::TypeStyle::Mono.size(), 400),
        ("emoji", "ok 😀 done", SANS, MESSAGE_SIZE, 400),
    ];
    let window = probe::Probe::new().unwrap();
    window.show().unwrap();
    let mut failures = Vec::new();
    for scale in [1.0_f32, 1.25, 1.5] {
        window.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        for (name, run, family, size, weight) in runs {
            window.set_run(run.into());
            window.set_family(family.into());
            window.set_size(size);
            window.set_weight(weight);
            let slint_width = window.get_measured();
            let ours = advance(&mut lcx, &mut fcx, run, family, size, weight as f32, scale);
            println!(
                "scale {scale}: {name:14} slint {slint_width:9.4}  parley {ours:9.4}  rounded up {:9.4}",
                ours.ceil()
            );
            // A `Text` asks for its width rounded up to a whole pixel, so no letter is cut; its letters start where it is.
            if ours.ceil() != slint_width {
                failures.push(format!("scale {scale} {name}: slint {slint_width}, parley {ours}"));
            }
        }
    }
    assert!(failures.is_empty(), "widths rounded up differ from Slint's:\n{}", failures.join("\n"));
}

#[test]
fn an_emoji_box_puts_the_words_after_it_at_its_end_and_leaves_the_line_as_tall() {
    const EMOJI: f32 = 18.0;
    let mut fcx = fonts();
    let mut lcx = LayoutContext::<()>::new();
    let window = probe::Probe::new().unwrap();
    window.show().unwrap();
    window.set_family(SANS.into());
    window.set_size(MESSAGE_SIZE);
    window.set_weight(400);
    let mut failures = Vec::new();
    for scale in [1.0_f32, 1.25, 1.5] {
        window.window().dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: scale });
        let (before, after) = ("ok ", " done");
        let text = format!("{before}{after}");
        let lay = |lcx: &mut LayoutContext<()>, fcx: &mut FontContext, emoji: Option<f32>| {
            let mut builder = lcx.ranged_builder(fcx, &text, scale, false);
            builder.push_default(families(SANS));
            builder.push_default(StyleProperty::FontSize(MESSAGE_SIZE));
            if let Some(baseline) = emoji {
                builder.push_inline_box(InlineBox {
                    id: 0,
                    kind: InlineBoxKind::InFlow,
                    index: before.len(),
                    width: EMOJI * scale,
                    height: EMOJI * scale,
                    baseline: Some(baseline * scale),
                    vertical_align: VerticalAlign::default(),
                });
            }
            let mut layout: Layout<()> = builder.build(&text);
            layout.break_all_lines(None);
            layout
        };
        let plain = lay(&mut lcx, &mut fcx, None);
        // The emoji sits centred on the line the letters make: its baseline is the letters', less half the room left.
        let metrics = *plain.lines().next().unwrap().metrics();
        let centred = metrics.baseline / scale - (plain.height() / scale - EMOJI) / 2.0;
        let boxed = lay(&mut lcx, &mut fcx, Some(centred));
        let line = boxed.lines().next().unwrap();
        let mut emoji_at = None;
        let mut words_after = None;
        for item in line.items() {
            match item {
                PositionedLayoutItem::InlineBox(placed) => emoji_at = Some(placed.x / scale),
                PositionedLayoutItem::GlyphRun(run) if emoji_at.is_some() => {
                    words_after.get_or_insert(run.offset() / scale);
                }
                PositionedLayoutItem::GlyphRun(_) => {}
            }
        }
        let (emoji_at, words_after) = (emoji_at.unwrap(), words_after.unwrap());
        window.set_run(before.into());
        let slint_before = window.get_measured();
        window.set_run(text.as_str().into());
        let slint_tall = window.get_tall();
        let (plain_tall, boxed_tall) = (plain.height() / scale, boxed.height() / scale);
        println!(
            "scale {scale}: emoji at {emoji_at:.4} (slint \"{before}\" {slint_before:.4}), words after at {words_after:.4}, \
             line {plain_tall:.4} plain, {boxed_tall:.4} with emoji, slint {slint_tall:.4}"
        );
        let mut check = |what: &str, ours: f32, wanted: f32| {
            if (ours - wanted).abs() > 0.01 {
                failures.push(format!("scale {scale} {what}: {ours}, wanted {wanted}"));
            }
        };
        check("emoji start, rounded up", emoji_at.ceil(), slint_before);
        check("words after the emoji", words_after, emoji_at + EMOJI);
        check("line with the emoji", boxed_tall, plain_tall);
        check("plain line against slint, rounded up", plain_tall.ceil(), slint_tall);
    }
    assert!(failures.is_empty(), "the emoji line differs by more than 0.01 px:\n{}", failures.join("\n"));
}

/// The marks that isolate a placeable's direction (U+2066 to U+2069) take no room where a `Text` sets them, and a
/// line with no right-to-left letter carries none.
#[test]
fn isolated_words_measure_as_plain() {
    let mut fcx = fonts();
    let mut lcx = LayoutContext::<()>::new();
    let window = probe::Probe::new().unwrap();
    window.show().unwrap();
    window.set_family(SANS.into());
    window.set_size(MESSAGE_SIZE);
    window.set_weight(400);
    let slint = |run: &str| {
        window.set_run(run.into());
        window.get_measured()
    };
    let words = words::Words::english();
    for sentence in [words::Sentence::MessagePerson("עדה".into()), words::Sentence::Welcome("מועדון ספרים".into())]
    {
        let isolated = words.say(&sentence);
        let plain = words::without_isolation(&isolated);
        assert_ne!(isolated, plain, "the catalog isolates a right-to-left placeable: {plain}");
        assert_eq!(slint(&isolated), slint(&plain), "{plain}");
        let mut shaped = |run: &str| advance(&mut lcx, &mut fcx, run, SANS, MESSAGE_SIZE, 400.0, 1.0);
        let (marked, unmarked) = (shaped(&isolated), shaped(&plain));
        assert!((marked - unmarked).abs() < f32::EPSILON, "{plain}: {marked} against {unmarked}");
    }
    let latin = words.say(&words::Sentence::ScreenOf("Ada".into()));
    assert_eq!(latin, words::without_isolation(&latin), "a line with no right-to-left letter carries no marks");
}

/// A body of about `length` characters from a fixed word list, with a bold stretch and an inline box (a custom
/// emoji's room) after every ninth word, chosen by `seed` so the corpus is the same on every run.
fn body(lcx: &mut LayoutContext<()>, fcx: &mut FontContext, seed: usize, length: usize) -> Layout<()> {
    const WORDS: [&str; 12] =
        ["hello", "the", "voice", "channel", "is", "ready", "see", "you", "AVAWAY", "later,", "okay", "thanks"];
    let mut text = String::new();
    let mut boxes = Vec::new();
    let mut bold = None;
    let (mut word, mut count) = (seed, 0);
    while text.len() < length {
        word = word.wrapping_mul(31).wrapping_add(7);
        if count % 9 == 8 {
            boxes.push(text.len());
        }
        count += 1;
        if bold.is_none() && word % 5 == 0 {
            bold = Some(text.len()..text.len() + 12);
        }
        text.push_str(WORDS[word % WORDS.len()]);
        text.push(' ');
    }
    let mut builder = lcx.ranged_builder(fcx, &text, 1.0, false);
    builder.push_default(families(SANS));
    builder.push_default(StyleProperty::FontSize(MESSAGE_SIZE));
    builder.push_default(StyleProperty::LineHeight(parley::style::LineHeight::Absolute(MESSAGE_LINE)));
    if let Some(range) = bold {
        builder.push(StyleProperty::FontWeight(FontWeight::new(700.0)), range.start..range.end.min(text.len()));
    }
    for (id, index) in boxes.into_iter().enumerate() {
        builder.push_inline_box(InlineBox {
            id: id as u64,
            kind: InlineBoxKind::InFlow,
            index,
            width: 18.0,
            height: 18.0,
            baseline: None,
            vertical_align: VerticalAlign::default(),
        });
    }
    builder.build(&text)
}

#[test]
#[ignore = "a timing probe, run on demand in an optimised build: cargo nextest run -p ui --release --run-ignored only"]
fn rebreaking_two_hundred_bodies_at_sixty_widths_takes_under_two_milliseconds_per_pass() {
    const BODIES: usize = 200;
    const PASSES: usize = 60;
    let mut fcx = fonts();
    let mut lcx = LayoutContext::<()>::new();

    let started = Instant::now();
    let mut layouts: Vec<Layout<()>> = (0..BODIES).map(|n| body(&mut lcx, &mut fcx, n, 20 + (n * 53) % 381)).collect();
    println!("shaping {BODIES} bodies once: {:.2} ms", started.elapsed().as_secs_f64() * 1e3);

    let widths: Vec<f32> = (0..PASSES).map(|n| 240.0 + 960.0 * n as f32 / (PASSES - 1) as f32).collect();
    let started = Instant::now();
    for width in &widths {
        for layout in &mut layouts {
            layout.break_all_lines(Some(*width));
        }
    }
    let per_pass = started.elapsed().as_secs_f64() * 1e3 / PASSES as f64;
    println!("re-breaking {BODIES} bodies at one width: {per_pass:.3} ms per pass over {PASSES} widths");

    let started = Instant::now();
    for width in &widths {
        let mut layout = body(&mut lcx, &mut fcx, 1, 200);
        layout.break_all_lines(Some(*width));
    }
    println!(
        "for scale, shaping and breaking one 200-character body per width: {:.3} ms",
        started.elapsed().as_secs_f64() * 1e3 / PASSES as f64
    );

    if cfg!(debug_assertions) {
        println!("not asserted: a debug build is not the build whose cost is measured");
        return;
    }
    assert!(per_pass < 2.0, "{per_pass:.3} ms per pass is not under 2 ms");
}
