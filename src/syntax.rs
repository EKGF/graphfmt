//! [`Syntax`] — the formats in which a graph is written.

use {
    crate::{
        ContentError,
        opening::{Opening, OwlFormat, Unclear},
    },
    clap::ValueEnum,
    std::path::Path,
};

/// A format in which a graph is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, ValueEnum)]
#[non_exhaustive]
pub enum Syntax {
    /// Turtle, up to RDF 1.2.
    Turtle,
    /// RDF/XML.
    RdfXml,
    /// Notation3, with its rules. graphfmt cannot convert it.
    ///
    /// For now, only the command and the language server format it: this
    /// library has no function for it.
    N3,
    /// TriG, up to RDF 1.2. It can have named graphs.
    // The value, like the extension, has no hyphen.
    #[value(name = "trig")]
    TriG,
    /// N-Triples, up to RDF 1.2: one statement on each line.
    NTriples,
    /// N-Quads, up to RDF 1.2. It can have named graphs.
    NQuads,
    /// JSON-LD. graphfmt cannot convert it yet.
    ///
    /// For now, only the command and the language server format it: this
    /// library has no function for it.
    #[value(name = "json-ld", alias = "jsonld")]
    JsonLd,
    /// The functional-style syntax of OWL 2. graphfmt cannot convert it yet.
    ///
    /// For now, only the command and the language server format it: this
    /// library has no function for it.
    #[value(name = "owl-functional", alias = "ofn")]
    OwlFunctional,
    /// OWL/XML, the XML syntax of OWL 2. graphfmt cannot convert it yet.
    ///
    /// For now, only the command and the language server format it: this
    /// library has no function for it.
    #[value(name = "owl-xml", alias = "owx")]
    OwlXml,
    /// The Manchester syntax of OWL 2. graphfmt cannot convert it yet.
    ///
    /// For now, only the command and the language server format it: this
    /// library has no function for it.
    #[value(name = "owl-manchester", alias = "omn")]
    OwlManchester,
    /// OWL/JSON, a JSON syntax for OWL 2 that is no recommendation of the W3C.
    /// graphfmt cannot convert it yet.
    ///
    /// For now, only the command and the language server format it: this
    /// library has no function for it.
    #[value(name = "owl-json", aliases = ["owj", "owjl"])]
    OwlJson,
    /// The RDFa in a web page. graphfmt can read it, but not write it.
    Html,
    /// The RDFa in a web page that is XML. graphfmt can read it, but not write
    /// it.
    Xhtml,
}

impl Syntax {
    /// The syntax that the extension of `path` stands for, in upper or lower
    /// case: `.ttl` for Turtle, `.rdf`, `.owl` and `.xml` for RDF/XML, `.trig`
    /// for TriG, `.nt` for N-Triples, `.nq` for N-Quads, `.n3` for
    /// Notation3, `.jsonld` and `.json` for JSON-LD, `.ofn` for the functional
    /// syntax of OWL, `.owx` for OWL/XML, `.omn` for the Manchester syntax of
    /// OWL, `.owj` and `.owjl` for OWL/JSON, `.html` and `.htm` for HTML, and
    /// `.xhtml` for XHTML.
    ///
    /// An `.owl` file can also be in another format, and an `.owx` file can be
    /// RDF/XML. The command and the language server look at the content too.
    #[must_use]
    pub fn of_path(path: &Path) -> Option<Self> {
        Self::of_graph(path).or_else(|| {
            let extension = path.extension()?.to_str()?;
            Self::find(|it| Self::has(it.format().shared_extensions, extension))
        })
    }

    /// As [`Self::of_path`], but not for an extension that most files with
    /// another content have, such as `.xml`, `.json` and `.html`.
    #[must_use]
    pub fn of_graph(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        Self::find(|it| Self::has(it.format().extensions, extension))
    }

    /// The syntax of a document for whose `name` [`Opening::counts_for`] is
    /// true. The name `.owx` says OWL/XML, and only RDF/XML is not taken for
    /// that: any other content is an error to report as OWL/XML.
    pub(crate) fn of_content(
        name: &Path,
        document: &[u8],
    ) -> Result<Self, ContentError> {
        let opening = Opening::new(document);
        if Self::of_graph(name) == Some(Self::OwlXml) {
            return Ok(if opening.is_rdf() {
                Self::RdfXml
            } else {
                Self::OwlXml
            });
        }
        match opening.format() {
            Ok(format) => Ok(Self::of_owl(format)),
            Err(Unclear::Utf16(format)) => {
                Err(ContentError::Utf16(Self::of_owl(format)))
            },
            Err(Unclear::Unknown) => Err(ContentError::Unknown),
        }
    }

    const fn of_owl(format: OwlFormat) -> Self {
        match format {
            OwlFormat::RdfXml => Self::RdfXml,
            OwlFormat::Functional => Self::OwlFunctional,
            OwlFormat::Turtle => Self::Turtle,
            OwlFormat::OwlXml => Self::OwlXml,
            OwlFormat::Manchester => Self::OwlManchester,
        }
    }

    /// The syntax that editors call `language`.
    #[cfg(feature = "lsp")]
    pub(crate) fn of_language(language: &str) -> Option<Self> {
        Self::find(|it| it.format().languages.contains(&language))
    }

    fn find(is_it: impl Fn(Self) -> bool) -> Option<Self> {
        let mut all = Self::value_variants().iter().copied();
        all.find(|syntax| is_it(*syntax))
    }

    fn has(extensions: &[&str], extension: &str) -> bool {
        extensions
            .iter()
            .any(|it| it.eq_ignore_ascii_case(extension))
    }
}

impl std::fmt::Display for Syntax {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.format().name)
    }
}

#[cfg(test)]
mod tests {
    use {super::Syntax, clap::ValueEnum, std::path::Path};

    #[test]
    fn the_extension_tells_the_syntax() {
        for (path, syntax, of_graph) in [
            ("a.ttl", Some(Syntax::Turtle), true),
            ("a.b/C.TTL", Some(Syntax::Turtle), true),
            ("a.rdf", Some(Syntax::RdfXml), true),
            ("a.owl", Some(Syntax::RdfXml), true),
            ("a.xml", Some(Syntax::RdfXml), false),
            ("a.n3", Some(Syntax::N3), true),
            ("a.trig", Some(Syntax::TriG), true),
            ("a.nt", Some(Syntax::NTriples), true),
            ("a.nq", Some(Syntax::NQuads), true),
            ("a.jsonld", Some(Syntax::JsonLd), true),
            ("a.json", Some(Syntax::JsonLd), false),
            ("a.ofn", Some(Syntax::OwlFunctional), true),
            ("a.owx", Some(Syntax::OwlXml), true),
            ("a.omn", Some(Syntax::OwlManchester), true),
            ("a.owj", Some(Syntax::OwlJson), true),
            ("a.owjl", Some(Syntax::OwlJson), true),
            ("a.html", Some(Syntax::Html), false),
            ("a.HTM", Some(Syntax::Html), false),
            ("a.xhtml", Some(Syntax::Xhtml), false),
            ("ttl", None, false),
            ("a.txt", None, false),
        ] {
            let path = Path::new(path);
            assert_eq!(Syntax::of_path(path), syntax, "{path:?}");
            let syntax = syntax.filter(|_| of_graph);
            assert_eq!(Syntax::of_graph(path), syntax, "{path:?}");
        }
    }

    /// Each extension and language stands for one format.
    #[test]
    fn the_formats_do_not_overlap() {
        let mut names = Vec::<&str>::new();
        let mut languages = Vec::<&str>::new();
        for format in Syntax::value_variants().iter().map(|it| it.format()) {
            names.extend(format.extensions);
            names.extend(format.shared_extensions);
            languages.extend(format.languages);
        }
        for mut all in [names, languages] {
            all.sort_unstable();
            let count = all.len();
            all.dedup();
            assert_eq!(all.len(), count, "{all:?}");
        }
    }
}
