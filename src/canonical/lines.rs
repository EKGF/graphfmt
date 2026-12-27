//! [`LineSorter`] — puts the lines of N-Triples and N-Quads in order.

use {
    super::graph_names::GraphNames,
    crate::{FormatError, Syntax, formats::LineText},
    futures_util::TryStreamExt,
    rdf_canonical_form::{
        Comment,
        CommentPlace,
        LabellingStage,
        OrderingLimits,
        Part,
    },
    rdf_structural_model::{DocumentPosition, GraphName, Quad, Subject},
    serde::{Deserialize, Serialize},
    sort_governor::{SortOutput, SortSession, SortSpec, SorterHandle},
    std::num::NonZeroU64,
};

/// Where a part stands: among the lines or after them, the line that it goes
/// with, and its place there.
type Key = (Region, String, Beside, u64);

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize,
)]
enum Region {
    Lines,
    End,
}

/// What stands together, in this order.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize,
)]
enum Beside {
    Above,
    Statement,
    /// At the end of the line.
    Line,
    /// Below all lines that start like this.
    Below,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
enum Row {
    Statement(String),
    /// The text, where it starts and its line, and whether it is at the end of
    /// the line of a statement.
    Comment(String, u64, u64, bool),
}

/// A line of the new document.
pub(super) enum SortedLine {
    Statement(String),
    /// On a line of its own, above what follows.
    Comment(Comment),
    /// At the end of the last line.
    CommentBeside(Comment),
}

/// Sorts the lines by code point, on disk when there are many. A line that is
/// there twice is written once. Comments go along with what they belong to.
pub(super) struct LineSorter {
    text:   LineText,
    labels: LabellingStage,
    rows:   SortSession<Key, Row>,
    /// The graphs, if the source can have an empty one.
    graphs: Option<GraphNames>,
    syntax: Syntax,
}

impl LineSorter {
    /// What a row takes beside its text.
    const OVERHEAD: usize = 128;

    pub(super) async fn open(
        sorter: &SorterHandle,
        limits: OrderingLimits,
        (from, to): (Syntax, Syntax),
    ) -> Result<Self, FormatError> {
        let spec = SortSpec::new(0, 0).with_dedup(true).labelled("lines");
        let has_blocks = from.format().has_named_graphs && !from.has_lines();
        Ok(Self {
            text:   LineText::new(to),
            labels: LabellingStage::new(sorter.clone(), limits),
            rows:   sorter.submit(spec).await?.into_session(true),
            syntax: to,
            graphs: if has_blocks {
                Some(GraphNames::open(sorter).await?)
            } else {
                None
            },
        })
    }

    pub(super) async fn insert(
        &mut self,
        quad: Quad,
    ) -> Result<(), FormatError> {
        if let Some(graphs) = &mut self.graphs {
            graphs.add(quad.graph(), true).await?;
        }
        match self.labels.insert(Part::Statement(quad)).await? {
            Some(part) => Self::add(&self.text, &mut self.rows, part).await,
            None => Ok(()),
        }
    }

    /// The format has no way to say that a graph is empty, so there has to be
    /// a statement in it.
    pub(super) async fn declare_graph(
        &mut self,
        graph: &GraphName,
    ) -> Result<(), FormatError> {
        match &mut self.graphs {
            Some(graphs) => graphs.add(graph, false).await,
            None => Ok(()),
        }
    }

    pub(super) async fn comment(
        &mut self,
        graph: GraphName,
        place: CommentPlace,
        comment: Comment,
    ) -> Result<(), FormatError> {
        let part = Part::Comment(graph, place, comment);
        match self.labels.insert(part).await? {
            Some(part) => Self::add(&self.text, &mut self.rows, part).await,
            None => Ok(()),
        }
    }

    async fn add(
        lines: &LineText,
        rows: &mut SortSession<Key, Row>,
        part: Part,
    ) -> Result<(), FormatError> {
        let (key, row) = match part {
            Part::Statement(quad) => {
                let line = lines.of(&quad)?;
                let key = (Region::Lines, line.clone(), Beside::Statement, 0);
                (key, Row::Statement(line))
            },
            Part::Comment(graph, place, comment) => {
                let position = comment.position();
                let offset = position.byte_offset();
                let is_beside = matches!(place, CommentPlace::ValueLine(_));
                let (region, line, beside) = Self::place(lines, graph, place)?;
                let row = Row::Comment(
                    comment.text().to_owned(),
                    offset,
                    position.line().get(),
                    is_beside && region == Region::Lines,
                );
                ((region, line, beside, offset), row)
            },
        };
        let text = match &row {
            Row::Statement(text) | Row::Comment(text, ..) => text.len(),
        };
        let bytes = key.1.len() + text + Self::OVERHEAD;
        Ok(rows.push_with_size(key, row, bytes).await?)
    }

    /// A comment on a subject goes above the first line about it, and one at
    /// its end below the last line. One on a property goes above the first
    /// line with that property.
    fn place(
        lines: &LineText,
        graph: GraphName,
        place: CommentPlace,
    ) -> Result<(Region, String, Beside), FormatError> {
        // No statement has this blank node, so there is no line for it.
        if !Self::is_labelled(place.subject()) {
            return Ok((Region::End, String::new(), Beside::Above));
        }
        let (line, beside) = match place {
            CommentPlace::Subject(subject) => {
                (Self::subject(&subject), Beside::Above)
            },
            CommentPlace::End(subject) => {
                // No line that starts like this has this character here, and
                // it comes after every one that a line can have.
                let line = format!("{}{}", Self::subject(&subject), char::MAX);
                (line, Beside::Below)
            },
            CommentPlace::Property(subject, property) |
            CommentPlace::PropertyLine(subject, property) => {
                let line = format!("{}<{property}> ", Self::subject(&subject));
                (line, Beside::Above)
            },
            CommentPlace::Value(triple) => {
                (
                    lines.of(&Quad::new(triple, graph))?,
                    Beside::Above,
                )
            },
            CommentPlace::ValueLine(triple) => {
                (lines.of(&Quad::new(triple, graph))?, Beside::Line)
            },
        };
        Ok((Region::Lines, line, beside))
    }

    fn is_labelled(subject: &Subject) -> bool {
        match subject {
            Subject::BlankNode(node) => {
                *node.scope() == LabellingStage::scope()
            },
            _ => true,
        }
    }

    /// How the lines about `subject` start.
    fn subject(subject: &Subject) -> String {
        match subject {
            Subject::Iri(iri) => format!("<{iri}> "),
            Subject::BlankNode(node) => format!("_:{} ", node.label()),
            Subject::Extension(never) => match *never {},
        }
    }

    pub(super) async fn finish(self) -> Result<SortedLines, FormatError> {
        let Self { text, labels, mut rows, graphs, syntax } = self;
        if let Some(graphs) = graphs {
            graphs.refuse_empty(syntax).await?;
        }
        let mut labelled = labels.finish().await?;
        while let Some(part) = labelled.next().await? {
            Self::add(&text, &mut rows, part).await?;
        }
        let mut rows = rows.finish().await?;
        let next = rows.try_next().await?;
        Ok(SortedLines { rows, next })
    }
}

/// The lines of a document in order.
pub(super) struct SortedLines {
    rows: SortOutput<Row>,
    next: Option<Row>,
}

impl SortedLines {
    pub(super) const fn is_empty(&self) -> bool { self.next.is_none() }

    pub(super) async fn next(
        &mut self,
    ) -> Result<Option<SortedLine>, FormatError> {
        let Some(row) = self.next.take() else {
            return Ok(None);
        };
        self.next = self.rows.try_next().await?;
        Ok(Some(match row {
            Row::Statement(line) => SortedLine::Statement(line),
            Row::Comment(text, offset, line, is_beside) => {
                let line = NonZeroU64::new(line).unwrap_or(NonZeroU64::MIN);
                let position = DocumentPosition::new(offset, line);
                let comment = Comment::new(text, position, false);
                if is_beside {
                    SortedLine::CommentBeside(comment)
                } else {
                    SortedLine::Comment(comment)
                }
            },
        }))
    }

    /// Remove the files of the sort.
    pub(super) async fn close(mut self) -> Result<(), FormatError> {
        Ok(self.rows.close().await?)
    }
}
