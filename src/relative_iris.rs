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
    /// The name of the option of the command.
    pub(crate) const OPTION: &'static str =
        "--relative-iris owl-api or --relative-iris w3c";
    /// The name of the setting in editors.
    #[cfg(feature = "lsp")]
    pub(crate) const SETTING: &'static str =
        "the setting graphfmt.relativeIris";

    pub(crate) const fn reading(self) -> Reading {
        match self {
            Self::OwlApi => Reading::OwlApi,
            Self::W3c => Reading::W3c,
        }
    }
}
