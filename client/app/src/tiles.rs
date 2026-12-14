//! What the window is given where it places a picture: a held picture or a still as an image made once from its
//! pixels, a stream's newest picture as its tile's texture.

use std::collections::HashMap;

use proto::files::FileId;
use screens::Painting;
use slint::Image;
use ui::Painted;

use crate::held::Held;
use crate::video::Video;

/// The images given to the window, kept on the loop's thread (an image is not `Send`, the pixels it shares are).
pub(crate) struct Tiles {
    /// An image of each held picture given, by its file.
    images: HashMap<FileId, Image>,
    /// An image of each still given, and the replace of the stills they were made from.
    stills: (u64, HashMap<Painting, Image>),
    /// The image of the picture being cropped, with the count of the hold it was made from.
    cropping: Option<(u64, Image)>,
    /// Each picture the window placed, as it last said.
    placed: Vec<Painted>,
    video: Video,
}

impl Tiles {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Tiles {
        Tiles {
            images: HashMap::new(),
            stills: (0, HashMap::new()),
            cropping: None,
            placed: Vec::new(),
            video: Video::new(device, queue),
        }
    }

    /// Gives `shown` the image of each picture it places, each again where `again` (it was laid out again, and may
    /// have let go of what it had) and otherwise only where its placement changed; what it placed and the host does
    /// not hold is answered, each file once until it is let go.
    pub(crate) fn place(&mut self, shown: &ui::Shown, held: &Held, again: bool) -> (bool, Vec<FileId>) {
        let placed = shown.painted();
        if !again && placed == self.placed {
            return (false, Vec::new());
        }
        held.pictures.frame();
        let within = within(shown);
        let mut gave = false;
        for painted in &placed {
            let image = match painted {
                Painted::Picture { picture, .. } => self.picture(held, *picture),
                Painted::Still(painting, _) => self.still(held, *painting),
                Painted::Cropping => self.cropping(held),
                Painted::Screen { .. } | Painted::OwnScreen(_) | Painted::Camera { .. } | Painted::OwnCamera(..) => {
                    let slot = held.feed(painted);
                    self.video.place(painted, within, slot.as_ref(), true)
                }
            };
            if let Some(image) = image {
                shown.picture(painted, image);
                gave = true;
            }
        }
        // Let go once it was placed and no longer is: the host holds it a moment before the dialog places it.
        if self.placed.contains(&Painted::Cropping) && !placed.contains(&Painted::Cropping) {
            held.drop_cropping();
            self.cropping = None;
        }
        self.video.trim(|painted| held.feed(painted));
        self.images.retain(|file, _| held.pictures.holds(file));
        self.placed = placed;
        (gave, held.pictures.missed())
    }

    /// Gives `shown` each stream's newest picture where one arrived; whether any was.
    pub(crate) fn pictured(&mut self, shown: &ui::Shown, held: &Held) -> bool {
        let given = self.video.pictured(within(shown), |painted| held.feed(painted));
        let gave = !given.is_empty();
        for (painted, image) in given {
            shown.picture(&painted, image);
        }
        gave
    }

    fn picture(&mut self, held: &Held, picture: FileId) -> Option<Image> {
        let pixels = held.pictures.get(picture)?;
        Some(self.images.entry(picture).or_insert_with(|| Image::from_rgba8(pixels)).clone())
    }

    fn cropping(&mut self, held: &Held) -> Option<Image> {
        let (made, pixels) = held.cropping()?;
        match &self.cropping {
            Some((had, image)) if *had == made => Some(image.clone()),
            _ => {
                let image = Image::from_rgba8(pixels);
                self.cropping = Some((made, image.clone()));
                Some(image)
            }
        }
    }

    fn still(&mut self, held: &Held, painting: Painting) -> Option<Image> {
        let (made, pixels) = held.stills.get(painting)?;
        if self.stills.0 != made {
            self.stills = (made, HashMap::new());
        }
        Some(self.stills.1.entry(painting).or_insert_with(|| Image::from_rgba8(pixels)).clone())
    }
}

/// The most a tile is drawn at, in pixels: the window's own size, which no tile is larger than, so a stream is sent and
/// decoded no larger than it can show.
fn within(shown: &ui::Shown) -> (u32, u32) {
    let size = shown.window().size();
    (size.width, size.height)
}
