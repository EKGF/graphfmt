//! [`Contexts`] — reads the context of a document, and the local copies of
//! those that it only has the address of.

use {
    super::{
        aliases::Aliases,
        error::{ContextError, ContextProblem},
        reading::{Imports, Known, Reading, Step},
        tokens::Tokens,
    },
    crate::{
        FormatBudget,
        FormatError,
        ProjectPrefixes,
        SourceError,
        formats::store::Store,
    },
    async_fs_io::AsyncFile,
    iri_rfc3987::{Iri, IriRef},
    rdf_jsonld_codec::JsonToken,
    std::{
        path::{Path, PathBuf},
        pin::Pin,
    },
    tokio::io::AsyncRead,
};

/// Reads contexts. Nothing is ever fetched: a context with an address counts
/// if a `.namespaces` file has a line for it.
pub(super) struct Contexts<'a> {
    project: &'a ProjectPrefixes,
    budget:  &'a FormatBudget,
    /// How many copies may still be read. Copies that name each other more
    /// than once could go on for ever.
    left:    usize,
}

/// The copy that is being read, and those that led to it.
#[derive(Clone, Copy)]
struct Trail<'a> {
    iri:    &'a Iri<String>,
    before: Option<&'a Self>,
}

impl Trail<'_> {
    /// Deeper than any real context goes.
    const DEEPEST: usize = 16;

    /// Whether `iri` leads back to where it came from, or too deep.
    fn is_endless(&self, iri: &Iri<String>) -> bool {
        let steps = std::iter::successors(Some(self), |it| it.before);
        steps
            .enumerate()
            .any(|(depth, it)| it.iri == iri || depth + 1 >= Self::DEEPEST)
    }
}

type Following<'a> =
    Pin<Box<dyn Future<Output = Result<Known, FormatError>> + Send + 'a>>;

impl<'a> Contexts<'a> {
    /// More than any real document needs.
    const MOST: usize = 256;

    pub(super) const fn new(
        project: &'a ProjectPrefixes,
        budget: &'a FormatBudget,
    ) -> Self {
        Self { project, budget, left: Self::MOST }
    }

    /// The names that the document in `source` has for keywords.
    pub(super) async fn aliases(
        &mut self,
        source: &mut Store,
    ) -> Result<Aliases, FormatError> {
        let tokens = Tokens::new(source.read().await?, self.budget);
        let reading = Reading::default();
        let Some(mut reading) = self.read(tokens, reading, None).await? else {
            return Ok(Aliases::default());
        };
        if let Some(imports) = reading.missed() {
            let tokens = Tokens::new(source.read().await?, self.budget);
            let again = Reading::new(Known::default(), imports);
            reading = self.read(tokens, again, None).await?.unwrap_or_default();
        }
        Ok(reading.known.into_aliases())
    }

    /// Read `tokens` up to the end of the `@context` at the top, if there is
    /// one.
    async fn read<R: AsyncRead + Unpin + Send>(
        &mut self,
        mut tokens: Tokens<R>,
        mut reading: Reading,
        trail: Option<&Trail<'_>>,
    ) -> Result<Option<Reading>, FormatError> {
        let mut depth = 0_usize;
        let mut is_context = false;
        while let Some(placed) = tokens.next().await? {
            let token = placed.token;
            if is_context {
                if let Step::Follow(iri) = reading.add(token) {
                    let known = std::mem::take(&mut reading.known);
                    reading.known = self.follow(&iri, known, trail).await?;
                }
                if reading.is_done() {
                    return Ok(Some(reading));
                }
                continue;
            }
            match token {
                JsonToken::StartArray if depth == 0 => break,
                JsonToken::StartObject | JsonToken::StartArray => depth += 1,
                JsonToken::End => depth -= 1,
                JsonToken::Name(name) => {
                    is_context = depth == 1 && name.value() == "@context";
                },
                _ => {},
            }
        }
        Ok(None)
    }

    /// Read the context with the address `reference` on top of what is
    /// `known`.
    fn follow<'s>(
        &'s mut self,
        reference: &'s str,
        known: Known,
        trail: Option<&'s Trail<'_>>,
    ) -> Following<'s> {
        Box::pin(async move {
            let Some(iri) = Self::resolve(reference, trail) else {
                return Ok(known.forget());
            };
            if trail.is_some_and(|it| it.is_endless(&iri)) {
                return Ok(known.forget());
            }
            let Some(path) = self.project.context(iri.as_str()) else {
                return Ok(known.forget());
            };
            if self.left == 0 {
                return Ok(known.forget());
            }
            self.left -= 1;
            let trail = Trail { iri: &iri, before: trail };
            self.copy(&path, known, &trail)
                .await
                .map_err(|error| Self::explain(error, &iri, path))
        })
    }

    /// The whole address. The one of the document itself is not known.
    fn resolve(
        reference: &str,
        trail: Option<&Trail<'_>>,
    ) -> Option<Iri<String>> {
        match trail {
            Some(trail) => {
                let reference = IriRef::parse(reference).ok()?;
                reference.resolve_against(trail.iri).ok()
            },
            None => Iri::parse_owned(reference.to_owned()).ok(),
        }
    }

    /// Read the copy at `path`.
    async fn copy(
        &mut self,
        path: &Path,
        known: Known,
        trail: &Trail<'_>,
    ) -> Result<Known, FormatError> {
        let reading = Reading::new(known.clone(), Imports::default());
        let tokens = Tokens::new(Self::open(path).await?, self.budget);
        let reading = self.read(tokens, reading, Some(trail)).await?;
        let Some(mut reading) = reading else {
            let problem = ContextProblem::NoContext { file: path.to_owned() };
            return Err(Self::unusable(
                trail.iri,
                path.to_owned(),
                problem,
            ));
        };
        if let Some(imports) = reading.missed() {
            let tokens = Tokens::new(Self::open(path).await?, self.budget);
            let again = Reading::new(known, imports);
            let again = self.read(tokens, again, Some(trail)).await?;
            reading = again.unwrap_or_default();
        }
        Ok(reading.known)
    }

    async fn open(path: &Path) -> Result<AsyncFile, FormatError> {
        Ok(AsyncFile::open(path).await?)
    }

    /// An error in the copy itself says so. One in a copy that it leads to
    /// says that already.
    fn explain(
        error: FormatError,
        iri: &Iri<String>,
        path: PathBuf,
    ) -> FormatError {
        let problem = match error {
            FormatError::Read {
                error: SourceError::JsonLd(error),
                position,
            } => ContextProblem::Json { file: path.clone(), error, position },
            FormatError::Scratch(error) => ContextProblem::File(error),
            other => return other,
        };
        Self::unusable(iri, path, problem)
    }

    fn unusable(
        iri: &Iri<String>,
        file: PathBuf,
        problem: ContextProblem,
    ) -> FormatError {
        let iri = iri.as_str().to_owned();
        Box::new(ContextError { iri, file, problem }).into()
    }
}
