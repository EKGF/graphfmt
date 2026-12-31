//! [`FormatError`] — why a document was not formatted.

use {
    crate::{
        ContentError,
        DocumentGraph,
        ExitCode,
        LeftOutComments,
        Omissions,
        SourceError,
        Syntax,
        VersionedPart,
        WiderForm,
        formats::{
            ContextError,
            UnmappedNames,
            manchester,
            ontology,
            owl_json,
            owl_xml,
        },
        relative_iris::ChoiceAdvice,
    },
    async_fs_io::FsError,
    owl_canonical_form::OrderingError as AxiomOrderingError,
    owl_functional_codec::WriteError as FunctionalWriteError,
    owl_json_codec::WriteError as OwlJsonWriteError,
    owl_manchester_codec::WriteError as ManchesterWriteError,
    owl_xml_codec::{
        Error as OwlXmlReadError,
        IriReadings,
        WriteError as OwlXmlWriteError,
    },
    rdf_canonical_form::OrderingError,
    rdf_jsonld_codec::DocumentError as JsonLdDocumentError,
    rdf_line_codec::WriteError,
    rdf_structural_model::DocumentPosition,
    rdf_turtle_codec::DocumentError as TurtleDocumentError,
    rdf_xml_codec::{DocumentError as RdfXmlDocumentError, Form1Error},
    sort_governor::SorterError,
    std::io,
};

/// Why a document was not formatted.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum FormatError {
    /// The source is not valid, or could not be read.
    #[error("{error}")]
    Read {
        /// What the reader found.
        error:    SourceError,
        /// Where, if the error is about the document.
        position: Option<DocumentPosition>,
    },
    /// The statements have no canonical order.
    #[error(transparent)]
    Order(#[from] OrderingError),
    /// The axioms have no canonical order.
    #[error(transparent)]
    AxiomOrder(#[from] AxiomOrderingError),
    /// The layout of `--fibo` cannot say what the graph says.
    #[error(transparent)]
    Fibo(#[from] RdfXmlDocumentError),
    /// Turtle cannot say what the graph says.
    #[error(transparent)]
    Turtle(#[from] TurtleDocumentError),
    /// RDF/XML cannot say what the graph says.
    #[error(transparent)]
    RdfXml(#[from] Form1Error),
    /// N-Triples and N-Quads cannot say what the graph says.
    #[error(transparent)]
    Lines(#[from] WriteError),
    /// JSON-LD cannot say what the graph says.
    #[error(transparent)]
    JsonLd(JsonLdDocumentError),
    /// The functional syntax of OWL cannot say what the ontology says.
    #[error(transparent)]
    OwlFunctional(#[from] FunctionalWriteError),
    /// OWL/XML cannot say what the ontology says.
    #[error(transparent)]
    OwlXml(Box<OwlXmlWriteError>),
    /// The Manchester syntax of OWL cannot say what the ontology says.
    #[error(transparent)]
    OwlManchester(Box<ManchesterWriteError>),
    /// OWL/JSON cannot say what the ontology says.
    #[error(transparent)]
    OwlJson(#[from] OwlJsonWriteError),
    /// A property in Manchester syntax without a frame.
    #[error(
        "{property} is not declared in this file, so it is not clear whether \
         it is an object or a data property\n  graphfmt does not open \
         imports. Add the frame that fits: `DataProperty: {property}` or \
         `ObjectProperty: {property}`"
    )]
    UndeclaredProperty {
        /// Its name, as the document writes it.
        property: Box<str>,
        /// Where it is used.
        position: DocumentPosition,
    },
    /// A property in Manchester syntax with a frame of both kinds.
    #[error(
        "{property} is declared as an object property and as a data property, \
         so it is not clear which one this is; OWL 2 allows only one of them"
    )]
    PropertyOfTwoKinds {
        /// Its name, as the document writes it.
        property: Box<str>,
        /// Where it is used.
        position: DocumentPosition,
    },
    /// Manchester syntax that the OWL API writes and the standard does not
    /// have.
    #[error(
        "{form}. graphfmt does not support this form of Protégé and other \
         programs with the OWL API yet, so the file stays as it is"
    )]
    WiderForm {
        /// Which one.
        form:     WiderForm,
        /// Where it starts.
        position: DocumentPosition,
    },
    /// A frame about a class expression in Manchester syntax that no version of
    /// the OWL API opens, in whatever order its operands are.
    #[error(
        "no version of the OWL API that we tried opens a file with this class \
         expression after `Class:`, because each part of it starts with \
         brackets, `{{` or `inverse`; Protégé and ROBOT use the OWL API, so \
         the file stays as it is. A class with a name for one of the parts \
         helps"
    )]
    UnopenedFrame {
        /// Where the expression starts.
        position: DocumentPosition,
    },
    /// A datatype in Manchester syntax with more than one definition, and with
    /// annotations before the name in all its frames.
    #[error(
        "the datatype <{datatype}> has more than one definition, and all its \
         frames have annotations before the name. graphfmt cannot write this \
         without adding a frame, so the file stays as it is. Add the line \
         `Datatype: <{datatype}>` yourself, or remove the annotations of one \
         of the frames"
    )]
    SecondDefinition {
        /// The name of the datatype.
        datatype: Box<str>,
    },
    /// A relative IRI in OWL/XML that programs do not agree about.
    #[error(
        "\"{}\" is <{}> by the recommendation of the W3C, but <{}> in \
         Protégé, ROBOT and other programs with the OWL API. The file does not \
         say which one is meant, so it stays as it is",
        .0.written, .0.resolved, .0.owl_api
    )]
    TwoReadings(Box<IriReadings>),
    /// A document in OWL/XML that is read as the OWL API does, with a relative
    /// IRI that has no clear meaning then.
    #[error("{}", owl_xml::no_reading(.error))]
    NoReading {
        /// Why not.
        error:         Box<OwlXmlReadError>,
        /// Where it is, if it is known.
        position:      Option<DocumentPosition>,
        /// Whether the comment of the OWL API decided to read it so, and not a
        /// person.
        is_by_comment: bool,
    },
    /// The ontology has a rule of SWRL, which is no axiom of OWL 2.
    #[error("rules (SWRL) are not supported yet, so the file stays as it is")]
    Rule {
        /// Where the first one starts.
        position: DocumentPosition,
    },
    /// OWL/JSON with axioms in named graphs, which OWL 2 does not have.
    #[error(
        "axioms in named graphs are not supported yet, so the file stays as \
         it is"
    )]
    OntologyGraphs {
        /// Where the document says that it has them.
        position: DocumentPosition,
    },
    /// RDF/XML has a part of RDF 1.2, and does not say that it is RDF 1.2.
    #[error(
        "{part} has no meaning without rdf:version=\"1.2\", so it would be \
         lost; add rdf:version=\"1.2\" to rdf:RDF"
    )]
    NeedsVersion {
        /// Which part.
        part:     VersionedPart,
        /// Where the first one is, if it is known.
        position: Option<DocumentPosition>,
    },
    /// The format to write can only be read.
    #[error("graphfmt can read {0}, but not write it")]
    ReadOnly(Syntax),
    /// The format can hold rules, so a document is more than a graph.
    #[error(
        "a file in {0} can have rules, which other formats cannot say, so \
         graphfmt formats it but does not convert it"
    )]
    NoGraph(Syntax),
    /// The format can be formatted, and for now nothing else.
    #[error("graphfmt formats {0}, but cannot convert from or to it yet")]
    OnlyFormatted(Syntax),
    /// A document in the format is only formatted in the shape of its author.
    #[error(
        "a file in {0} keeps the shape that it has, so there is no canonical \
         form 1 of it"
    )]
    KeepsShape(Syntax),
    /// A base was given for a format that has no use for one.
    #[error(
        "{0} files take no address, because graphfmt leaves the IRIs in them \
         as they are"
    )]
    UnusedBase(Syntax),
    /// The document has a named graph, and the new format has none.
    #[error("the document has {graph}, and {syntax} has no named graphs")]
    NamedGraph {
        /// The first one.
        graph:    DocumentGraph,
        /// The format to write.
        syntax:   Syntax,
        /// The place of a graph without a name, if it is known.
        position: Option<DocumentPosition>,
    },
    /// The document has a graph without statements, and the new format has only
    /// graphs with statements.
    #[error(
        "{graph} has no statements, and {syntax} cannot say that a graph is \
         empty"
    )]
    EmptyGraph {
        /// The first one.
        graph:  DocumentGraph,
        /// The format to write.
        syntax: Syntax,
    },
    /// The source has something that the canonical layout does not keep.
    #[error("the document has {omissions}, which would be lost")]
    Omissions {
        /// How many there are.
        omissions: Omissions,
        /// Where the first one starts.
        first:     DocumentPosition,
    },
    /// Some comments got no place in the new document. This is a fault of the
    /// formatter, and better than losing them silently.
    #[error(
        "the document has {read} comments and its canonical form {written}; \
         please report this"
    )]
    LostComments {
        /// The comments in the source.
        read:    u64,
        /// The comments in the new document.
        written: u64,
    },
    /// The new document cannot have some comments, and it would replace the
    /// file that has them.
    #[error(
        "{} would be lost, because {}, and this file would be replaced; write \
         to another file, or leave comments out with --remove-comments",
        .lost.in_words(),
        .syntax.comment_limits()
    )]
    ReplacedComments {
        /// The comments.
        lost:   LeftOutComments,
        /// The format to write.
        syntax: Syntax,
    },
    /// The new document does not say the same. This is a fault of the
    /// formatter, and better than changing it silently.
    #[error("the new document would not say the same; please report this")]
    Changed {
        /// Where the first difference is in the source, if that is known.
        position: Option<DocumentPosition>,
    },
    /// JSON does not say which of the two values counts.
    #[error("the name {name:?} is twice in the same object")]
    RepeatedName {
        /// The name.
        name:     String,
        /// Where it is for the second time.
        position: DocumentPosition,
    },
    /// Most files with such a name are other JSON, whose order can matter.
    #[error(
        "this JSON does not look like JSON-LD: there is no @context, @id or \
         other keyword at its top. If it is JSON-LD, add --syntax json-ld"
    )]
    NoJsonLd,
    /// Files with such a name can be in several formats, and this one is in
    /// none that graphfmt knows for it.
    #[error(transparent)]
    Content(#[from] ContentError),
    /// A context that the document has only the address of is not usable.
    #[error("{error}")]
    Context {
        /// Why.
        #[source]
        error:    ContextError,
        /// Where the document has its address.
        position: Option<DocumentPosition>,
    },
    /// A JSON-LD document has no base here, although it was given one.
    #[error(
        "\"{iri}\" is only a part of an address, and \"@base\": null in the \
         document says that it has none; write the full IRI"
    )]
    NoBase {
        /// The relative IRI.
        iri:      String,
        /// Where it is.
        position: Option<DocumentPosition>,
    },
    /// JSON-LD drops a member with a name that the context does not know.
    #[error(
        "the context gives no meaning to {names}, so this would be lost; give \
         each name an IRI in the context, or null if it is no data"
    )]
    UnmappedNames {
        /// The names.
        names:    UnmappedNames,
        /// Where the first one is.
        position: Option<DocumentPosition>,
    },
    /// The comments above and below everything else are too long.
    #[error(
        "the comments at the top and at the end take more than {limit} bytes"
    )]
    DocumentComments {
        /// The bytes they may take.
        limit: usize,
    },
    /// The comments on the prefixes of the document are too long.
    #[error("the comments on prefixes take more than {limit} bytes")]
    PrefixComments {
        /// The bytes they may take.
        limit: usize,
    },
    /// The vocabularies of the document have too many namespaces.
    #[error("the namespaces of the document take more than {limit} bytes")]
    Namespaces {
        /// The bytes they may take.
        limit: usize,
    },
    /// A temporary file could not be used.
    #[error(transparent)]
    Scratch(#[from] FsError),
    /// The output or a report could not be written.
    #[error("cannot write: {0}")]
    Write(#[source] io::Error),
}

impl From<SorterError> for FormatError {
    fn from(error: SorterError) -> Self {
        Self::Order(OrderingError::Sort(error))
    }
}

impl From<ContextError> for FormatError {
    fn from(error: ContextError) -> Self {
        Self::Context { error, position: None }
    }
}

impl From<OwlXmlWriteError> for FormatError {
    fn from(error: OwlXmlWriteError) -> Self { Self::OwlXml(Box::new(error)) }
}

impl From<ManchesterWriteError> for FormatError {
    fn from(error: ManchesterWriteError) -> Self {
        Self::OwlManchester(Box::new(error))
    }
}

impl FormatError {
    /// The error with the place of the context in the document.
    pub(crate) fn at(self, position: DocumentPosition) -> Self {
        match self {
            Self::Context { error, .. } => {
                Self::Context { error, position: Some(position) }
            },
            other => other,
        }
    }

    /// Why a document in `syntax` does not become one in another format, or
    /// another format does not become `syntax`.
    pub(crate) const fn unconvertible(syntax: Syntax) -> Self {
        match syntax {
            _ if syntax.is_owl() => Self::OnlyFormatted(syntax),
            _ => Self::NoGraph(syntax),
        }
    }

    /// The error for a text that nobody has seen.
    pub(crate) fn without_position(mut self) -> Self {
        if let Self::Read { position, .. } | Self::Changed { position } =
            &mut self
        {
            *position = None;
        }
        self
    }

    /// Where in the source the failure is, if it is in one place.
    #[must_use]
    pub const fn position(&self) -> Option<DocumentPosition> {
        match self {
            Self::Read { position, .. } |
            Self::Changed { position } |
            Self::Context { position, .. } |
            Self::NoBase { position, .. } |
            Self::NamedGraph { position, .. } |
            Self::NeedsVersion { position, .. } |
            Self::NoReading { position, .. } |
            Self::UnmappedNames { position, .. } => *position,
            Self::ReplacedComments { lost, .. } => lost.first(),
            Self::TwoReadings(readings) => Some(readings.position),
            Self::Omissions { first: position, .. } |
            Self::RepeatedName { position, .. } |
            Self::UndeclaredProperty { position, .. } |
            Self::PropertyOfTwoKinds { position, .. } |
            Self::WiderForm { position, .. } |
            Self::OntologyGraphs { position } |
            Self::UnopenedFrame { position } |
            Self::Rule { position } => Some(*position),
            Self::Content(_) => Some(DocumentPosition::START),
            _ => None,
        }
    }

    /// What to do in a document in `syntax` that needs its address, if that is
    /// the failure. For where there is no `--base`.
    pub(crate) fn base_advice(&self, syntax: Syntax) -> Option<String> {
        let Self::Read { error, .. } = self else {
            return None;
        };
        error.unresolved()?;
        let example = syntax.format().base_example?;
        Some(format!(
            "; add the address of the file as a base, such as {example}"
        ))
    }

    /// What to do if a person can say what the relative IRIs mean, and did not.
    pub(crate) const fn choice_advice(
        &self,
        advice: ChoiceAdvice,
    ) -> Option<&'static str> {
        match self {
            Self::TwoReadings(_) => Some(advice.either),
            Self::NoReading { is_by_comment: true, .. } => Some(advice.w3c),
            _ => None,
        }
    }

    /// The exit code for this failure.
    #[must_use]
    pub fn exit_code(&self) -> ExitCode {
        match self {
            Self::Read { error, .. } => error.exit_code(),
            Self::Context { error, .. } => error.exit_code(),
            Self::RepeatedName { .. } |
            Self::NoBase { .. } |
            Self::NoJsonLd |
            Self::UndeclaredProperty { .. } |
            Self::PropertyOfTwoKinds { .. } |
            Self::Content(_) => ExitCode::Parse,
            Self::AxiomOrder(error) => ontology::exit_code(error),
            Self::OwlManchester(error) => manchester::write_exit_code(error),
            Self::OwlJson(error) => owl_json::write_exit_code(error),
            Self::ReadOnly(_) |
            Self::NoGraph(_) |
            Self::OnlyFormatted(_) |
            Self::KeepsShape(_) |
            Self::UnusedBase(_) => ExitCode::Usage,
            Self::Order(error) if error.is_budget() => ExitCode::Budget,
            // Without the ones that are about the budget, all are about its
            // temporary files.
            Self::Order(OrderingError::Sort(_)) |
            Self::Scratch(_) |
            Self::Write(_) => ExitCode::Io,
            Self::Fibo(RdfXmlDocumentError::Namespaces { .. }) |
            Self::RdfXml(Form1Error::Depth { .. }) |
            Self::JsonLd(JsonLdDocumentError::Nesting { .. }) |
            Self::PrefixComments { .. } |
            Self::DocumentComments { .. } |
            Self::Namespaces { .. } => ExitCode::Budget,
            Self::Order(_) |
            Self::Fibo(_) |
            Self::Turtle(_) |
            Self::RdfXml(_) |
            Self::Lines(_) |
            Self::OwlFunctional(_) |
            Self::OwlXml(_) |
            Self::TwoReadings(_) |
            Self::NoReading { .. } |
            Self::Rule { .. } |
            Self::OntologyGraphs { .. } |
            Self::NeedsVersion { .. } |
            Self::WiderForm { .. } |
            Self::UnopenedFrame { .. } |
            Self::SecondDefinition { .. } |
            Self::JsonLd(_) |
            Self::ReplacedComments { .. } |
            Self::NamedGraph { .. } |
            Self::EmptyGraph { .. } |
            Self::LostComments { .. } |
            Self::Changed { .. } |
            Self::UnmappedNames { .. } |
            Self::Omissions { .. } => ExitCode::Form,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ExitCode, FormatError, SorterError};

    /// A new kind of error may not become one about the document.
    #[test]
    fn an_error_of_the_sort_is_about_its_files_or_the_budget() {
        let reserve = SorterError::DiskReserve {
            requested: 3,
            available: 2,
            reserve:   1,
        };
        for (error, code) in [
            (
                SorterError::FileChanged("run".into()),
                ExitCode::Io,
            ),
            (
                SorterError::NoRandomKey("none".to_owned()),
                ExitCode::Io,
            ),
            (reserve, ExitCode::Io),
            (SorterError::SessionFailed, ExitCode::Io),
            (SorterError::RunLimit, ExitCode::Budget),
        ] {
            assert_eq!(FormatError::from(error).exit_code(), code);
        }
    }
}
