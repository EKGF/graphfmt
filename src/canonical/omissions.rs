//! [`Omissions`] — what a graph cannot hold.

use {rdf_structural_model::DocumentPosition, std::fmt};

/// The comments and processing instructions of a document that the new one
/// does not have. They are not part of the graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Omissions {
    comments:     u64,
    instructions: u64,
    first:        Option<DocumentPosition>,
}

impl Omissions {
    pub(crate) const fn new(
        comments: u64,
        instructions: u64,
        first: Option<DocumentPosition>,
    ) -> Self {
        Self { comments, instructions, first }
    }

    /// The number of comments.
    #[must_use]
    pub const fn comments(&self) -> u64 { self.comments }

    /// The number of processing instructions, which only XML has.
    #[must_use]
    pub const fn instructions(&self) -> u64 { self.instructions }

    /// Where the first of them starts, if there is any.
    #[must_use]
    pub const fn first(&self) -> Option<DocumentPosition> { self.first }
}

impl From<rdf_xml_codec::Omissions> for Omissions {
    fn from(found: rdf_xml_codec::Omissions) -> Self {
        Self::new(
            found.comments(),
            found.instructions(),
            found.first(),
        )
    }
}

impl fmt::Display for Omissions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut separator = "";
        for (count, name) in [
            (self.comments, "comment"),
            (self.instructions, "processing instruction"),
        ] {
            if count > 0 {
                let plural = if count == 1 { "" } else { "s" };
                write!(f, "{separator}{count} {name}{plural}")?;
                separator = " and ";
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::Omissions;

    #[test]
    fn they_are_counted_in_words() {
        for (comments, instructions, words) in [
            (1, 0, "1 comment"),
            (2, 1, "2 comments and 1 processing instruction"),
            (0, 2, "2 processing instructions"),
        ] {
            let omissions = Omissions::new(comments, instructions, None);
            assert_eq!(omissions.to_string(), words);
        }
    }
}
