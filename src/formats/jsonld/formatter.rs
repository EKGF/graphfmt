//! [`JsonLdFormatter`] — formats JSON-LD.

use {
    super::{
        aliases::Aliases,
        arranger::Arranger,
        digest::Digest,
        log::Log,
        tokens::Tokens,
        walk::Walk,
    },
    crate::{DocumentSink, FormatBudget, FormatError, formats::store::Store},
    rdf_jsonld_codec::{DecodeError, JsonLayout},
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
    /// document without a keyword of JSON-LD is refused.
    pub(crate) async fn format(
        &self,
        source: impl AsyncRead + Unpin + Send,
        needs_keyword: bool,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let mut source = Store::filled(&self.scratch, source, |error| {
            DecodeError::Io(error).into()
        })
        .await?;
        let tokens = Tokens::new(source.read().await?, &self.budget);
        let aliases = Aliases::read(tokens).await?;

        let mut tokens = Tokens::new(source.read().await?, &self.budget);
        let mut before = Digest::new(&aliases);
        let log = Log::new(self.scratch.clone(), self.log_bytes);
        let most = self.budget.name_bytes();
        let mut arranger = Arranger::new(log, &self.sorter, &aliases, most);
        while let Some(placed) = tokens.next().await? {
            before.add(&placed.token);
            arranger.add(placed).await?;
        }
        let (log, whole) = arranger.finish(needs_keyword)?;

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

    async fn lay_out(&self, mut walk: Walk) -> Result<Store, FormatError> {
        let mut result = Store::new(&self.scratch);
        let mut layout = JsonLayout::new();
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

    /// Read the document in `source`, and keep nothing.
    #[cfg(feature = "lsp")]
    pub(crate) async fn check(
        source: impl AsyncRead + Unpin + Send,
        budget: &FormatBudget,
    ) -> Result<(), FormatError> {
        let mut tokens = Tokens::new(source, budget);
        while tokens.next().await?.is_some() {}
        Ok(())
    }
}
