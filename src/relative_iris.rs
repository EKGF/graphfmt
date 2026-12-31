//! [`RelativeIris`] — the two meanings of a relative IRI in OWL/XML.

use {clap::ValueEnum, owl_xml_codec::RelativeIris as Reading};

/// What the relative IRIs of a document in OWL/XML mean. The W3C and the OWL
/// API do not agree about all of them, and files are written for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum RelativeIris {
    /// What Protégé, ROBOT and other programs with the OWL API read: the text
    /// of the base, and the text of the IRI after it
    OwlApi,
    /// What the recommendation of the W3C says
    W3c,
}

impl RelativeIris {
    pub(crate) const fn reading(self) -> Reading {
        match self {
            Self::OwlApi => Reading::OwlApi,
            Self::W3c => Reading::W3c,
        }
    }
}

/// How a person says what relative IRIs mean, for the end of a message.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ChoiceAdvice {
    /// If nobody knows it.
    pub(crate) either: &'static str,
    /// If the comment of the OWL API decided, and that does not work.
    pub(crate) w3c:    &'static str,
}

impl ChoiceAdvice {
    /// On the command line.
    pub(crate) const COMMAND: Self = Self {
        either: "; choose with --relative-iris owl-api or --relative-iris w3c",
        w3c:    "; to read it by the standard, use --relative-iris w3c",
    };
    /// In an editor.
    #[cfg(feature = "lsp")]
    pub(crate) const EDITOR: Self = Self {
        either: "; choose with the setting graphfmt.relativeIris",
        w3c:    "; to read it by the standard, set graphfmt.relativeIris to \
                 w3c",
    };
}
