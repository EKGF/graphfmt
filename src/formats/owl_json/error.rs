//! The errors of OWL/JSON, and their exit codes.

use {
    crate::{ExitCode, FormatError},
    owl_json_codec::{
        ConstructFault,
        DocumentError,
        ErrorKind,
        JsonPath,
        ReadError,
        WriteError,
    },
    std::fmt,
};

/// The key of a rule in SWRL, as OWL/XML calls it. It is no axiom of OWL 2.
const RULE: &str = "DLSafeRule";

/// Why the source could not be read, and where.
pub(super) fn unreadable(error: ReadError) -> FormatError {
    let position = error.document().map(DocumentError::position);
    match (
        error.document().map(DocumentError::kind),
        position,
    ) {
        (
            Some(ErrorKind::Construct(ConstructFault::Unknown(name))),
            Some(position),
        ) if &**name == RULE => FormatError::Rule { position },
        (Some(ErrorKind::GraphsNotAccepted), Some(position)) => {
            FormatError::OntologyGraphs { position }
        },
        _ => FormatError::Read { error: error.into(), position },
    }
}

/// The exit code for an error of the reader.
pub(crate) fn exit_code(error: &ReadError) -> ExitCode {
    match error {
        ReadError::Io(_) => ExitCode::Io,
        ReadError::Document(error)
            if matches!(error.kind(), ErrorKind::Limit(_)) =>
        {
            ExitCode::Budget
        },
        _ => ExitCode::Parse,
    }
}

/// The exit code for an error of the writer.
pub(crate) const fn write_exit_code(error: &WriteError) -> ExitCode {
    match error {
        WriteError::Io(_) => ExitCode::Io,
        _ => ExitCode::Form,
    }
}

/// Says what is wrong, with the place in the JSON value and the code of the
/// specification. The line is not repeated: every message starts with it.
pub(crate) struct Explained<'a>(pub(crate) &'a ReadError);

impl Explained<'_> {
    /// How many steps of a long path are written at each of its ends.
    const STEPS: usize = 4;

    /// The place in the JSON value. The middle of a long path is left out,
    /// because a value can be in more than a hundred others.
    fn write_path(path: &JsonPath, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let steps = path.segments();
        if steps.len() <= 2 * Self::STEPS {
            return write!(f, "{path}: ");
        }
        let (first, last) = (
            &steps[..Self::STEPS],
            &steps[steps.len() - Self::STEPS..],
        );
        f.write_str("$")?;
        first.iter().try_for_each(|step| write!(f, "{step}"))?;
        f.write_str(" ... ")?;
        last.iter().try_for_each(|step| write!(f, "{step}"))?;
        f.write_str(": ")
    }
}

impl fmt::Display for Explained<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            ReadError::Document(error) => {
                if !error.path().segments().is_empty() {
                    Self::write_path(error.path(), f)?;
                }
                write!(f, "{} ({})", error.kind(), error.code())
            },
            ReadError::Io(error) => error.fmt(f),
            other => other.fmt(f),
        }
    }
}
