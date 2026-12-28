//! The three ways in which the layout changes literals.

use {
    crate::SourceRemark,
    rdf_structural_model::{
        LanguageTag,
        Literal,
        LiteralFacets,
        LiteralMetadata,
        Subject,
        Term,
        Triple,
    },
    std::{borrow::Cow, fmt, io},
};

/// Hears about every literal that the layout does not keep as it is.
pub trait ChangeObserver: Send {
    /// A literal was changed. The formatter waits for the result.
    fn literal_changed(
        &mut self,
        change: &LiteralChange,
    ) -> impl Future<Output = io::Result<()>> + Send;

    /// The document was read, and a person should know this about it, such as
    /// that it was not in UTF-8. The formatter waits for the result. Without
    /// a method of its own, an observer does not tell anyone.
    fn source_remarked(
        &mut self,
        _remark: &SourceRemark,
    ) -> impl Future<Output = io::Result<()>> + Send {
        std::future::ready(Ok(()))
    }
}

/// A literal that the layout does not keep as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiteralChange {
    subject:  Subject,
    property: String,
    before:   Literal<String>,
    after:    Literal<String>,
    changes:  LiteralChanges,
}

impl LiteralChange {
    /// The subject of the statement.
    #[must_use]
    pub const fn subject(&self) -> &Subject { &self.subject }

    /// The property of the statement.
    #[must_use]
    pub fn property(&self) -> &str { &self.property }

    /// The literal in the source.
    #[must_use]
    pub const fn before(&self) -> &Literal<String> { &self.before }

    /// The literal that is written.
    #[must_use]
    pub const fn after(&self) -> &Literal<String> { &self.after }

    /// What changed.
    #[must_use]
    pub const fn changes(&self) -> LiteralChanges { self.changes }
}

/// What the layout changed in a literal.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LiteralChanges {
    /// White space at the start or end was removed.
    pub trimmed:   bool,
    /// Carriage returns became line feeds.
    pub line_ends: bool,
    /// The region in the language tag was put in upper case.
    pub language:  bool,
}

impl LiteralChanges {
    const fn any(self) -> bool {
        self.trimmed || self.line_ends || self.language
    }
}

impl fmt::Display for LiteralChanges {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut separator = "";
        for (applies, text) in [
            (self.trimmed, "removed white space at its ends"),
            (
                self.line_ends,
                "replaced carriage returns by line feeds",
            ),
            (
                self.language,
                "put the region of its language in upper case",
            ),
        ] {
            if applies {
                write!(f, "{separator}{text}")?;
                separator = ", ";
            }
        }
        Ok(())
    }
}

/// Applies the changes to the object of a statement.
pub(crate) struct LiteralNormaliser;

impl LiteralNormaliser {
    pub(crate) async fn normalise(
        triple: Triple,
        observer: &mut impl ChangeObserver,
    ) -> io::Result<Triple> {
        let Term::Literal(literal) = triple.object() else {
            return Ok(triple);
        };
        let Some((after, changes)) = Self::change(literal) else {
            return Ok(triple);
        };
        let change = LiteralChange {
            subject: triple.subject().clone(),
            property: triple.predicate().as_str().to_owned(),
            before: literal.clone(),
            after,
            changes,
        };
        observer.literal_changed(&change).await?;
        let (subject, predicate, _) = triple.into_parts();
        Ok(Triple::new(
            subject,
            predicate,
            Term::Literal(change.after),
        ))
    }

    fn change(
        literal: &Literal<String>,
    ) -> Option<(Literal<String>, LiteralChanges)> {
        let mut changes = LiteralChanges::default();
        // A second run reads a carriage return back as a line feed. Doing
        // that here makes the first run write what the second would.
        let text = if literal.lexical().contains('\r') {
            changes.line_ends = true;
            let text = literal.lexical().replace("\r\n", "\n");
            Cow::Owned(text.replace('\r', "\n"))
        } else {
            Cow::Borrowed(literal.lexical())
        };
        // `String.trim` of Java: everything up to and including the space.
        let trimmed = text.trim_matches(|c: char| c <= ' ');
        changes.trimmed = trimmed.len() != text.len();
        let facets = match literal.metadata().facets() {
            LiteralFacets::Language(tag) => {
                match Self::region(tag) {
                    Some(tag) => {
                        changes.language = true;
                        LiteralFacets::Language(tag)
                    },
                    None => LiteralFacets::Language(tag.clone()),
                }
            },
            other => other.clone(),
        };
        if !changes.any() {
            return None;
        }
        let datatype = literal.metadata().datatype().clone();
        let metadata = LiteralMetadata::new(datatype, facets);
        let after = Literal::try_new(trimmed.to_owned(), metadata)
            .expect("the datatype and the kind of tag are those of before");
        Some((after, changes))
    }

    /// The tag with its second subtag in upper case, if that has two letters
    /// and is not in upper case yet.
    fn region(tag: &LanguageTag) -> Option<LanguageTag> {
        let mut parts = tag.as_str().splitn(3, '-');
        let (language, region) = (parts.next()?, parts.next()?);
        if region.len() != 2 ||
            !region.bytes().any(|byte| byte.is_ascii_lowercase())
        {
            return None;
        }
        let rest = parts.next().map(|rest| format!("-{rest}"));
        let region = region.to_ascii_uppercase();
        let text = format!("{language}-{region}{}", rest.unwrap_or_default());
        Some(LanguageTag::try_new(text).expect("letter case has no effect"))
    }
}
