//! What a document in Notation3 says, as the reader of statements tells.

use {
    rdf_n3_codec::{Item, N3Reader, ReadLimits},
    std::num::NonZeroUsize,
};

/// Everything that a document says, in its order. This does not use the
/// reader of tokens, with which graphfmt checks its own work.
#[derive(Debug, PartialEq, Eq)]
pub struct Facts(Vec<String>);

impl Facts {
    /// The facts, or `None` if the document is not valid.
    pub async fn try_read(text: &str) -> Option<Self> {
        let limits = ReadLimits {
            token_bytes: NonZeroUsize::new(1 << 24).unwrap(),
            prefixes:    10_000,
        };
        let base = iri_rfc3987::Iri::parse("http://base.example/doc").unwrap();
        let mut reader =
            N3Reader::new(text.as_bytes(), limits).with_base(base.into());
        let mut facts = Vec::new();
        while let Some(item) = reader.lend_item().await.ok()? {
            facts.push(Self::fact(&item));
        }
        Some(Self(facts))
    }

    pub async fn read(text: &str) -> Self {
        Self::try_read(text).await.unwrap()
    }

    fn fact(item: &Item<'_>) -> String {
        match item {
            Item::Statement(it) => {
                format!(
                    "{}: {} {} {} {:?} {:?}",
                    it.formula,
                    it.subject,
                    it.predicate,
                    it.object,
                    it.origin,
                    it.form
                )
            },
            other => format!("{other:?}"),
        }
    }
}
