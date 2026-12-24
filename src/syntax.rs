//! [`Syntax`] — the languages in which a graph is written.

use {clap::ValueEnum, std::path::Path};

/// A language in which a graph is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, ValueEnum)]
pub enum Syntax {
    /// Turtle, up to RDF 1.2.
    Turtle,
    /// RDF/XML.
    RdfXml,
}

impl Syntax {
    /// The syntax that the extension of `path` stands for, in upper or lower
    /// case: `.ttl` for Turtle, `.rdf`, `.owl` and `.xml` for RDF/XML.
    #[must_use]
    pub fn of_path(path: &Path) -> Option<Self> {
        let extension = path.extension()?.to_str()?;
        match extension.to_ascii_lowercase().as_str() {
            "ttl" => Some(Self::Turtle),
            "rdf" | "owl" | "xml" => Some(Self::RdfXml),
            _ => None,
        }
    }
}

impl std::fmt::Display for Syntax {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Turtle => "Turtle",
            Self::RdfXml => "RDF/XML",
        })
    }
}

#[cfg(test)]
mod tests {
    use {super::Syntax, std::path::Path};

    #[test]
    fn an_extension_tells_the_syntax() {
        for (path, syntax) in [
            ("a.ttl", Some(Syntax::Turtle)),
            ("a.b/C.TTL", Some(Syntax::Turtle)),
            ("a.rdf", Some(Syntax::RdfXml)),
            ("a.owl", Some(Syntax::RdfXml)),
            ("a.xml", Some(Syntax::RdfXml)),
            ("a.nt", None),
            ("ttl", None),
        ] {
            assert_eq!(Syntax::of_path(Path::new(path)), syntax, "{path}");
        }
    }
}
