//! [`Copies`] — gives the reader the local copies of contexts.

use {
    super::super::{copy::LocalCopy, error::ContextError},
    crate::{FormatBudget, ProjectPrefixes},
    async_fs_io::AsyncFile,
    iri_rfc3987::Iri,
    rdf_jsonld_codec::{
        ContextCacheLimits,
        ContextLimits,
        ContextResolver,
        DocumentLoader,
        DocumentRequest,
        LoadRefusal,
        RemoteDocument,
    },
    std::{
        num::NonZeroUsize,
        sync::{Arc, Mutex, PoisonError},
    },
};

/// Finds the contexts that a document has only the address of. Nothing is
/// fetched: each needs a line in a `.namespaces` file.
#[derive(Clone)]
pub(super) struct Copies {
    project: ProjectPrefixes,
    budget:  FormatBudget,
    refused: Refused,
}

/// Why a context was not given. The reader keeps only the text of it.
#[derive(Clone, Default)]
pub(super) struct Refused(Arc<Mutex<Option<ContextError>>>);

impl Refused {
    pub(super) fn take(&self) -> Option<ContextError> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).take()
    }

    fn set(&self, error: ContextError) -> LoadRefusal {
        let refusal = LoadRefusal::new(error.to_string());
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(error);
        refusal
    }
}

impl Copies {
    /// The longest copy.
    const BYTES: NonZeroUsize = NonZeroUsize::new(16 * 1024 * 1024).unwrap();
    /// More than any real document needs.
    const MOST: NonZeroUsize = NonZeroUsize::new(256).unwrap();

    pub(super) fn new(project: &ProjectPrefixes, budget: FormatBudget) -> Self {
        let refused = Refused::default();
        Self { project: project.clone(), budget, refused }
    }

    /// What the reader takes, and where it puts the reason if there is no
    /// context.
    pub(super) fn into_resolver(self) -> (ContextResolver<Self>, Refused) {
        let refused = self.refused.clone();
        let limits = ContextLimits::new(Self::BYTES, Self::MOST);
        let cache = ContextCacheLimits::new(Self::MOST, Self::BYTES);
        (ContextResolver::new(self, limits, cache), refused)
    }

    async fn open(&self, iri: &Iri<String>) -> Result<AsyncFile, ContextError> {
        let Some(file) = self.project.context(iri.as_str()) else {
            return Err(ContextError::without_copy(iri));
        };
        let copy = LocalCopy::new(iri, &file);
        copy.verify(&self.budget).await?;
        copy.open().await
    }
}

impl DocumentLoader for Copies {
    type Body = AsyncFile;

    async fn load(
        &self,
        request: &DocumentRequest,
    ) -> Result<RemoteDocument<AsyncFile>, LoadRefusal> {
        let iri = request.url();
        match self.open(iri).await {
            Ok(file) => Ok(RemoteDocument::new(iri.clone(), file)),
            Err(error) => Err(self.refused.set(error)),
        }
    }
}
