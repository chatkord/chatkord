//! Reference images: a headless frame compared with the PNG a person accepted for it, within what antialiasing moves
//! between CPUs. With `UPDATE_REFS` set a frame is written as its reference instead, which the gate refuses to run with.
#![expect(clippy::panic, reason = "a harness: a frame that is not its reference fails the test")]

use slint::{PhysicalSize, Rgb8Pixel};
use std::fs::File;
use std::io::BufReader;
use std::path::{Path, PathBuf};

/// How far one channel of a pixel may differ from its reference: antialiasing across CPUs.
pub const CHANNEL_TOLERANCE: u8 = 2;

/// The share of pixels that may differ by more than that: 0.1 %.
pub const PIXEL_TOLERANCE: f64 = 0.001;

/// Set, every reference checked is written from its frame instead.
const UPDATE: &str = "UPDATE_REFS";

/// One drawn frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Frame {
    /// Its size, in the pixels it was drawn at.
    pub size: PhysicalSize,
    /// Its pixels, row by row.
    pub pixels: Vec<Rgb8Pixel>,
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

/// Fails unless `frame` is the reference `name`, within tolerance; with `UPDATE_REFS` set, makes it the reference.
pub fn assert(name: &str, frame: &Frame) {
    let path = dir().join(format!("{name}.png"));
    if std::env::var_os(UPDATE).is_some() {
        crate::headless::write(&path, &frame.pixels, frame.size);
        return;
    }
    let reference = read(&path).unwrap_or_else(|why| {
        panic!("{name}: no reference at {} ({why}); draw it with {UPDATE}=1 and look at it", path.display())
    });
    match compare(&reference, frame) {
        Some(difference) if difference.within_tolerance() => {}
        difference => {
            keep(name, &reference, frame);
            panic!(
                "{name}: not its reference ({difference:?}, reference {:?}, frame {:?}); the frames are in {}; if the \
                 new one is right, rerun with {UPDATE}=1 and look at the changed PNG",
                reference.size,
                frame.size,
                failures().display()
            );
        }
    }
}

/// The reference at `path`.
fn read(path: &Path) -> Result<Frame, Box<dyn std::error::Error>> {
    let mut reader = png::Decoder::new(BufReader::new(File::open(path)?)).read_info()?;
    let mut bytes = vec![0; reader.output_buffer_size().ok_or("a reference too large to hold")?];
    let info = reader.next_frame(&mut bytes)?;
    if info.color_type != png::ColorType::Rgb || info.bit_depth != png::BitDepth::Eight {
        return Err("a reference not eight-bit RGB".into());
    }
    bytes.truncate(info.buffer_size());
    let pixels = bytes.as_chunks::<3>().0.iter().map(|&[r, g, b]| Rgb8Pixel { r, g, b }).collect();
    Ok(Frame { size: PhysicalSize::new(info.width, info.height), pixels })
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
        Frame {
            size: PhysicalSize::new(u32::try_from(count).unwrap(), 1),
            pixels: vec![Rgb8Pixel { r: value, g: value, b: value }; count],
        }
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
}
