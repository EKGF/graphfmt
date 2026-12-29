//! [`PreparedDocument`] — a document that is ready to be written.

use {
    super::{
        LeftOutComments,
        body::Body,
        document_comments::DocumentComments,
        lines::{SortedLine, SortedLines},
        loose_comments::LooseComments,
        omissions::Omissions,
        parts::Ordered,
    },
    crate::{
        DirectedComments,
        DocumentSink,
        EditorialNotes,
        FormatError,
        PrefixRename,
        SourceRemark,
        Syntax,
        formats::{
            LinesWriter,
            Output,
            Top,
            TopWriter,
            Writer,
            jsonld::JsonLdFormatter,
        },
        notes::CommentKind,
    },
    iri_namespace::{PrefixBinding, PrefixOrigin, PrefixResolution},
    rdf_canonical_form::{Comment, OrderedGraph},
    rdf_jsonld_codec::IriSchemes,
    rdf_turtle_codec::{PrefixComments, RdfVersion},
    std::path::PathBuf,
};

/// A document that was read and put in order. It tells what is worth knowing
/// before it is written.
pub struct PreparedDocument {
    pub(super) parts:        Ordered,
    pub(super) prefixes:     PrefixResolution,
    pub(super) renames:      Vec<PrefixRename>,
    pub(super) version:      RdfVersion,
    pub(super) omissions:    Omissions,
    // bounded: one of each kind.
    pub(super) remarks:      Vec<SourceRemark>,
    pub(super) comments:     DocumentComments,
    /// How many comments stay.
    pub(super) kept:         u64,
    pub(super) lost:         LeftOutComments,
    pub(super) generated:    LeftOutComments,
    pub(super) notes:        EditorialNotes,
    /// Whether a remark at the top becomes a note about an ontology.
    pub(super) has_ontology: bool,
    pub(super) syntax:       Syntax,
    pub(super) scratch:      PathBuf,
    /// The schemes of the IRIs, for JSON-LD.
    pub(super) schemes:      IriSchemes,
    /// Puts JSON-LD in its layout. The others are written in theirs.
    pub(super) layout:       Option<JsonLdFormatter>,
}

impl PreparedDocument {
    /// The syntax of the new document.
    pub(crate) const fn syntax(&self) -> Syntax { self.syntax }

    /// The prefixes that were chosen, with the namespaces that are almost
    /// equal and the prefixes that are declared twice. The document declares
    /// those that it uses.
    #[must_use]
    pub const fn prefixes(&self) -> &PrefixResolution { &self.prefixes }

    /// The prefixes of the source that a `.namespaces` file replaces.
    #[must_use]
    pub fn renames(&self) -> &[PrefixRename] { &self.renames }

    /// What the source has and the new document does not.
    #[must_use]
    pub const fn omissions(&self) -> Omissions { self.omissions }

    /// What a person should know about the source.
    #[must_use]
    pub fn remarks(&self) -> &[SourceRemark] { &self.remarks }

    /// Take the comments that became notes. This is empty the second time.
    pub const fn take_notes(&mut self) -> EditorialNotes {
        std::mem::replace(&mut self.notes, EditorialNotes::NONE)
    }

    /// The comments that the OWL API generated, if they are left out.
    #[must_use]
    pub const fn generated_comments(&self) -> LeftOutComments { self.generated }

    /// The comments that the syntax of the new document cannot have. XML has
    /// none with `--` in them, and none with some control characters. JSON-LD
    /// has none at all.
    #[must_use]
    pub const fn lost_comments(&self) -> LeftOutComments { self.lost }

    /// The comments of the new document that can look different from what they
    /// say.
    #[must_use]
    pub const fn directed_comments(&self) -> DirectedComments {
        self.comments.carrier.directed()
    }

    /// How many comments stay comments.
    #[must_use]
    pub const fn kept_comments(&self) -> u64 { self.kept }

    /// Refuse to go on if the source has something that would be lost.
    ///
    /// # Errors
    ///
    /// [`FormatError::Omissions`].
    pub const fn refuse_omissions(&self) -> Result<(), FormatError> {
        match self.omissions.first() {
            Some(first) => {
                let omissions = self.omissions;
                Err(FormatError::Omissions { omissions, first })
            },
            None => Ok(()),
        }
    }

    /// Refuse to go on if the new document cannot have some comments. For one
    /// that replaces its source.
    pub(crate) const fn refuse_lost_comments(&self) -> Result<(), FormatError> {
        if self.lost.count() == 0 {
            return Ok(());
        }
        let (lost, syntax) = (self.lost, self.syntax);
        Err(FormatError::ReplacedComments { lost, syntax })
    }

    /// Write the document in canonical form 1. Returns the prefixes that it
    /// uses and that no source declares, so they were generated.
    ///
    /// # Errors
    ///
    /// [`FormatError`]. The sink may then hold a part of the document, which
    /// the caller discards.
    pub async fn write(
        mut self,
        sink: &mut impl DocumentSink,
    ) -> Result<Vec<PrefixBinding>, FormatError> {
        let Some(formatter) = self.layout.take() else {
            return self.write_form(sink).await;
        };
        let mut draft = formatter.into_draft();
        let generated = Box::pin(self.write_form(&mut draft)).await?;
        Box::pin(draft.finish(sink)).await?;
        Ok(generated)
    }

    async fn write_form(
        self,
        sink: &mut impl DocumentSink,
    ) -> Result<Vec<PrefixBinding>, FormatError> {
        let Self { parts, mut comments, .. } = self;
        let mut graph = match parts {
            Ordered::Subjects(graph) => graph,
            Ordered::Lines(lines) => {
                let top = Top::new(self.syntax)
                    .ok_or(FormatError::ReadOnly(self.syntax))?;
                let count = self.kept;
                let written =
                    Self::write_lines(*lines, comments, top, count, sink);
                Box::pin(written).await?;
                return Ok(Vec::new());
            },
        };
        let prefixes = self.prefixes.to_prefix_map();
        let mut writer = Output::open(
            self.syntax,
            &prefixes,
            self.version,
            &self.schemes,
        )?;
        let mut body = Body::new(&self.scratch);
        Self::subjects(&mut graph, &mut writer, &mut body).await?;
        // Comments on a subject without statements have no better place than
        // the end. Above a named graph they would seem to be about it.
        let strays = graph.take_stray_comments();
        while let Some(block) = graph.next_graph().await? {
            writer.begin_graph(&block)?;
            Self::subjects(&mut graph, &mut writer, &mut body).await?;
            for comment in graph.take_stray_comments() {
                writer.comment_at_end(&comment)?;
            }
            writer.end_graph(&block)?;
            Self::drain(&mut writer, &mut body).await?;
        }
        for comment in strays {
            writer.comment_at_end(&comment)?;
        }
        Self::end(comments.end, &mut writer, &mut body).await?;
        let mut unused = writer.unused(&mut comments.prefixes);
        if self.has_ontology {
            let first =
                self.prefixes.prefixes().iter().find(|prefix| {
                    writer.uses(prefix.binding().label().as_str())
                });
            if let Some(first) = first {
                let namespace = first.binding().namespace().as_str();
                for comment in std::mem::take(&mut comments.attached) {
                    let namespace = namespace.to_owned();
                    comments.prefixes.add_above(namespace, comment);
                }
                unused = Self::lower(unused, namespace, &mut comments.prefixes)
                    .await;
            }
        }
        let header = writer.header(&comments.prefixes)?;
        let (read, written) = (
            self.kept,
            comments.start.count() + unused.len() as u64 + writer.comments(),
        );
        if read != written {
            return Err(FormatError::LostComments { read, written });
        }
        let mut top =
            Top::new(self.syntax).ok_or(FormatError::ReadOnly(self.syntax))?;
        Self::send(sink, top.begin()).await?;
        if let Some(mut start) = comments.start.sorted().await? {
            while let Some(comment) = start.next().await? {
                Self::send(sink, &top.add(&comment)?).await?;
            }
            start.close().await?;
        }
        Self::send(sink, &top.add_unused(&unused)).await?;
        Self::send(sink, top.end(&header, !body.is_empty())).await?;
        Self::send(sink, &header).await?;
        body.send(sink).await?;
        let prefixes = self.prefixes.prefixes().iter();
        Ok(prefixes
            .filter(|it| it.origin() == PrefixOrigin::Generated)
            .map(|it| it.binding().clone())
            .filter(|binding| writer.uses(binding.label().as_str()))
            .collect())
    }

    /// Write a document with one statement on each line. It has no header, so
    /// nothing has to wait.
    async fn write_lines(
        mut lines: SortedLines,
        comments: DocumentComments,
        mut top: Top,
        read: u64,
        sink: &mut impl DocumentSink,
    ) -> Result<(), FormatError> {
        let DocumentComments { start, end, .. } = comments;
        let mut written = start.count();
        let has_body = !lines.is_empty() || end.count() > 0;
        if let Some(mut start) = start.sorted().await? {
            while let Some(comment) = start.next().await? {
                Self::send(sink, &top.add(&comment)?).await?;
            }
            start.close().await?;
        }
        Self::send(sink, top.end("", has_body)).await?;
        let mut writer = LinesWriter::default();
        while let Some(line) = lines.next().await? {
            match line {
                SortedLine::Statement(line) => writer.statement(line),
                SortedLine::Comment(comment) => writer.comment(&comment),
                SortedLine::CommentBeside(comment) => {
                    writer.comment_beside(comment);
                },
            }
            if writer.is_full() {
                Self::send(sink, &writer.take()).await?;
            }
        }
        lines.close().await?;
        if let Some(mut end) = end.sorted().await? {
            while let Some(comment) = end.next().await? {
                writer.comment(&comment);
                if writer.is_full() {
                    Self::send(sink, &writer.take()).await?;
                }
            }
            end.close().await?;
        }
        writer.end();
        Self::send(sink, &writer.take()).await?;
        written += writer.comments();
        if read != written {
            return Err(FormatError::LostComments { read, written });
        }
        Ok(())
    }

    /// Write the subjects of one graph.
    async fn subjects(
        graph: &mut OrderedGraph,
        writer: &mut Output<'_>,
        body: &mut Body<'_>,
    ) -> Result<(), FormatError> {
        while let Some(subject) = graph.next_subject().await? {
            writer.subject(&subject)?;
            Self::drain(writer, body).await?;
        }
        Ok(())
    }

    /// Move the text to `body` when the writer is full.
    async fn drain(
        writer: &mut Output<'_>,
        body: &mut Body<'_>,
    ) -> Result<(), FormatError> {
        if writer.is_full() {
            body.push(&writer.take()).await?;
        }
        Ok(())
    }

    /// Put the remarks among the comments of unused prefixes directly above
    /// the first prefix, and return the others. At the top of the document
    /// they would become notes when it is formatted again, although they are
    /// not about the ontology.
    async fn lower(
        unused: Vec<Comment>,
        namespace: &str,
        prefixes: &mut PrefixComments,
    ) -> Vec<Comment> {
        let mut others = Vec::new();
        for comment in unused {
            let lines: Vec<&str> = comment.text().lines().collect();
            if CommentKind::of(&lines).await == CommentKind::Prose {
                let namespace = namespace.to_owned();
                prefixes.add_above(namespace, comment);
            } else {
                others.push(comment);
            }
        }
        others
    }

    /// Write the `comments` at the end, and what follows them.
    async fn end(
        comments: LooseComments,
        writer: &mut Output<'_>,
        body: &mut Body<'_>,
    ) -> Result<(), FormatError> {
        if let Some(mut end) = comments.sorted().await? {
            while let Some(comment) = end.next().await? {
                writer.comment_at_end(&comment)?;
                Self::drain(writer, body).await?;
            }
            end.close().await?;
        }
        writer.end();
        body.push(&writer.take()).await
    }

    async fn send(
        sink: &mut impl DocumentSink,
        text: &str,
    ) -> Result<(), FormatError> {
        sink.write(text.as_bytes())
            .await
            .map_err(FormatError::Write)
    }
}
