//! The sixteen colours of an `ansi` code block each a mix of its hue and the scheme's own text
//! greys, so a colour reads on the code ground in both schemes.

use crate::color::Rgb;
use crate::listed;
use crate::palette::Palette;
use crate::scheme::Scheme;

listed! {
    /// One of the sixteen colours a code block's escape sequences name, for a letter or its ground.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum AnsiColour {
        /// Black.
        Black,
        /// Red.
        Red,
        /// Green.
        Green,
        /// Yellow.
        Yellow,
        /// Blue.
        Blue,
        /// Magenta.
        Magenta,
        /// Cyan.
        Cyan,
        /// White.
        White,
        /// Bright black.
        BrightBlack,
        /// Bright red.
        BrightRed,
        /// Bright green.
        BrightGreen,
        /// Bright yellow.
        BrightYellow,
        /// Bright blue.
        BrightBlue,
        /// Bright magenta.
        BrightMagenta,
        /// Bright cyan.
        BrightCyan,
        /// Bright white.
        BrightWhite,
    }
}

impl Palette {
    /// The ink of letters in `colour`.
    pub const fn ansi_ink(&self, colour: AnsiColour) -> Rgb {
        let (dark, light) = match colour {
            AnsiColour::Black => (0x48464B, 0x22252A),
            AnsiColour::Red => (0xF25556, 0xC63233),
            AnsiColour::Green => (0x77A161, 0x087C07),
            AnsiColour::Yellow => (0xD8BE86, 0x76582A),
            AnsiColour::Blue => (0x63A3D7, 0x0B509E),
            AnsiColour::Magenta => (0xC88EC3, 0xA906D1),
            AnsiColour::Cyan => (0x5BCBB5, 0x0C92B5),
            AnsiColour::White => (0xD6D6D7, 0x535455),
            AnsiColour::BrightBlack => (0x878688, 0x67686A),
            AnsiColour::BrightRed => (0xF35353, 0xC12F30),
            AnsiColour::BrightGreen => (0x7DA668, 0x15BB16),
            AnsiColour::BrightYellow => (0xD9BE85, 0xA3A904),
            AnsiColour::BrightBlue => (0x60A2D8, 0x064D9A),
            AnsiColour::BrightMagenta => (0xC88EC3, 0xB108B1),
            AnsiColour::BrightCyan => (0x59CCB5, 0x078FB1),
            AnsiColour::BrightWhite => (0xF4F4F6, 0x949495),
        };
        match self.scheme() {
            Scheme::Dark => Rgb::hex(dark),
            Scheme::Light => Rgb::hex(light),
        }
    }

    /// The ground behind letters on `colour`.
    pub const fn ansi_ground(&self, colour: AnsiColour) -> Rgb {
        let (dark, light) = match colour {
            AnsiColour::Black => (0x1F1F20, 0x232323),
            AnsiColour::Red => (0xDA4445, 0xD54C4C),
            AnsiColour::Green => (0x648C4F, 0x239123),
            AnsiColour::Yellow => (0xC1A873, 0x8A6F44),
            AnsiColour::Blue => (0x518EC1, 0x2669B0),
            AnsiColour::Magenta => (0xB17BAE, 0xB923DF),
            AnsiColour::Cyan => (0x49B5A0, 0x27A6C6),
            AnsiColour::White => (0xBFBEBF, 0xE9E9E9),
            AnsiColour::BrightBlack => (0x757475, 0x787878),
            AnsiColour::BrightRed => (0xE24646, 0xD44848),
            AnsiColour::BrightGreen => (0x679151, 0x2FD130),
            AnsiColour::BrightYellow => (0xC8AF77, 0xBAC01E),
            AnsiColour::BrightBlue => (0x5393C8, 0x2165AE),
            AnsiColour::BrightMagenta => (0xB87FB4, 0xC422C4),
            AnsiColour::BrightCyan => (0x4BBBA6, 0x22A4C4),
            AnsiColour::BrightWhite => (0xEDEDEE, 0xE8E8E8),
        };
        match self.scheme() {
            Scheme::Dark => Rgb::hex(dark),
            Scheme::Light => Rgb::hex(light),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_colour_has_an_ink_and_a_ground_in_both_schemes_apart_from_the_other() {
        for colour in AnsiColour::ALL {
            let (dark, light) = (Palette::new(Scheme::Dark), Palette::new(Scheme::Light));
            assert_ne!(dark.ansi_ink(colour), light.ansi_ink(colour), "{colour:?}");
            assert_ne!(dark.ansi_ground(colour), light.ansi_ground(colour), "{colour:?}");
        }
    }

    #[test]
    fn red_ink_and_blue_ground_are_the_designs_mixes_in_both_schemes() {
        let (dark, light) = (Palette::new(Scheme::Dark), Palette::new(Scheme::Light));
        assert_eq!(dark.ansi_ink(AnsiColour::Red), Rgb::hex(0xF25556));
        assert_eq!(light.ansi_ink(AnsiColour::Red), Rgb::hex(0xC63233));
        assert_eq!(dark.ansi_ground(AnsiColour::Blue), Rgb::hex(0x518EC1));
        assert_eq!(light.ansi_ground(AnsiColour::Blue), Rgb::hex(0x2669B0));
    }
}
