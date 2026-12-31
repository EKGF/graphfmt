//! [`WiderForm`] — what the OWL API writes and the W3C grammar does not have.

use {owl_manchester_codec::GrammarDeviation, std::fmt};

/// A form of the OWL API, and so of Protégé and ROBOT, that the grammar of the
/// W3C does not have.
///
/// All of them are refused, and this is the one place that decides so. The
/// reader of the codec reads them if it is asked to; its writer has no such
/// form.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WiderForm {
    /// `Class: ex:Pot and ex:Red`.
    ClassExpressionFrame,
    /// `ObjectProperty: inverse (ex:pours)`.
    InversePropertyFrame,
    /// Annotations between `Class:` and the name, which are those of the
    /// declaration.
    AnnotatedDeclaration,
    /// `HasKey: ex:street, ex:number`.
    KeyCommas,
}

impl From<GrammarDeviation> for WiderForm {
    fn from(construct: GrammarDeviation) -> Self {
        match construct {
            GrammarDeviation::ClassExpressionFrame => {
                Self::ClassExpressionFrame
            },
            GrammarDeviation::InversePropertyFrame => {
                Self::InversePropertyFrame
            },
            GrammarDeviation::AnnotationsBeforeName => {
                Self::AnnotatedDeclaration
            },
            GrammarDeviation::KeyCommas => Self::KeyCommas,
        }
    }
}

impl fmt::Display for WiderForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ClassExpressionFrame => {
                "a class expression after `Class:`; the standard has only a \
                 name there"
            },
            Self::InversePropertyFrame => {
                "an inverse property after `ObjectProperty:`; the standard has \
                 only a name there"
            },
            Self::AnnotatedDeclaration => {
                "annotations before the name of a frame; the standard has none \
                 there"
            },
            Self::KeyCommas => {
                "a comma in `HasKey:`; the standard has only spaces there"
            },
        })
    }
}
