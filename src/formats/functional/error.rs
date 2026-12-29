//! The errors of the functional-style syntax, and their exit codes.

use {
    crate::{ExitCode, FormatError},
    owl_functional_codec::ReadError,
    rdf_structural_model::DocumentPosition,
};

/// The keyword of a rule in SWRL, which is no axiom of OWL 2.
const RULE: &str = "DLSafeRule";

/// Why the source could not be read, and where.
pub(super) fn unreadable(
    error: ReadError,
    position: Option<DocumentPosition>,
) -> FormatError {
    match (error, position) {
        (ReadError::Unsupported(keyword), Some(position))
            if keyword == RULE =>
        {
            FormatError::Rule { position }
        },
        (error, position) => {
            FormatError::Read { error: error.into(), position }
        },
    }
}

/// The exit code for an error of the reader.
pub(crate) const fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        ReadError::TokenLimit { .. } |
        ReadError::PrefixLimit { .. } |
        ReadError::ClassOperandLimit { .. } |
        ReadError::ClassExpressionLimit { .. } |
        ReadError::IndividualOperandLimit { .. } |
        ReadError::DataPropertyOperandLimit { .. } |
        ReadError::DataRangeLimit { .. } |
        ReadError::ObjectPropertyOperandLimit { .. } |
        ReadError::PropertyChainLimit { .. } |
        ReadError::KeyOperandLimit { .. } |
        ReadError::AnnotationLimit { .. } |
        ReadError::EventLimit { .. } |
        ReadError::CommentLimit { .. } => ExitCode::Budget,
        _ => ExitCode::Parse,
    }
}
