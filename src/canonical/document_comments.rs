//! [`DocumentComments`] — the comments that are not on a statement.

use {
    super::loose_comments::LooseComments,
    crate::{FormatError, Syntax},
    rdf_canonical_form::{Comment, DocumentPlace, OrderingStage},
    rdf_turtle_codec::PrefixComments,
    sort_governor::SorterHandle,
};

/// Sorts out the comments of a document by what they belong to. Those on
/// statements go to the ordering stage; the others stay here.
pub(super) struct DocumentComments {
    pub(super) start:    LooseComments,
    pub(super) end:      LooseComments,
    pub(super) prefixes: PrefixComments,
    /// Those that have to stay directly above the first prefix.
    // bounded: `Group` gives back long texts in parts, and only one part
    // comes here.
    pub(super) attached: Vec<Comment>,
    prefix_bytes:        usize,
    limit:               usize,
    /// The syntax of the new document.
    syntax:              Syntax,
}

impl DocumentComments {
    /// Keeps at most `limit` bytes of comments on prefixes, which stay in
    /// memory.
    pub(super) fn new(
        sorter: &SorterHandle,
        limit: usize,
        syntax: Syntax,
    ) -> Self {
        Self {
            start: LooseComments::new(sorter.clone()),
            end: LooseComments::new(sorter.clone()),
            prefixes: PrefixComments::new(),
            attached: Vec::new(),
            prefix_bytes: 0,
            limit,
            syntax,
        }
    }

    /// Add the comments at the top that are above the first prefix. Without
    /// an empty line they can be about the prefix, so they stay with it.
    pub(super) async fn attach(
        &mut self,
        comments: Vec<(DocumentPlace, Comment)>,
        stage: &mut OrderingStage,
    ) -> Result<(), FormatError> {
        let is_above =
            comments.last().is_some_and(|(_, last)| !last.is_detached());
        if is_above && self.syntax == Syntax::Turtle {
            let comments = comments.into_iter().map(|(_, comment)| comment);
            self.attached.extend(comments);
        } else {
            for comment in comments {
                self.add(comment, stage).await?;
            }
        }
        Ok(())
    }

    pub(super) async fn add(
        &mut self,
        (place, comment): (DocumentPlace, Comment),
        stage: &mut OrderingStage,
    ) -> Result<(), FormatError> {
        match place {
            DocumentPlace::Graph(place) => {
                stage.comment(*place, comment).await?;
            },
            DocumentPlace::Start => self.start.add(&comment).await?,
            DocumentPlace::End => self.end.add(&comment).await?,
            // In RDF/XML a prefix is an attribute, which has no comments.
            DocumentPlace::Prefix(_) | DocumentPlace::PrefixLine(_)
                if self.syntax == Syntax::RdfXml =>
            {
                self.start.add(&comment).await?;
            },
            DocumentPlace::Prefix(namespace) => {
                self.count_prefix(&namespace, &comment)?;
                self.prefixes.add_above(namespace, comment);
            },
            DocumentPlace::PrefixLine(namespace) => {
                self.count_prefix(&namespace, &comment)?;
                self.prefixes.add_line(namespace, comment);
            },
        }
        Ok(())
    }

    fn count_prefix(
        &mut self,
        namespace: &str,
        comment: &Comment,
    ) -> Result<(), FormatError> {
        self.prefix_bytes += namespace.len() + comment.bytes();
        if self.prefix_bytes > self.limit {
            return Err(FormatError::PrefixComments { limit: self.limit });
        }
        Ok(())
    }
}
