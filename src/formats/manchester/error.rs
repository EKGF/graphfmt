//! The errors of the Manchester syntax, and their exit codes.

use {
    crate::{ExitCode, FormatError, formats::ontology::ShownNames},
    owl_manchester_codec::{
        ParseError,
        ReadError,
        ReadFailure,
        RenderError,
        ReportedName,
        WriteError,
    },
};

/// The keyword of a rule in SWRL, which is no axiom of OWL 2.
const RULE: &str = "Rule:";

/// What the reader found, as an error of this crate.
pub(super) trait Unreadable {
    /// The error, with its names as the document writes them.
    fn into_error(self, names: &mut ShownNames) -> FormatError;
}

impl Unreadable for ReadFailure {
    fn into_error(self, names: &mut ShownNames) -> FormatError {
        let Self { error, position } = self;
        let Some(place) = position else {
            return FormatError::Read { error: error.into(), position };
        };
        let mut show = |name: &ReportedName| {
            name.iri()
                .map_or_else(|| name.to_string(), |iri| names.show(iri))
                .into_boxed_str()
        };
        match &error {
            ReadError::Unsupported { keyword, .. } if keyword == RULE => {
                FormatError::Rule { position: place }
            },
            ReadError::OwlApiForm { construct, .. } => {
                FormatError::WiderForm {
                    form:     (*construct).into(),
                    position: place,
                }
            },
            ReadError::UnresolvedPropertyRole { property, .. } |
            ReadError::ClassExpression {
                error: ParseError::UnresolvedProperty { property, .. },
                ..
            } |
            ReadError::DataRange {
                error: ParseError::UnresolvedProperty { property, .. },
                ..
            } => {
                FormatError::UndeclaredProperty {
                    property: show(property),
                    position: place,
                }
            },
            ReadError::AmbiguousPropertyRole { property, .. } |
            ReadError::ClassExpression {
                error: ParseError::AmbiguousProperty { property, .. },
                ..
            } |
            ReadError::DataRange {
                error: ParseError::AmbiguousProperty { property, .. },
                ..
            } => {
                FormatError::PropertyOfTwoKinds {
                    property: show(property),
                    position: place,
                }
            },
            _ => FormatError::Read { error: error.into(), position },
        }
    }
}

/// The exit code for an error of the reader.
pub(crate) const fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        ReadError::TokenLimit { .. } |
        ReadError::PrefixLimit { .. } |
        ReadError::AnnotationDepthLimit { .. } |
        ReadError::AxiomOperandLimit { .. } |
        ReadError::CommentLimit { .. } |
        ReadError::EventLimit { .. } |
        ReadError::DeclaredPropertiesLimit { .. } |
        ReadError::ClassExpression {
            error:
                ParseError::InputLimit { .. } |
                ParseError::IriLimit { .. } |
                ParseError::DepthLimit { .. } |
                ParseError::ExpandedLimit { .. },
            ..
        } |
        ReadError::DataRange {
            error:
                ParseError::InputLimit { .. } |
                ParseError::IriLimit { .. } |
                ParseError::DepthLimit { .. } |
                ParseError::ExpandedLimit { .. },
            ..
        } => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}

/// The exit code for an error of the writer.
pub(crate) const fn write_exit_code(error: &WriteError) -> ExitCode {
    match error {
        WriteError::Io(_) => ExitCode::Io,
        WriteError::Render(
            RenderError::OutputLimit { .. } |
            RenderError::IriLimit { .. } |
            RenderError::DepthLimit { .. },
        ) => ExitCode::Budget,
        _ => ExitCode::Form,
    }
}
