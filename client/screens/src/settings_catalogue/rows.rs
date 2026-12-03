//! What each row of the person's settings shows now and what a person doing on it asks: the state and the acts the
//! catalogue's controls take, decided here so a front end only draws them.

use super::Kind;
use words::{Phrase, Sentence, Text, Words};

/// Words a row shows, said by the front end in the window's language.
#[derive(Clone, Debug, PartialEq)]
pub enum Said {
    /// A short phrase.
    Phrase(Phrase),
    /// A longer text.
    Text(Text),
    /// A sentence made of values.
    Sentence(Sentence),
    /// What is not said in a language: a device's name.
    Plain(String),
    /// A percentage.
    Percent(u16),
}

impl Said {
    /// The words, in `words`' language.
    pub fn say(&self, words: &Words) -> String {
        match self {
            Said::Phrase(phrase) => words.phrase(*phrase).into_owned(),
            Said::Text(text) => words.text(*text).into_owned(),
            Said::Sentence(sentence) => words.say(sentence),
            Said::Plain(plain) => plain.clone(),
            Said::Percent(percent) => format!("{percent}%"),
        }
    }
}

/// One choice of a select.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    /// What it is called.
    pub label: Said,
    /// Beside it, if anything.
    pub note: Option<Said>,
    /// Whether it is the one chosen.
    pub chosen: bool,
}

/// One stop of a step slider.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// What is drawn at it.
    pub figure: Said,
    /// What a screen reader says at it.
    pub spoken: Said,
    /// Whether its figure is drawn under the slider: the first, the default and the last are.
    pub labelled: bool,
    /// Whether it is the default, whose dash and figure are drawn in the success colour.
    pub default: bool,
}

/// What a row's control shows now.
#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    /// On or off.
    Switch {
        /// Whether it is on.
        on: bool,
        /// Whether it can be switched.
        enabled: bool,
        /// Words under it.
        note: Option<Said>,
    },
    /// One of a list.
    Select {
        /// The choices.
        choices: Vec<Choice>,
        /// Whether the list is open.
        open: bool,
        /// Whether one can be chosen.
        enabled: bool,
        /// Words under it.
        note: Option<Said>,
    },
    /// A slider over a few named steps.
    Steps {
        /// The stops.
        steps: Vec<Step>,
        /// The one the setting is at.
        at: usize,
        /// The reset icon's name, while the setting is not at its default.
        reset: Option<Phrase>,
    },
    /// A slider over a range.
    Slider {
        /// Where it is.
        value: i32,
        /// Its least.
        least: i32,
        /// Its most.
        most: i32,
        /// What its value is called.
        figure: Said,
        /// Whether it can be moved.
        enabled: bool,
        /// Words under it.
        note: Option<Said>,
        /// The marks under its rail, evenly apart from its least to its most; none for a bare rail.
        marks: Vec<Step>,
        /// The reset's name while it is off its default; none draws no reset.
        reset: Option<Phrase>,
    },
    /// A press.
    Button {
        /// What it says.
        label: Phrase,
        /// Whether it can be pressed.
        enabled: bool,
        /// Whether it is drawn as a danger.
        danger: bool,
        /// Words under it.
        note: Option<Said>,
    },
    /// A fixed value.
    Value(Said),
    /// Drawn by its page.
    Part,
}

impl Control {
    /// Whether it is the control the catalogue names a row `kind`; a select's width is the catalogue's alone.
    pub fn is(&self, kind: Kind) -> bool {
        matches!(
            (self, kind),
            (Control::Switch { .. }, Kind::Switch)
                | (Control::Select { .. }, Kind::Select(_))
                | (Control::Steps { .. }, Kind::Steps)
                | (Control::Slider { .. }, Kind::Slider)
                | (Control::Button { .. }, Kind::Button)
                | (Control::Value(_), Kind::Value)
                | (Control::Part, Kind::Part)
        )
    }
}

/// What a person did on a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RowDid {
    /// A switch flipped.
    Toggled,
    /// A select opened or shut.
    Opened,
    /// A select dismissed.
    Dismissed,
    /// A choice of a select taken.
    Chose(usize),
    /// A stop of a step slider taken.
    Stepped(usize),
    /// The reset of a step slider pressed.
    Reset,
    /// A slider moved; `settled` once it is let go.
    Slid {
        /// Where it is.
        value: i32,
        /// Whether it was let go.
        settled: bool,
    },
    /// A button pressed.
    Pressed,
}
