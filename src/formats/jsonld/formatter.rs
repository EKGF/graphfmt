//! [`JsonLdFormatter`] — formats JSON-LD.

use {
    super::{
        aliases::Aliases,
        arranger::Arranger,
        contexts::Contexts,
        digest::Digest,
        draft::JsonLdDraft,
        log::Log,
        record::Span,
        tokens::Tokens,
        walk::Walk,
    },
    crate::{
        DocumentSink,
        FormatBudget,
        FormatError,
        ProjectPrefixes,
        formats::store::Store,
    },
    rdf_jsonld_codec::{DecodeError, JsonLayout, JsonToken},
    sort_governor::SorterHandle,
    std::path::PathBuf,
    tokio::io::AsyncRead,
};

/// Formats JSON-LD in the shape that the author gave it.
pub(crate) struct JsonLdFormatter {
    sorter:    SorterHandle,
    scratch:   PathBuf,
    budget:    FormatBudget,
    log_bytes: usize,
}

impl JsonLdFormatter {
    /// The tokens that may stay in memory.
    const LOG_BYTES: usize = 1024 * 1024;
    /// The text that may wait before it is stored.
    const TEXT_BYTES: usize = 64 * 1024;

    /// A formatter that keeps long documents in the folder `scratch`.
    pub(crate) const fn new(
        sorter: SorterHandle,
        scratch: PathBuf,
        budget: FormatBudget,
    ) -> Self {
        Self {
            sorter,
            scratch,
            budget,
            log_bytes: Self::LOG_BYTES,
        }
    }

    /// Keep fewer tokens in memory.
    #[cfg(test)]
    pub(super) const fn with_log_bytes(mut self, bytes: usize) -> Self {
        self.log_bytes = bytes;
        self
    }

    /// Write the document in `source` to `sink`. Nothing is written before it
    /// is certain that the new document says the same. If `needs_keyword`, a
    /// document without a keyword of JSON-LD is refused. The `project` knows
    /// the local copies of contexts.
    pub(crate) async fn format(
        &self,
        source: impl AsyncRead + Unpin + Send,
        project: &ProjectPrefixes,
        needs_keyword: bool,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let source = self.stored(source).await?;
        self.arrange_stored(source, project, needs_keyword, sink)
            .await
    }

    /// A place for a new document that is not in the layout yet.
    pub(crate) fn into_draft(self) -> JsonLdDraft {
        let text = Store::new(&self.scratch);
        JsonLdDraft::new(self, text)
    }

    /// As [`Self::format`], for a document that is stored already.
    pub(super) async fn arrange_stored(
        &self,
        mut source: Store,
        project: &ProjectPrefixes,
        needs_keyword: bool,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let mut contexts = Contexts::new(project, &self.budget);
        let aliases = contexts.aliases(&mut source).await?;
        let mut before = Digest::new(&aliases);
        let (log, whole) = self
            .arrange(&mut source, &aliases, needs_keyword, |token| {
                before.add(token);
            })
            .await?;

        let mut result =
            self.lay_out(Walk::new(log.read().await?, whole)).await?;
        let mut after = Digest::new(&aliases);
        let mut tokens = Tokens::new(result.read().await?, &self.budget);
        while let Some(placed) = tokens.next().await? {
            after.add(&placed.token);
        }
        if before.finish() != after.finish() {
            return Err(FormatError::Changed { position: None });
        }
        result.send(sink).await
    }

    async fn stored(
        &self,
        source: impl AsyncRead + Unpin + Send,
    ) -> Result<Store, FormatError> {
        Store::filled(&self.scratch, source, |error| {
            DecodeError::Io(error).into()
        })
        .await
    }

    /// Put the document in its new order. Returns where it is in the log.
    /// `see` gets every token in the old order.
    async fn arrange(
        &self,
        source: &mut Store,
        aliases: &Aliases,
        needs_keyword: bool,
        mut see: impl FnMut(&JsonToken),
    ) -> Result<(Log, Span), FormatError> {
        let mut tokens = Tokens::new(source.read().await?, &self.budget);
        let log = Log::new(self.scratch.clone(), self.log_bytes);
        let most = self.budget.name_bytes();
        let mut arranger = Arranger::new(log, &self.sorter, aliases, most);
        while let Some(placed) = tokens.next().await? {
            see(&placed.token);
            arranger.add(placed).await?;
        }
        arranger.finish(needs_keyword)
    }

    async fn lay_out(&self, mut walk: Walk) -> Result<Store, FormatError> {
        let mut result = Store::new(&self.scratch);
        let mut layout = JsonLayout::new().with_invisible_as_codes();
        while let Some(token) = walk.next().await? {
            layout.put(token);
            if layout.len() >= Self::TEXT_BYTES {
                result.push(layout.take().as_bytes()).await?;
            }
        }
        result.push(layout.take().as_bytes()).await?;
        result.push(b"\n").await?;
        Ok(result)
    }

    /// Find the first error for which [`Self::format`] refuses the document in
    /// `source`, and write nothing. The names of keywords make no difference
    /// for that.
    pub(crate) async fn check(
        &self,
        source: impl AsyncRead + Unpin + Send,
    ) -> Result<(), FormatError> {
        let mut source = self.stored(source).await?;
        let aliases = Aliases::default();
        self.arrange(&mut source, &aliases, false, |_| {}).await?;
        Ok(())
    }
}
