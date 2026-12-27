//! [`LocalCopy`] — the local copy of a context.

use {
    super::{
        error::{ContextError, ContextProblem},
        tokens::Tokens,
    },
    crate::{FormatBudget, FormatError, SourceError},
    async_fs_io::AsyncFile,
    iri_rfc3987::Iri,
    rdf_jsonld_codec::JsonToken,
    std::path::Path,
};

/// The file that a line of a `.namespaces` file names for a context.
#[derive(Debug, Clone, Copy)]
pub(super) struct LocalCopy<'a> {
    iri:  &'a Iri<String>,
    file: &'a Path,
}

impl<'a> LocalCopy<'a> {
    pub(super) const fn new(iri: &'a Iri<String>, file: &'a Path) -> Self {
        Self { iri, file }
    }

    pub(super) async fn open(self) -> Result<AsyncFile, ContextError> {
        let opened = AsyncFile::open(self.file).await;
        opened.map_err(|error| self.refused(ContextProblem::File(error)))
    }

    /// Read all of it, to see that it is JSON and has a context.
    pub(super) async fn verify(
        self,
        budget: &FormatBudget,
    ) -> Result<(), ContextError> {
        let mut tokens = Tokens::new(self.open().await?, budget);
        let mut depth = 0_usize;
        let mut is_object = false;
        let mut has_context = false;
        loop {
            let token = match tokens.decode().await {
                Ok(Some(placed)) => placed.token,
                Ok(None) if has_context => return Ok(()),
                Ok(None) => return Err(self.without_context()),
                Err(error) => {
                    let position = tokens.error_position();
                    let file = self.file.to_owned();
                    let problem =
                        ContextProblem::Json { file, error, position };
                    return Err(self.refused(problem));
                },
            };
            match token {
                JsonToken::StartObject | JsonToken::StartArray => {
                    is_object |=
                        depth == 0 && matches!(token, JsonToken::StartObject);
                    depth += 1;
                },
                JsonToken::End => depth -= 1,
                JsonToken::Name(name) => {
                    has_context |=
                        depth == 1 && is_object && name.value() == "@context";
                },
                _ => {},
            }
        }
    }

    pub(super) fn without_context(self) -> ContextError {
        self.refused(ContextProblem::NoContext { file: self.file.to_owned() })
    }

    pub(super) fn refused(self, problem: ContextProblem) -> ContextError {
        let iri = self.iri.as_str().to_owned();
        ContextError { iri, problem: Box::new(problem) }
    }

    /// An error in the copy itself says so. One in a copy that it leads to
    /// says that already.
    pub(super) fn explain(self, error: FormatError) -> FormatError {
        match error {
            FormatError::Read {
                error: SourceError::JsonLd(error),
                position,
            } => {
                let file = self.file.to_owned();
                self.refused(ContextProblem::Json { file, error, position })
                    .into()
            },
            other => other,
        }
    }
}
