//! [`DocumentBase`] — the address of a document.

use {
    iri_rfc3987::Iri,
    std::{fmt, str::FromStr},
};

/// The address of a document: an absolute IRI, without a fragment. Relative
/// IRIs in the document are resolved against it, unless the document has a
/// base of its own.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct DocumentBase(Iri<String>);

/// The text is not an absolute IRI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("this is not an absolute IRI, such as https://example.com/page")]
pub struct DocumentBaseError;

impl DocumentBase {
    /// The IRI.
    #[must_use]
    pub const fn as_iri(&self) -> &Iri<String> { &self.0 }
}

impl FromStr for DocumentBase {
    type Err = DocumentBaseError;

    /// A fragment is dropped, as RFC 3986 prescribes for a base.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let iri = Iri::parse(text).map_err(|_| DocumentBaseError)?;
        let address = iri.as_str().split('#').next().unwrap_or_default();
        let address = Iri::parse_owned(address.to_owned());
        address.map(Self).map_err(|_| DocumentBaseError)
    }
}

impl fmt::Display for DocumentBase {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::DocumentBase;

    #[test]
    fn a_base_is_absolute_and_has_no_fragment() {
        for (text, base) in [
            ("https://a.example/b?c#d", "https://a.example/b?c"),
            ("https://a.example", "https://a.example"),
            ("file:///a/b.html", "file:///a/b.html"),
        ] {
            assert_eq!(
                text.parse::<DocumentBase>().unwrap().to_string(),
                base
            );
        }
        for text in ["", "page.html", "/a", "#a", "//a.example/", "http://a b"]
        {
            assert!(text.parse::<DocumentBase>().is_err(), "{text}");
        }
    }
}
