//! The colours of highlighted code: GitHub's Light and Dark values, which code blocks are drawn in.

use crate::color::Rgb;
use crate::listed;
use crate::palette::Palette;
use crate::scheme::Scheme;

listed! {
    /// What a stretch of code is, as far as a colour tells it; plain text has no class.
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub enum Syntax {
        /// A word the language reserves.
        Keyword,
        /// An operator.
        Operator,
        /// A string or character literal.
        String,
        /// A number.
        Number,
        /// A named constant or a built-in value.
        Constant,
        /// A comment.
        Comment,
        /// The name of a function or a method.
        Function,
        /// The name of a type, a class or a module.
        Type,
        /// A variable or a parameter.
        Variable,
        /// A markup tag.
        Tag,
        /// An attribute or a property name.
        Attribute,
    }
}

impl Palette {
    /// The ink of code of class `syntax`.
    pub const fn syntax(&self, syntax: Syntax) -> Rgb {
        let (dark, light) = match syntax {
            Syntax::Keyword | Syntax::Operator => (0xFF7B72, 0xCF222E),
            Syntax::String => (0xA5D6FF, 0x0A3069),
            Syntax::Number | Syntax::Constant | Syntax::Attribute => (0x79C0FF, 0x0550AE),
            Syntax::Comment => (0x8B949E, 0x6E7781),
            Syntax::Function => (0xD2A8FF, 0x8250DF),
            Syntax::Type | Syntax::Variable => (0xFFA657, 0x953800),
            Syntax::Tag => (0x7EE787, 0x116329),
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
    fn every_class_has_an_ink_in_both_schemes_apart_from_the_other() {
        for syntax in Syntax::ALL {
            assert_ne!(Palette::new(Scheme::Dark).syntax(syntax), Palette::new(Scheme::Light).syntax(syntax));
        }
    }
}
