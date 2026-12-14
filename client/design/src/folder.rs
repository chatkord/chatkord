//! The colours of a folder's tile on the rail, which mix the folder's colour into the grounds the shell stands on: one
//! owner for what the tile, the open head and the servers' ground are, whatever colour a person chose.

use crate::color::{Blend, Rgb, Rgba};
use crate::palette::Palette;
use crate::role::{Content, Role, ShellRole, Surface};
use crate::scheme::Scheme;

/// How much of its colour a folder's grounds take, in percent, by scheme: at rest, under the pointer, chosen, open (the
/// ground its servers stand on), a server's letters in the tile, and the icon.
struct Fill {
    rest: u8,
    hover: u8,
    chosen: u8,
    open: u8,
    mini: u8,
    icon: u8,
    icon_chosen: u8,
}

const DARK: Fill = Fill { rest: 10, hover: 14, chosen: 18, open: 8, mini: 14, icon: 14, icon_chosen: 28 };
const LIGHT: Fill = Fill { rest: 8, hover: 12, chosen: 16, open: 7, mini: 12, icon: 14, icon_chosen: 28 };

/// A folder's colours for one colour of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FolderLook {
    /// The tile at rest.
    pub tile: Rgb,
    /// The tile under the pointer.
    pub hover: Rgb,
    /// The tile while a server in it is shown, on the selected ground rather than the hover ground.
    pub chosen: Rgb,
    /// The ground an open folder's servers stand on.
    pub open: Rgb,
    /// A server's letters inside the tile.
    pub mini: Rgb,
    /// The icon of the open head.
    pub icon: Rgb,
    /// The icon while a server in it is shown.
    pub icon_chosen: Rgb,
}

impl Palette {
    /// The colours of a folder whose colour is `accent`, the theme's own where none was chosen.
    pub fn folder_look(&self, accent: Option<Rgb>) -> FolderLook {
        let accent = accent.unwrap_or_else(|| self.color(Role::Shell(ShellRole::FolderAccent)).rgb);
        let fill = match self.scheme() {
            Scheme::Dark => DARK,
            Scheme::Light => LIGHT,
        };
        let mixed = |ground: Rgb, percent: u8| {
            let alpha = u8::try_from(u16::from(percent) * 255 / 100).unwrap_or(u8::MAX);
            Rgba::new(accent, alpha).over(ground, Blend::Gamma)
        };
        let chrome = self.color(Role::Surface(Surface::Chrome)).rgb;
        let over_chrome = |surface: Surface| self.color(Role::Surface(surface)).over(chrome, Blend::Gamma);
        let (ground, selected) = (over_chrome(Surface::Hover), over_chrome(Surface::Pressed));
        let mini = self.color(Role::Surface(Surface::Page)).rgb;
        let text = self.color(Role::Content(Content::Primary)).rgb;
        FolderLook {
            tile: mixed(ground, fill.rest),
            hover: mixed(ground, fill.hover),
            chosen: mixed(selected, fill.chosen),
            open: mixed(chrome, fill.open),
            mini: mixed(mini, fill.mini),
            icon: mixed(text, fill.icon),
            icon_chosen: mixed(text, fill.icon_chosen),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_colour_mixes_into_the_canvas_grounds_in_both_schemes() {
        let dark = Palette::new(Scheme::Dark).folder_look(None);
        let near = |got: Rgb, want: u32| {
            let want = Rgb::hex(want);
            [(got.r, want.r), (got.g, want.g), (got.b, want.b)].iter().all(|(a, b)| a.abs_diff(*b) <= 1)
        };
        assert!(near(dark.tile, 0x33323E), "{:?}", dark.tile);
        assert!(near(dark.hover, 0x393747), "{:?}", dark.hover);
        assert!(near(dark.open, 0x262430), "{:?}", dark.open);
        assert!(near(dark.mini, 0x2F2D3D), "{:?}", dark.mini);
        assert!(near(dark.icon, 0xEBEAF7), "{:?}", dark.icon);
        let light = Palette::new(Scheme::Light).folder_look(None);
        assert!(near(light.tile, 0xD4D4E3), "{:?}", light.tile);
        assert!(near(light.hover, 0xCDCEE3), "{:?}", light.hover);
        assert!(near(light.open, 0xDFE0ED), "{:?}", light.open);
        assert!(near(light.mini, 0xE5E4F8), "{:?}", light.mini);
        assert!(near(light.icon, 0x272843), "{:?}", light.icon);
    }

    #[test]
    fn a_colour_chosen_takes_the_place_of_the_themes() {
        let palette = Palette::new(Scheme::Dark);
        assert_ne!(palette.folder_look(Some(Rgb::hex(0xE53734))), palette.folder_look(None));
    }
}
