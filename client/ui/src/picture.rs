//! The pictures the host paints into the window: each named by what it is, and drawn from a slot of the `Pictures`
//! global that a view names.

use slint::{Image, Model, ModelRc, VecModel};
use std::rc::Rc;
use terms::MemberId;

/// A picture a screen shows, which the host decodes or holds and hands in by [`crate::Shown::picture`].
#[derive(Clone, Debug, PartialEq)]
pub enum Painted {
    /// The screen shared by the person with this id, through its zoom.
    Screen {
        /// Its sharer's id.
        user_id: MemberId,
        /// How much of it shows, and which part.
        lens: screens::Lens,
        /// The corners of what it is shown in: its card's, or none over the whole display.
        corners: design::Radius,
    },
    /// This account's own screen, as it is sent, in a card with these corners.
    OwnScreen(design::Radius),
    /// The camera of the person with this id, filling their card.
    Camera {
        /// Its sender's id.
        user_id: MemberId,
    },
    /// This account's own camera, filling its card or the preview, mirrored as chosen (others never see it so), with
    /// the corners of what it is shown in.
    OwnCamera(choices::Mirror, design::Radius),
    /// A still or an icon in our own picker, which the host made, with the corners it is drawn with.
    Still(screens::Painting, design::Radius),
    /// The picture being cropped, as the crop dialog previews it.
    Cropping,
    /// A picture the host holds by its file and has ready: a server's or a person's.
    Picture {
        /// The file the picture is.
        picture: proto::files::FileId,
        /// Its corners: a server's rail shape, a person's round.
        radius: design::Radius,
        /// Faint while it is not the owner's yet, or the server is not signed in.
        faint: bool,
    },
}

/// Which slot of the `Pictures` global holds each picture a view shows. A slot is taken when a view first names its
/// picture and given back when a show names it no more, its picture dropped.
pub(crate) struct Pictures {
    /// What each slot holds, in the global's order; none for a slot given back.
    held: Vec<Option<Painted>>,
    /// Whether the show under way named each slot.
    named: Vec<bool>,
    /// The slots the show under way named, in the order it named them.
    log: Vec<usize>,
    /// While set, a view names no picture: it is far from where the person looks.
    withheld: bool,
    /// The global's slots.
    slots: Rc<VecModel<Image>>,
}

/// The slot of a picture withheld, which holds none: the view draws nothing there.
pub(crate) const WITHHELD: i32 = -1;

impl Pictures {
    /// No picture yet.
    pub(crate) fn new() -> Pictures {
        Pictures {
            held: Vec::new(),
            named: Vec::new(),
            log: Vec::new(),
            withheld: false,
            slots: Rc::new(VecModel::default()),
        }
    }

    /// The model the `Pictures` global reads.
    pub(crate) fn model(&self) -> ModelRc<Image> {
        ModelRc::from(self.slots.clone())
    }

    /// A show begins: nothing is named yet.
    pub(crate) fn begin(&mut self) {
        self.named.iter_mut().for_each(|named| *named = false);
        self.log.clear();
    }

    /// The slot of `painted`, taken now if it has none, and named by this show; [`WITHHELD`] while pictures are.
    pub(crate) fn slot(&mut self, painted: &Painted) -> i32 {
        if self.withheld {
            return WITHHELD;
        }
        let at = match self.held.iter().position(|held| held.as_ref() == Some(painted)) {
            Some(at) => at,
            None => match self.held.iter().position(Option::is_none) {
                Some(free) => {
                    self.held[free] = Some(painted.clone());
                    free
                }
                None => {
                    self.held.push(Some(painted.clone()));
                    self.named.push(false);
                    self.slots.push(Image::default());
                    self.held.len() - 1
                }
            },
        };
        self.named[at] = true;
        self.log.push(at);
        i32::try_from(at).unwrap_or(i32::MAX)
    }

    /// Whether views name no picture while `withheld`, as a row far from the view does.
    pub(crate) fn withhold(&mut self, withheld: bool) {
        self.withheld = withheld;
    }

    /// Where the show under way stands in what it named, which [`Pictures::named_since`] reads from.
    pub(crate) fn mark(&self) -> usize {
        self.log.len()
    }

    /// The pictures this show named since `mark`: what a view built meanwhile shows, to name again in a later show
    /// that keeps the view as it was.
    pub(crate) fn named_since(&self, mark: usize) -> Vec<Painted> {
        let slots = self.log.get(mark..).unwrap_or_default();
        slots.iter().filter_map(|at| self.held.get(*at).cloned().flatten()).collect()
    }

    /// `painted` named again by this show, each keeping the slot it has: a view kept from an earlier show.
    pub(crate) fn name_again(&mut self, painted: &[Painted]) {
        for each in painted {
            self.slot(each);
        }
    }

    /// The show is done: every slot it did not name is given back, its picture dropped.
    pub(crate) fn end(&mut self) {
        for (at, (held, named)) in self.held.iter_mut().zip(&self.named).enumerate() {
            if !named && held.take().is_some() {
                self.slots.set_row_data(at, Image::default());
            }
        }
    }

    /// Sets `painted`'s picture, where a view shows it and it is another than the one there; a picture no view shows
    /// is dropped.
    pub(crate) fn paint(&self, painted: &Painted, image: Image) {
        if let Some(at) = self.held.iter().position(|held| held.as_ref() == Some(painted))
            && self.slots.row_data(at).is_none_or(|shown| shown != image)
        {
            self.slots.set_row_data(at, image);
        }
    }

    /// Every picture a view shows now, which the host paints.
    pub(crate) fn shown(&self) -> Vec<Painted> {
        self.held.iter().flatten().cloned().collect()
    }
}
