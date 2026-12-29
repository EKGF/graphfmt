//! [`Documents`] — the documents that are open in the editor.

use {
    super::{
        document::{Document, Snapshot},
        failure::Failure,
        position::Encoding,
    },
    async_lsp::lsp_types::{
        DidChangeTextDocumentParams,
        TextDocumentItem,
        Url,
    },
    std::collections::BTreeMap,
};

/// The documents that are open in the editor.
pub(super) struct Documents {
    // bounded: by what a person has open, and the texts by `MAX_BYTES`.
    open:                BTreeMap<Url, Document>,
    pub(super) encoding: Encoding,
}

impl Documents {
    /// The bytes that all texts may take together.
    const MAX_BYTES: usize = 64 * 1024 * 1024;

    pub(super) const fn new() -> Self {
        Self {
            open:     BTreeMap::new(),
            encoding: Encoding::Utf16,
        }
    }

    /// The bytes that are left if the document `except` takes none.
    fn room(&self, except: &Url) -> usize {
        let others = self.open.iter().filter(|(uri, _)| *uri != except);
        let taken: usize = others.map(|(_, document)| document.size()).sum();
        Self::MAX_BYTES.saturating_sub(taken)
    }

    pub(super) fn open(&mut self, item: TextDocumentItem) -> &mut Document {
        let uri = item.uri.clone();
        let document = Document::open(item, self.room(&uri));
        if let Some(mut last) = self.open.remove(&uri) {
            last.stop();
        }
        self.open.entry(uri).or_insert(document)
    }

    /// Change a document. There is none if it is not open.
    pub(super) fn change(
        &mut self,
        params: DidChangeTextDocumentParams,
    ) -> Option<&mut Document> {
        let uri = params.text_document.uri;
        let room = self.room(&uri);
        let document = self.open.get_mut(&uri)?;
        let version = params.text_document.version;
        let changes = params.content_changes;
        document.change(version, changes, self.encoding, room);
        Some(document)
    }

    pub(super) fn close(&mut self, uri: &Url) -> Option<Document> {
        let mut document = self.open.remove(uri)?;
        document.stop();
        Some(document)
    }

    pub(super) fn get(&self, uri: &Url) -> Option<&Document> {
        self.open.get(uri)
    }

    pub(super) fn get_mut(&mut self, uri: &Url) -> Option<&mut Document> {
        self.open.get_mut(uri)
    }

    pub(super) fn all_mut(
        &mut self,
    ) -> impl Iterator<Item = (&Url, &mut Document)> {
        self.open.iter_mut()
    }

    /// The current version of a document, unless graphfmt leaves it alone.
    pub(super) fn snapshot(
        &self,
        uri: &Url,
    ) -> Result<Option<Snapshot>, Failure> {
        let document = self.get(uri).ok_or(Failure::NotOpen)?;
        Ok(document.snapshot()?)
    }
}
