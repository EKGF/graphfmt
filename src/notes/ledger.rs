//! [`NoteLedger`] — which comments became notes.

use {
    crate::FormatError,
    futures_util::TryStreamExt,
    rdf_structural_model::GraphName,
    sort_governor::{SortOutput, SortSession, SortSpec, SorterHandle},
};

/// A comment that became a `skos:editorialNote`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditorialNote {
    line:    u64,
    graph:   String,
    subject: String,
    text:    String,
    is_new:  bool,
}

impl EditorialNote {
    /// The property of a note.
    pub const PROPERTY: &str =
        "http://www.w3.org/2004/02/skos/core#editorialNote";

    /// The line of the comment in the source.
    #[must_use]
    pub const fn line(&self) -> u64 { self.line }

    /// The graph that the note is in: its IRI, or its label in the source
    /// after `_:`. Nothing for the default graph.
    #[must_use]
    pub fn graph(&self) -> Option<&str> {
        Some(self.graph.as_str()).filter(|graph| !graph.is_empty())
    }

    /// The IRI that the note is about.
    #[must_use]
    pub fn subject(&self) -> &str { &self.subject }

    /// The text of the note.
    #[must_use]
    pub fn text(&self) -> &str { &self.text }

    /// Whether the note is a new statement. If not, the document says the
    /// same already.
    #[must_use]
    pub const fn is_new(&self) -> bool { self.is_new }
}

/// Equal notes come together, one that the source has as a statement first,
/// and then in the order of the source.
type Key = (String, String, String, Option<u64>);
/// The graph, the subject and the text, and the line and offset of a comment.
type Row = (String, String, String, Option<(u64, u64)>);
/// The line, the graph, the subject, the text and whether it is new.
type Found = (u64, String, String, String, bool);

/// Collects the notes in the source and those that comments became, on disk
/// when there are many.
pub(super) struct NoteLedger {
    sorter:    SorterHandle,
    rows:      Option<SortSession<Key, Row>>,
    /// How many notes were comments.
    converted: u64,
}

impl NoteLedger {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 128;

    pub(super) const fn new(sorter: SorterHandle) -> Self {
        Self { sorter, rows: None, converted: 0 }
    }

    /// Add a note. `place` is the line and the offset of the comment that
    /// became it, or nothing if the source has it as a statement.
    pub(super) async fn add(
        &mut self,
        graph: &GraphName,
        subject: &str,
        text: &str,
        place: Option<(u64, u64)>,
    ) -> Result<(), FormatError> {
        if self.rows.is_none() {
            let spec = SortSpec::new(0, 0).labelled("notes");
            let batch = self.sorter.submit(spec).await?;
            self.rows = Some(batch.into_session(false));
        }
        self.converted += u64::from(place.is_some());
        let graph = match graph {
            // An empty IRI has no scheme, so no graph is called that.
            GraphName::Default => String::new(),
            GraphName::Iri(iri) => iri.as_str().to_owned(),
            GraphName::BlankNode(node) => format!("_:{}", node.label()),
            GraphName::Extension(never) => match *never {},
        };
        let (subject, text) = (subject.to_owned(), text.to_owned());
        let bytes =
            2 * (graph.len() + subject.len() + text.len()) + Self::OVERHEAD;
        let offset = place.map(|(_, offset)| offset);
        let key = (
            graph.clone(),
            subject.clone(),
            text.clone(),
            offset,
        );
        if let Some(rows) = &mut self.rows {
            let row = (graph, subject, text, place);
            rows.push_with_size(key, row, bytes).await?;
        }
        Ok(())
    }

    /// The comments that became notes, in the order of the source.
    pub(super) async fn close(self) -> Result<EditorialNotes, FormatError> {
        let Some(mut rows) = self.rows.filter(|_| self.converted > 0) else {
            return Ok(EditorialNotes(None));
        };
        let spec = SortSpec::new(0, 0).labelled("converted comments");
        let batch = self.sorter.submit(spec).await?;
        let mut found: SortSession<u64, Found> = batch.into_session(false);
        let mut sorted = rows.finish().await?;
        let mut last: Option<(String, String, String)> = None;
        while let Some((graph, subject, text, place)) =
            sorted.try_next().await?
        {
            let note = (graph, subject, text);
            let is_new = last.as_ref() != Some(&note);
            if let Some((line, offset)) = place {
                let (graph, subject, text) = note.clone();
                let bytes =
                    graph.len() + subject.len() + text.len() + Self::OVERHEAD;
                let row = (line, graph, subject, text, is_new);
                found.push_with_size(offset, row, bytes).await?;
            }
            last = Some(note);
        }
        sorted.close().await?;
        Ok(EditorialNotes(Some(found.finish().await?)))
    }
}

/// The comments that became notes, in the order of the source.
pub struct EditorialNotes(Option<SortOutput<Found>>);

impl EditorialNotes {
    /// No comment became a note.
    pub(crate) const NONE: Self = Self(None);

    /// The next one.
    ///
    /// # Errors
    ///
    /// [`FormatError`] if a temporary file cannot be read.
    pub async fn next(&mut self) -> Result<Option<EditorialNote>, FormatError> {
        let Some(notes) = &mut self.0 else {
            return Ok(None);
        };
        let Some(note) = notes.try_next().await? else {
            notes.close().await?;
            self.0 = None;
            return Ok(None);
        };
        let (line, graph, subject, text, is_new) = note;
        Ok(Some(EditorialNote {
            line,
            graph,
            subject,
            text,
            is_new,
        }))
    }
}
