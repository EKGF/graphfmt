//! [`SubjectNamespaces`] — the namespaces of subjects.

use {
    super::{links::LinkNamespaces, namespaces::Namespaces},
    crate::FormatError,
    futures_util::TryStreamExt,
    iri_namespace::IriSplit,
    iri_rfc3987::Iri,
    rdf_structural_model::{Term, Triple},
    sort_governor::{SortSession, SortSpec, SorterHandle},
};

/// A subject, and whether this statement does not say that it is an ontology.
/// So the statement that says it comes first.
type Row = (String, bool);

/// Collects the subjects whose namespace no other term has. A subject is a
/// term, unless it is an `owl:Ontology`: the IRI of an ontology is that of a
/// document, as a link is. Its type can come after everything else that is
/// said about it, so all of them are sorted, on disk when there are many.
pub(super) struct SubjectNamespaces {
    rows: SortSession<Row, Row>,
    last: Option<Row>,
}

impl SubjectNamespaces {
    const ONTOLOGY: &str = "http://www.w3.org/2002/07/owl#Ontology";
    /// What a row takes beside its text.
    const OVERHEAD: usize = 96;
    const TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";

    pub(super) async fn open(
        sorter: &SorterHandle,
    ) -> Result<Self, FormatError> {
        let spec = SortSpec::new(0, 0).with_dedup(true).labelled("subjects");
        let rows = sorter.submit(spec).await?.into_session(true);
        Ok(Self { rows, last: None })
    }

    /// Whether `triple` says that its subject is an ontology.
    pub(super) fn is_ontology(triple: &Triple) -> bool {
        triple.predicate().as_str() == Self::TYPE &&
            matches!(
                triple.object(),
                Term::Iri(kind) if kind.as_str() == Self::ONTOLOGY
            )
    }

    /// Add the subject of a statement.
    pub(super) async fn add(
        &mut self,
        subject: &Iri<String>,
        is_ontology: bool,
    ) -> Result<(), FormatError> {
        // Most documents say everything about a subject at one place.
        let is_known = self.last.as_ref().is_some_and(|(last, is_plain)| {
            *is_plain != is_ontology && last == subject.as_str()
        });
        if is_known {
            return Ok(());
        }
        let row = (subject.as_str().to_owned(), !is_ontology);
        self.last = Some(row.clone());
        let bytes = 2 * row.0.len() + Self::OVERHEAD;
        Ok(self.rows.push_with_size(row.clone(), row, bytes).await?)
    }

    /// Nothing follows: the namespace of an ontology is that of a link, and
    /// any other one that of a term.
    pub(super) async fn finish(
        mut self,
        terms: &mut Namespaces,
        links: &mut LinkNamespaces,
    ) -> Result<(), FormatError> {
        let mut rows = self.rows.finish().await?;
        let mut ontology = String::new();
        while let Some((subject, is_plain)) = rows.try_next().await? {
            if is_plain && subject == ontology {
                continue;
            }
            let iri = Iri::parse_owned(subject)
                .expect("the text of an IRI is an IRI");
            if let Ok(split) = IriSplit::of(&iri) {
                if is_plain {
                    terms.add(split.namespace())?;
                } else {
                    links.add(split).await?;
                }
            }
            if !is_plain {
                ontology = iri.into_string();
            }
        }
        Ok(rows.close().await?)
    }
}
