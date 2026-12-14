//! Reference images: a headless frame compared with the PNG a person accepted for it, within what antialiasing moves
//! between CPUs. With `UPDATE_REFS` set a frame that is not its reference is written as one instead, which the gate
//! refuses to run with. A part of the window carries where it was cut (a `chatkord-at` text chunk, `x,y,w,h` in the
//! window's pixels), and a part cut elsewhere is not its reference.

use slint::{PhysicalSize, Rgb8Pixel};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// How far one channel of a pixel may differ from its reference: antialiasing across CPUs.
pub const CHANNEL_TOLERANCE: u8 = 2;

/// The share of pixels that may differ by more than that: 0.1 %.
pub const PIXEL_TOLERANCE: f64 = 0.001;

/// Set, every reference that is not its frame is written from the frame instead.
const UPDATE: &str = "UPDATE_REFS";

/// The text chunk that holds where a part was cut from its window.
const AT: &str = "chatkord-at";

/// One drawn frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Its size, in the pixels it was drawn at.
    pub size: PhysicalSize,
    /// Its pixels, row by row.
    pub pixels: Vec<Rgb8Pixel>,
    /// Where its top left was in the window's pixels when it is a part cut from one; none for a whole window or a
    /// frame put together from several.
    pub at: Option<(u32, u32)>,
}

impl Frame {
    /// A frame that is no part of one window.
    pub fn new(size: PhysicalSize, pixels: Vec<Rgb8Pixel>) -> Frame {
        Frame { size, pixels, at: None }
    }

    /// The text that holds where it was cut: `x,y,w,h`.
    fn placed(&self) -> Option<String> {
        let (x, y) = self.at?;
        Some(format!("{x},{y},{},{}", self.size.width, self.size.height))
    }
}

/// How two frames of one size differ.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Difference {
    /// Pixels where some channel differs by more than [`CHANNEL_TOLERANCE`].
    pub beyond: usize,
    /// The largest difference of any channel anywhere.
    pub worst: u8,
    pixels: usize,
}

impl Difference {
    /// At most [`PIXEL_TOLERANCE`] of the pixels differ beyond [`CHANNEL_TOLERANCE`].
    pub fn within_tolerance(self) -> bool {
        self.beyond as f64 <= PIXEL_TOLERANCE * self.pixels as f64
    }
}

/// The largest difference of any channel between two pixels.
fn gap(left: Rgb8Pixel, right: Rgb8Pixel) -> u8 {
    left.r.abs_diff(right.r).max(left.g.abs_diff(right.g)).max(left.b.abs_diff(right.b))
}

/// How `a` differs from `b`; `None` when their sizes differ.
pub fn compare(a: &Frame, b: &Frame) -> Option<Difference> {
    if a.size != b.size {
        return None;
    }
    let (mut beyond, mut worst) = (0, 0);
    for (left, right) in a.pixels.iter().zip(&b.pixels) {
        let gap = gap(*left, *right);
        worst = worst.max(gap);
        beyond += usize::from(gap > CHANNEL_TOLERANCE);
    }
    Some(Difference { beyond, worst, pixels: a.pixels.len() })
}

/// Where the references are kept.
fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("refs")
}

/// Where a frame that is not its reference leaves itself, the reference and their difference to look at.
pub fn failures() -> PathBuf {
    std::env::temp_dir().join("chatkord-ui-refs")
}

/// Whether `frame` is `reference`: cut from the same place, and the same within tolerance.
fn is(reference: &Frame, frame: &Frame) -> bool {
    reference.at == frame.at && compare(reference, frame).is_some_and(Difference::within_tolerance)
}

/// Fails the test unless `frame` is the reference `name`, within tolerance and cut from the same place; with
/// `UPDATE_REFS` set, makes it the reference when it is not already. A mismatch is noted and the test goes on, so one
/// run names every picture it changed; the test fails at its end, listing them all.
pub fn assert(name: &str, frame: &Frame) {
    let path = dir().join(format!("{name}.png"));
    let reference = read(&path);
    if std::env::var_os(UPDATE).is_some() {
        if !reference.as_ref().is_ok_and(|reference| is(reference, frame)) {
            write(&path, frame);
        }
        return;
    }
    let mismatch = match reference {
        Err(why) => {
            format!("{name}: no reference at {} ({why}); draw it with {UPDATE}=1 and look at it", path.display())
        }
        Ok(reference) if is(&reference, frame) => return,
        Ok(reference) => {
            keep(name, &reference, frame);
            format!(
                "{name}: not its reference ({:?}, reference {:?} at {:?}, frame {:?} at {:?})",
                compare(&reference, frame),
                reference.size,
                reference.at,
                frame.size,
                frame.at,
            )
        }
    };
    MISMATCHES.with(|mismatches| mismatches.note(mismatch));
}

thread_local! {
    /// What this test's thread found not its reference, reported as the thread ends.
    static MISMATCHES: Mismatches = const { Mismatches(std::cell::RefCell::new(Vec::new())) };
}

/// The pictures one test found not their references, one line each.
struct Mismatches(std::cell::RefCell<Vec<String>>);

impl Mismatches {
    fn note(&self, mismatch: String) {
        self.0.borrow_mut().push(mismatch);
    }

    /// Every mismatch and what to do about them; none when every picture was its reference.
    fn report(&self) -> Option<String> {
        let mismatches = self.0.borrow();
        (!mismatches.is_empty()).then(|| {
            format!(
                "{} pictures not their references:\n{}\nthe frames are in {}; if the new ones are right, rerun with \
                 {UPDATE}=1 and look at each changed PNG",
                mismatches.len(),
                mismatches.join("\n"),
                failures().display()
            )
        })
    }
}

impl Drop for Mismatches {
    // The test harness joins a test's thread before it reports, so this runs before the verdict; a panic here would
    // abort, so the failure is the test's exit code.
    #[expect(clippy::print_stderr, reason = "the end of a test thread, after its own verdict")]
    fn drop(&mut self) {
        if let Some(report) = self.report() {
            eprintln!("{report}");
            std::process::exit(101);
        }
    }
}

/// The reference at `path`.
fn read(path: &Path) -> Result<Frame, Box<dyn std::error::Error>> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
    let at = reader.info().uncompressed_latin1_text.iter().find(|chunk| chunk.keyword == AT).and_then(|chunk| {
        let mut numbers = chunk.text.split(',').map(|number| number.parse::<u32>().ok());
        Some((numbers.next()??, numbers.next()??))
    });
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("a reference too large to hold")?];
    let info = reader.next_frame(&mut bytes)?;
    if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight {
        return Err("a reference not eight-bit RGB".into());
    }
    bytes.truncate(info.buffer_size());
    let pixels = bytes.as_chunks::<3>().0.iter().map(|&[r, g, b]| Rgb8Pixel { r, g, b }).collect();
    Ok(Frame { size: PhysicalSize::new(info.width, info.height), pixels, at })
}

/// Writes `frame` as the PNG at `path`, with where it was cut when it is a part.
fn write(path: &Path, frame: &Frame) {
    crate::headless::write_noted(path, &frame.pixels, frame.size, frame.placed().map(|placed| (AT, placed)));
}

/// Leaves `actual`, `reference` and their difference, beyond tolerance in red, in [`failures`]; a failure to write
/// them is not the failure being reported.
fn keep(name: &str, reference: &Frame, actual: &Frame) {
    let at = failures();
    if std::fs::create_dir_all(&at).is_err() {
        return;
    }
    crate::headless::write(&at.join(format!("{name}-actual.png")), &actual.pixels, actual.size);
    crate::headless::write(&at.join(format!("{name}-expected.png")), &reference.pixels, reference.size);
    if reference.size == actual.size {
        let red = Rgb8Pixel { r: 255, g: 0, b: 0 };
        let diff: Vec<_> = reference
            .pixels
            .iter()
            .zip(&actual.pixels)
            .map(|(want, got)| {
                if gap(*want, *got) > CHANNEL_TOLERANCE {
                    red
                } else {
                    Rgb8Pixel { r: got.r / 4, g: got.g / 4, b: got.b / 4 }
                }
            })
            .collect();
        crate::headless::write(&at.join(format!("{name}-diff.png")), &diff, actual.size);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame(value: u8, count: usize) -> Frame {
        Frame::new(
            PhysicalSize::new(u32::try_from(count).unwrap(), 1),
            vec![Rgb8Pixel { r: value, g: value, b: value }; count],
        )
    }

    #[test]
    fn a_frame_within_tolerance_is_its_reference_and_one_past_it_is_not() {
        let reference = frame(100, 2000);
        let mut near = reference.clone();
        near.pixels[0].r = 102;
        near.pixels[1].g = 110;
        near.pixels[2].b = 110;
        let difference = compare(&reference, &near).unwrap();
        assert_eq!((difference.beyond, difference.worst), (2, 10));
        assert!(difference.within_tolerance(), "two in two thousand is 0.1 %");
        near.pixels[3].r = 50;
        assert!(!compare(&reference, &near).unwrap().within_tolerance(), "three are past it");
        assert!(compare(&reference, &frame(100, 1999)).is_none(), "another size is no comparison");
    }

    #[test]
    fn every_mismatch_of_a_test_is_reported_not_only_the_first() {
        let mismatches = Mismatches(std::cell::RefCell::new(Vec::new()));
        assert_eq!(mismatches.report(), None, "nothing noted, nothing to report");
        mismatches.note("rail-dark: not its reference".to_owned());
        mismatches.note("rail-light: not its reference".to_owned());
        let report = mismatches.report().unwrap();
        mismatches.0.borrow_mut().clear();
        assert!(report.starts_with("2 pictures"), "{report}");
        assert!(report.contains("rail-dark") && report.contains("rail-light"), "{report}");
    }

    #[test]
    fn a_part_cut_from_another_place_is_not_its_reference() {
        let reference = Frame { at: Some((8, 8)), ..frame(100, 10) };
        assert!(is(&reference, &reference.clone()));
        assert!(!is(&reference, &Frame { at: Some((8, 9)), ..reference.clone() }), "cut a pixel lower");
        assert!(!is(&reference, &Frame { at: None, ..reference.clone() }), "a whole frame is no part");
    }
}
