//! The exit codes of the ordering stage.

use {crate::ExitCode, owl_canonical_form::OrderingError};

/// The exit code for an error of the ordering stage.
pub(crate) const fn exit_code(error: &OrderingError) -> ExitCode {
    match error {
        error if error.is_budget() => ExitCode::Budget,
        OrderingError::Sort(_) => ExitCode::Io,
        _ => ExitCode::Form,
    }
}
