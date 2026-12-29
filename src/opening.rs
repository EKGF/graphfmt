//! [`Opening`] — tells the format of an ontology by how the document starts.
//!
//! This knows nothing of the rest of the crate.

use {
    std::{borrow::Cow, io, path::Path},
    tokio::io::{AsyncRead, AsyncReadExt},
};

/// The formats in which files that end in `.owl` are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OwlFormat {
    RdfXml,
    OwlXml,
    Functional,
    Manchester,
    Turtle,
}

impl OwlFormat {
    /// Whether a document in it can only be in UTF-8.
    const fn needs_utf_8(self) -> bool {
        !matches!(self, Self::RdfXml | Self::OwlXml)
    }
}

/// Why the start of a document does not help.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unclear {
    /// It starts as this format does, but in UTF-16, which only XML can have.
    Utf16(OwlFormat),
    /// It fits no format.
    Unknown,
}

/// The start of a document whose name does not tell its format, although it
/// looks like it: most ontologies are in files that end in `.owl`, in every
/// format of OWL. Some that end in `.owx` are RDF/XML.
///
/// The command and the language server both decide with this, so that they
/// never differ.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Opening<'a>(&'a [u8]);

impl<'a> Opening<'a> {
    const BYTE_ORDER_MARK: &'static [u8] = b"\xEF\xBB\xBF";
    /// The extensions that do not tell the format, in lower case.
    const EXTENSIONS: [&'static str; 2] = ["owl", "owx"];
    /// How far to look. Only comments and blanks can be this long.
    const LIMIT: usize = 64 * 1024;

    /// Whether the content of `path` counts, and not only its name.
    pub(crate) fn counts_for(path: &Path) -> bool {
        let extension = path.extension().and_then(|it| it.to_str());
        extension.is_some_and(|extension| {
            Self::EXTENSIONS
                .iter()
                .any(|it| it.eq_ignore_ascii_case(extension))
        })
    }

    /// The start of `document`, which can be longer.
    pub(crate) fn new(document: &'a [u8]) -> Self {
        Self(&document[..document.len().min(Self::LIMIT)])
    }

    /// Read as much of `source` as [`Self::new`] looks at.
    pub(crate) async fn read(
        source: &mut (impl AsyncRead + Unpin + Send),
    ) -> io::Result<Vec<u8>> {
        // bounded: by `LIMIT`.
        let mut start = Vec::new();
        source
            .take(Self::LIMIT as u64)
            .read_to_end(&mut start)
            .await?;
        Ok(start)
    }

    /// The format, if the document can only be in that one. It can still have
    /// errors.
    pub(crate) fn format(self) -> Result<OwlFormat, Unclear> {
        let Some(text) = self.utf_16() else {
            return Self(self.0).in_utf_8();
        };
        match Opening(text.as_bytes()).in_utf_8() {
            Ok(format) if format.needs_utf_8() => Err(Unclear::Utf16(format)),
            found => found,
        }
    }

    /// Whether the first element is that of RDF/XML, which OWL/XML does not
    /// have.
    pub(crate) fn is_rdf(self) -> bool {
        let text = self
            .utf_16()
            .map_or_else(|| String::from_utf8_lossy(self.0), Cow::Owned);
        let text = text.trim_start_matches('\u{FEFF}').trim_start();
        let root = text.strip_prefix('<').and_then(RootElement::find);
        root.is_some_and(|root| RootElement::split(root.name).1 == "RDF")
    }

    /// The text, if it is in UTF-16. A byte order mark tells, or the zero in
    /// the first character: every format starts with one of ASCII.
    fn utf_16(self) -> Option<String> {
        let (is_little, bytes) = match self.0 {
            [0xFF, 0xFE, rest @ ..] => (true, rest),
            [0xFE, 0xFF, rest @ ..] => (false, rest),
            [first, 0, ..] if *first != 0 => (true, self.0),
            [0, second, ..] if *second != 0 => (false, self.0),
            _ => return None,
        };
        let units = bytes.as_chunks::<2>().0.iter().map(|unit| {
            if is_little {
                u16::from_le_bytes(*unit)
            } else {
                u16::from_be_bytes(*unit)
            }
        });
        // bounded: by `LIMIT`, and at most half as long again in UTF-8.
        let text = char::decode_utf16(units)
            .map(|it| it.unwrap_or(char::REPLACEMENT_CHARACTER));
        Some(text.collect())
    }

    /// In every other encoding of XML, its first element is as in UTF-8.
    fn in_utf_8(self) -> Result<OwlFormat, Unclear> {
        let text = self.0;
        let text = text.strip_prefix(Self::BYTE_ORDER_MARK).unwrap_or(text);
        let start = Self(text).past_comments();
        match start.0 {
            [b'<', rest @ ..] => Self(rest).after_angle(),
            [b'@' | b'[' | b'(', ..] | [b'_', b':', ..] => {
                Ok(OwlFormat::Turtle)
            },
            _ => start.after_word(),
        }
    }

    /// Without the blanks and the comments before anything else. XML has other
    /// comments, but those tell that it is XML.
    fn past_comments(self) -> Self {
        let mut text = self.0.trim_ascii_start();
        while text.starts_with(b"#") {
            let end = text.iter().position(|it| matches!(it, b'\n' | b'\r'));
            text = text[end.unwrap_or(text.len())..].trim_ascii_start();
        }
        Self(text)
    }

    /// What starts with `<`: an element of XML, or an IRI of Turtle. The first
    /// element has at least one attribute, for its namespace, so there is a
    /// blank after its name. An IRI has none before its `>`.
    fn after_angle(self) -> Result<OwlFormat, Unclear> {
        if matches!(self.0, [b'?' | b'!', ..]) {
            return Ok(self.in_xml());
        }
        // Two of them start a triple term.
        if self.0.starts_with(b"<") {
            return Ok(OwlFormat::Turtle);
        }
        let mut bytes = self.0.iter().enumerate();
        let end =
            bytes.find(|(_, it)| **it == b'>' || it.is_ascii_whitespace());
        match end {
            Some((_, b'>')) => Ok(OwlFormat::Turtle),
            None | Some((0, _)) => Err(Unclear::Unknown),
            Some(_) => Ok(self.in_xml()),
        }
    }

    /// XML is RDF/XML, unless its first element is that of OWL/XML.
    fn in_xml(self) -> OwlFormat {
        let text: Cow<'_, str> = String::from_utf8_lossy(self.0);
        match RootElement::find(&text) {
            Some(root) if root.is_owl_xml() => OwlFormat::OwlXml,
            _ => OwlFormat::RdfXml,
        }
    }

    /// What starts with a word: `Prefix(` and `Ontology(` are functional
    /// syntax, `Prefix:` and `Ontology:` are Manchester syntax, and
    /// `PREFIX ex:` is Turtle.
    fn after_word(self) -> Result<OwlFormat, Unclear> {
        let is_letter = |it: &&u8| it.is_ascii_alphabetic();
        let length = self.0.iter().take_while(is_letter).count();
        let (word, rest) = self.0.split_at(length);
        let is_owl = matches!(word, b"Prefix" | b"Ontology");
        if rest.starts_with(b":") {
            return if is_owl {
                Ok(OwlFormat::Manchester)
            } else {
                Err(Unclear::Unknown)
            };
        }
        let is_directive = ["prefix", "base", "version"]
            .iter()
            .any(|it| word.eq_ignore_ascii_case(it.as_bytes()));
        match Self(rest).past_comments().0.first() {
            Some(b'(') if is_owl => Ok(OwlFormat::Functional),
            Some(b'(') | None => Err(Unclear::Unknown),
            Some(_) if is_directive => Ok(OwlFormat::Turtle),
            Some(_) => Err(Unclear::Unknown),
        }
    }
}

/// The first element of a document in XML.
struct RootElement<'a> {
    name:       &'a str,
    // bounded: by `Opening::LIMIT`.
    attributes: Vec<(&'a str, &'a str)>,
    /// What comes after its start tag.
    content:    &'a str,
}

impl<'a> RootElement<'a> {
    const OWL: &'static str = "http://www.w3.org/2002/07/owl#";
    const RDF: &'static str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";

    /// Find it in a document without its first `<`.
    fn find(document: &'a str) -> Option<Self> {
        let tag = Self::next_tag(document)?;
        let is_end = |it: char| it.is_ascii_whitespace() || "/>".contains(it);
        let (name, mut rest) = tag.split_at(tag.find(is_end)?);
        let mut attributes = Vec::new();
        loop {
            rest = rest.trim_start();
            if rest.starts_with(['/', '>']) {
                let (_, content) = rest.split_once('>')?;
                return Some(Self { name, attributes, content });
            }
            let (attribute, value) = rest.split_once('=')?;
            let value = value.trim_start();
            let quote =
                value.chars().next().filter(|it| "\"'".contains(*it))?;
            let (value, after) = value[1..].split_once(quote)?;
            attributes.push((attribute.trim_end(), value));
            rest = after;
        }
    }

    /// The next tag in `text`, which starts after a `<`. The result does so
    /// too. Comments, instructions and the document type are passed over.
    fn next_tag(mut text: &'a str) -> Option<&'a str> {
        loop {
            let rest = if let Some(comment) = text.strip_prefix("!--") {
                comment.split_once("-->")?.1
            } else if let Some(instruction) = text.strip_prefix('?') {
                instruction.split_once("?>")?.1
            } else if let Some(doctype) = text.strip_prefix('!') {
                // The entities are between square brackets.
                let (start, rest) = doctype.split_once('>')?;
                if start.contains('[') {
                    let (_, end) = doctype.split_once(']')?;
                    end.split_once('>')?.1
                } else {
                    rest
                }
            } else {
                return Some(text);
            };
            text = rest.trim_start().strip_prefix('<')?;
        }
    }

    /// Whether it is that of OWL/XML: an `Ontology` in the namespace of OWL.
    /// RDF/XML can start with one too.
    fn is_owl_xml(&self) -> bool {
        let (prefix, local) = Self::split(self.name);
        if local != "Ontology" || self.namespace(prefix) != Some(Self::OWL) {
            return false;
        }
        // Only an attribute tells, such as `rdf:about`. Files in OWL/XML
        // declare the namespace of RDF too.
        let is_rdf = |name: &str| {
            let (prefix, _) = Self::split(name);
            !prefix.is_empty() && self.namespace(prefix) == Some(Self::RDF)
        };
        if self.attributes.iter().any(|(name, _)| is_rdf(name)) {
            return false;
        }
        let is_address =
            |name: &str| matches!(name, "ontologyIRI" | "versionIRI");
        self.attributes.iter().any(|(name, _)| is_address(name)) ||
            !self.has_property()
    }

    /// Whether the first element in it is a property, as in RDF/XML. Those of
    /// OWL and RDF start in lower case, and the elements of OWL/XML do not.
    fn has_property(&self) -> bool {
        let child = self.content.trim_start().strip_prefix('<');
        let child = child.and_then(Self::next_tag).unwrap_or_default();
        let end = child.find(|it: char| !it.is_alphanumeric() && it != ':');
        let name = &child[..end.unwrap_or(child.len())];
        Self::split(name).1.starts_with(char::is_lowercase)
    }

    fn namespace(&self, prefix: &str) -> Option<&'a str> {
        let declares = |name: &str| {
            match name.strip_prefix("xmlns") {
                Some("") => prefix.is_empty(),
                Some(rest) => rest.strip_prefix(':') == Some(prefix),
                None => false,
            }
        };
        let mut all = self.attributes.iter();
        all.find(|(name, _)| declares(name))
            .map(|(_, value)| *value)
    }

    fn split(name: &str) -> (&str, &str) {
        name.split_once(':').unwrap_or(("", name))
    }
}

#[cfg(test)]
mod tests;
