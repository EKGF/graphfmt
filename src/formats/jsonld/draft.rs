//! [`JsonLdDraft`] — a new document that is not in its layout yet.

use {
    super::JsonLdFormatter,
    crate::{
        DocumentSink,
        FormatError,
        ProjectPrefixes,
        formats::store::Store,
    },
    std::io,
};

/// Takes a document from [`JsonLdWriter`](super::JsonLdWriter), and puts it in
/// the layout for JSON-LD. So formatting the new file changes nothing.
pub(crate) struct JsonLdDraft {
    formatter: JsonLdFormatter,
    text:      Store,
}

impl JsonLdDraft {
    pub(super) const fn new(formatter: JsonLdFormatter, text: Store) -> Self {
        Self { formatter, text }
    }

    /// Write the document in its layout to `sink`.
    pub(crate) async fn finish(
        self,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let Self { formatter, text } = self;
        // Its context has only prefixes, and no address.
        let project = ProjectPrefixes::default();
        let work = formatter.arrange_stored(text, &project, false, sink);
        // Nobody has seen the draft, so a place in it says nothing.
        work.await.map_err(FormatError::without_position)
    }
}

impl DocumentSink for JsonLdDraft {
    async fn write(&mut self, part: &[u8]) -> io::Result<()> {
        self.text.push(part).await.map_err(io::Error::other)
    }
}
