//! [`FormatBudget`] — the memory that formatting one document may use.

use {
    crate::DocumentBase,
    iri_rfc3987::Iri,
    owl_functional_codec::{
        FunctionalReader,
        FunctionalWriter,
        Limits,
        StructureLimits,
        WriteLimits,
    },
    owl_json_codec::{
        GraphHandling,
        Limits as OwlJsonLimits,
        NestingDepth,
        OwlJsonReader,
        ReadOptions as OwlJsonReadOptions,
    },
    owl_manchester_codec::{
        DocumentLimits,
        Limits as ManchesterLimits,
        ManchesterReader,
        ManchesterWriter,
        RenderLimits,
    },
    owl_xml_codec::{
        CharacterEncoding as OwlXmlEncoding,
        Config as OwlXmlConfig,
        OwlXmlReader,
        OwlXmlWriter,
        WriteLimits as OwlXmlWriteLimits,
    },
    rdf_canonical_form::{LabellingStage, OrderingLimits},
    rdf_jsonld_codec::{
        DataLoss,
        IntegerForm,
        JsonTokenReader,
        RdfDirection,
        ReadOptions,
    },
    rdf_n3_codec::{N3TokenReader, RelativeIris},
    rdf_rdfa_codec::{
        ByteLimit,
        CharacterEncoding as PageEncoding,
        Config as RdfaConfig,
    },
    rdf_turtle_codec::{RdfVersion, ReadLimits, TurtleReader},
    rdf_xml_codec::{
        CharacterEncoding,
        Config,
        Form1Writer,
        LengthHint,
        MemoryBudget,
        XmlLiteralMode,
    },
    std::num::NonZeroUsize,
    tokio::io::{AsyncRead, AsyncWrite},
};

/// The bounds on the state that is kept in memory while formatting. The
/// statements themselves are sorted within the budget of the sort governor,
/// and spill to disk.
#[derive(Debug, Clone, Copy)]
pub struct FormatBudget {
    ordering:    OrderingLimits,
    event_bytes: NonZeroUsize,
    name_bytes:  NonZeroUsize,
    is_decoded:  bool,
}

impl FormatBudget {
    /// What one axiom may take in memory. Each name in it counts with its
    /// full IRI and 256 bytes for the structure around it.
    const MAX_AXIOM_BYTES: usize = 256 * 1024 * 1024;
    /// What the structure of one axiom may have in OWL/XML. Each class,
    /// property or value in it takes up to 256 bytes.
    const MAX_AXIOM_NODES: usize = Self::MAX_AXIOM_BYTES / 256;
    /// How deep elements may nest in the source. The output never nests
    /// deeper than this for blank nodes within the ordering limits.
    const MAX_ELEMENT_DEPTH: usize = 8 * OrderingLimits::MAX_DEPTH;
    /// The longest header or axiom in OWL/JSON. Its reader keeps the text of
    /// one of them in memory.
    const MAX_LINE_BYTES: usize = 64 * 1024 * 1024;
    /// The longest web page. Its reader has no smaller limit for the parts of
    /// it that can wait in memory.
    const MAX_PAGE_BYTES: usize = 64 * 1024 * 1024;
    /// What a declared prefix is taken to need.
    const PREFIX_BYTES: usize = 256;
    /// The input buffer and the name cache of the reader.
    const READER_BYTES: usize = 64 * 1024;

    /// The bounds of the ordering stage.
    #[must_use]
    pub const fn with_ordering(mut self, ordering: OrderingLimits) -> Self {
        self.ordering = ordering;
        self
    }

    /// The longest XML tag, comment or run of text, and the longest literal.
    /// The comments at one place together may be as long.
    #[must_use]
    pub const fn with_event_bytes(mut self, bytes: NonZeroUsize) -> Self {
        self.event_bytes = bytes;
        self
    }

    /// The bytes that the namespaces of a document may take, and also the
    /// bytes that its `rdf:ID` values may take.
    #[must_use]
    pub const fn with_name_bytes(mut self, bytes: NonZeroUsize) -> Self {
        self.name_bytes = bytes;
        self
    }

    /// For documents that are text already, such as those of an editor or the
    /// bytes of a `String`. Their XML declaration, or the `<meta>` of a web
    /// page, can still name the encoding of the file, and decoding them again
    /// would give other characters without an error.
    #[must_use]
    pub const fn for_text(mut self) -> Self {
        self.is_decoded = true;
        self
    }

    pub(crate) const fn ordering(&self) -> OrderingLimits { self.ordering }

    pub(crate) const fn name_bytes(&self) -> usize { self.name_bytes.get() }

    /// The bytes of comments that may wait for what they belong to.
    pub(crate) const fn comment_bytes(&self) -> NonZeroUsize {
        self.event_bytes
    }

    /// The configuration of the reader for a document of `length` bytes.
    pub(crate) fn reader(
        &self,
        length: Option<u64>,
        base: Option<&DocumentBase>,
    ) -> Config {
        let (scope, bytes) = (Self::scope(), NonZeroUsize::MAX);
        let config = match base {
            Some(base) => Config::new(scope, base.as_iri().clone(), bytes),
            None => Config::without_base(scope, bytes),
        };
        let config = config
            .with_state_limits(self.event_bytes, self.event_bytes)
            .with_max_depth(Self::nonzero(Self::MAX_ELEMENT_DEPTH))
            .with_max_id_bytes(self.name_bytes)
            .with_declared_prefixes(self.name_bytes)
            // As the reader of rdf-toolkit: only the namespaces that an XML
            // literal uses are declared in it.
            .with_xml_literals(XmlLiteralMode::ExclusiveCanonical)
            .with_memory_budget(MemoryBudget::new(Self::READER_BYTES))
            .expect("the reader's budget is above its minimum");
        let config = if self.is_decoded {
            config.with_encoding(CharacterEncoding::UTF_8)
        } else {
            config
        };
        match length {
            Some(length) => config.with_length_hint(LengthHint::new(length)),
            None => config,
        }
    }

    /// The configuration of the reader for a document that is written in form
    /// 1. A list with literals nests as deep as it is long.
    pub(crate) fn form_1_reader(
        &self,
        length: Option<u64>,
        base: Option<&DocumentBase>,
    ) -> Config {
        let depth = Self::nonzero(Form1Writer::MAX_DEPTH);
        self.reader(length, base).with_max_depth(depth)
    }

    /// A reader for a document of `length` bytes in Turtle or a syntax that
    /// extends it.
    pub(crate) fn turtle_reader<R: AsyncRead + Unpin>(
        &self,
        source: R,
        syntax: rdf_turtle_codec::Syntax,
        length: Option<u64>,
    ) -> TurtleReader<R> {
        let limits = ReadLimits {
            token_bytes: self.event_bytes,
            prefixes:    self.name_bytes() / Self::PREFIX_BYTES,
        };
        let version = RdfVersion::V12;
        let reader =
            TurtleReader::new(source, syntax, version, Self::scope(), limits)
                .with_nesting_limit(Self::MAX_ELEMENT_DEPTH)
                .with_namespace_limit(self.name_bytes());
        match length {
            Some(length) => {
                let length = rdf_turtle_codec::LengthHint::new(length);
                reader.with_length_hint(length)
            },
            None => reader,
        }
    }

    /// A reader for the tokens of a document in Notation3. It needs a base for
    /// relative IRIs, but they are written as they are.
    pub(crate) fn n3_reader<R: AsyncRead + Unpin>(
        &self,
        source: R,
    ) -> N3TokenReader<R> {
        let limits = rdf_n3_codec::ReadLimits {
            token_bytes: self.event_bytes,
            prefixes:    self.name_bytes() / Self::PREFIX_BYTES,
        };
        N3TokenReader::new(source, limits)
            .with_relative_iris(RelativeIris::Kept)
            .with_nesting_limit(Self::MAX_ELEMENT_DEPTH)
            .with_namespace_limit(self.name_bytes())
    }

    /// A reader for the tokens of a JSON document.
    pub(crate) fn json_reader<R: AsyncRead + Unpin>(
        &self,
        source: R,
    ) -> JsonTokenReader<R> {
        JsonTokenReader::new(source, self.json_limits())
    }

    /// The options of the reader for a document in JSON-LD.
    pub(crate) fn json_ld_reader(
        &self,
        base: Option<&DocumentBase>,
        data_loss: DataLoss,
    ) -> ReadOptions {
        ReadOptions {
            base: base.map(|base| base.as_iri().clone()),
            // Nothing is rounded, and a direction is not dropped.
            integers: IntegerForm::Digits,
            rdf_direction: Some(RdfDirection::DirLangString),
            data_loss,
            ignored_indexes: true,
            limits: self.json_limits(),
            ..ReadOptions::new(Self::scope())
        }
    }

    fn json_limits(&self) -> rdf_jsonld_codec::ReadLimits {
        let window = rdf_jsonld_codec::MemoryBudget::new(Self::READER_BYTES);
        rdf_jsonld_codec::ReadLimits::default()
            .with_max_value_bytes(self.event_bytes)
            .with_max_depth(Self::nonzero(Self::MAX_ELEMENT_DEPTH))
            .with_memory_budget(window)
            .expect("the reader's budget is above its minimum")
    }

    /// A reader for an ontology in functional-style syntax. Anonymous
    /// individuals have the scope that the ordering stage gives them, so that
    /// a new document can be compared with what was written.
    pub(crate) fn functional_reader<R: AsyncRead + Unpin + Send>(
        &self,
        source: R,
    ) -> FunctionalReader<R> {
        let limits = Limits {
            token_bytes: self.event_bytes,
            prefixes:    self.name_bytes() / Self::PREFIX_BYTES,
        };
        FunctionalReader::new(source, limits)
            .with_structure_limits(Self::axiom_structure())
            .with_event_bytes_limit(Self::nonzero(Self::MAX_AXIOM_BYTES))
            .with_blank_node_scope(LabellingStage::scope())
    }

    /// A writer that allows what the reader does.
    pub(crate) fn functional_writer<W: AsyncWrite + Unpin>(
        &self,
        sink: W,
    ) -> FunctionalWriter<W> {
        let limits = WriteLimits {
            event_bytes: Self::nonzero(Self::MAX_AXIOM_BYTES),
            prefixes:    self.name_bytes() / Self::PREFIX_BYTES,
        };
        FunctionalWriter::new(sink, limits)
            .with_structure_limits(Self::axiom_structure())
    }

    /// A reader for an ontology in OWL/XML. Anonymous individuals have the
    /// scope that the ordering stage gives them.
    pub(crate) fn owl_xml_reader<R: AsyncRead + Unpin>(
        &self,
        source: R,
        base: Option<&Iri<String>>,
    ) -> OwlXmlReader<R> {
        let config = match base {
            Some(base) => OwlXmlConfig::new(base.clone(), NonZeroUsize::MAX),
            None => OwlXmlConfig::without_base(NonZeroUsize::MAX),
        };
        let (count, depth) = Self::owl_xml_structure();
        let prefixes = Self::nonzero(self.name_bytes() / Self::PREFIX_BYTES);
        let config = config
            .with_state_limits(self.event_bytes, prefixes)
            .with_structure_limits(depth, count)
            .with_class_operand_limit(count)
            .with_property_chain_limit(count)
            .with_individual_operand_limit(count)
            .with_axiom_text_limit(Self::nonzero(Self::MAX_AXIOM_BYTES))
            .with_blank_node_scope(LabellingStage::scope());
        let config = if self.is_decoded {
            config.with_encoding(OwlXmlEncoding::UTF_8)
        } else {
            config
        };
        OwlXmlReader::new(source, config)
    }

    /// A writer that allows what the reader does.
    pub(crate) fn owl_xml_writer<W: AsyncWrite + Unpin>(
        &self,
        sink: W,
    ) -> OwlXmlWriter<W> {
        let limits = OwlXmlWriteLimits {
            event_bytes: Self::nonzero(Self::MAX_AXIOM_BYTES),
            prefixes:    self.name_bytes() / Self::PREFIX_BYTES,
        };
        let (_, depth) = Self::owl_xml_structure();
        OwlXmlWriter::new(sink, limits).with_depth_limit(depth)
    }

    /// A reader for an ontology in Manchester syntax. Anonymous individuals
    /// have the scope that the ordering stage gives them.
    pub(crate) fn manchester_reader<R: AsyncRead + Unpin>(
        &self,
        source: R,
    ) -> ManchesterReader<R> {
        let limits = DocumentLimits {
            token_bytes: self.event_bytes,
            prefixes:    self.name_bytes() / Self::PREFIX_BYTES,
        };
        ManchesterReader::new(source, limits)
            .with_axiom_operand_limit(Self::nonzero(Self::MAX_AXIOM_NODES))
            .with_annotation_depth_limit(Self::nonzero(
                ManchesterLimits::MAX_DEPTH,
            ))
            .with_event_bytes_limit(Self::nonzero(Self::MAX_AXIOM_BYTES))
            .with_blank_scope(LabellingStage::scope())
    }

    /// What a class expression or a data range in Manchester syntax may take.
    pub(crate) const fn manchester_expressions(&self) -> ManchesterLimits {
        ManchesterLimits {
            input_bytes: Self::nonzero(Self::MAX_AXIOM_BYTES),
            iri_bytes:   self.event_bytes,
            depth:       ManchesterLimits::MAX_DEPTH,
        }
    }

    /// A writer that allows what the reader does.
    pub(crate) fn manchester_writer<W: AsyncWrite + Unpin>(
        &self,
        sink: W,
    ) -> ManchesterWriter<W> {
        let limits = RenderLimits {
            output_bytes: Self::nonzero(Self::MAX_AXIOM_BYTES),
            iri_bytes:    self.event_bytes,
            depth:        ManchesterLimits::MAX_DEPTH,
        };
        ManchesterWriter::new(sink, limits)
            .expect("the depth is the largest one that is allowed")
            .with_annotation_depth_limit(Self::nonzero(
                ManchesterLimits::MAX_DEPTH,
            ))
            .with_blank_scope(LabellingStage::scope())
    }

    /// A reader for an ontology in OWL/JSON. Anonymous individuals have the
    /// scope that the ordering stage gives them. Named graphs are refused,
    /// because no part of an ontology says in which graph it is.
    pub(crate) fn owl_json_reader<R: AsyncRead + Unpin>(
        &self,
        source: R,
    ) -> OwlJsonReader<R> {
        let limits = OwlJsonLimits {
            line_bytes: Self::nonzero(Self::MAX_LINE_BYTES),
            nesting_depth: NestingDepth::MAX,
            operands: Self::nonzero(Self::MAX_AXIOM_NODES),
            prefixes: self.name_bytes() / Self::PREFIX_BYTES,
            expanded_bytes: Self::nonzero(Self::MAX_AXIOM_BYTES),
            ..OwlJsonLimits::default()
        };
        let options = OwlJsonReadOptions::default()
            .with_graphs(GraphHandling::Reject)
            .with_limits(limits);
        OwlJsonReader::new(source, LabellingStage::scope(), options)
    }

    /// The most parts of an axiom, and how deep they may nest.
    const fn owl_xml_structure() -> (NonZeroUsize, NonZeroUsize) {
        (
            Self::nonzero(Self::MAX_AXIOM_NODES),
            Self::nonzero(OwlXmlConfig::MAX_DEPTH),
        )
    }

    /// The size of an axiom is limited in bytes, so only the depth has a limit
    /// of its own.
    fn axiom_structure() -> StructureLimits {
        let depth = Self::nonzero(StructureLimits::MAX_DEPTH);
        let count = Self::nonzero(Self::MAX_AXIOM_BYTES);
        StructureLimits::new()
            .with_class_operands(count)
            .with_chain_members(count)
            .with_list_operands(count)
            .with_expression_depth(depth)
            .with_expression_nodes(count)
            .with_annotation_depth(depth)
            .with_annotation_nodes(count)
    }

    /// The configuration of the reader for the RDFa in a web page.
    pub(crate) fn rdfa_reader(
        &self,
        base: Option<&DocumentBase>,
    ) -> RdfaConfig {
        let length = ByteLimit::new(Self::nonzero(Self::MAX_PAGE_BYTES));
        let depth = Self::nonzero(Self::MAX_ELEMENT_DEPTH);
        let config = match base {
            Some(base) => RdfaConfig::new(base.as_iri().clone(), length, depth),
            None => RdfaConfig::without_base(length, depth),
        };
        let config = config
            .with_blank_node_scope(Self::scope())
            .with_declared_prefixes(self.name_bytes)
            .with_element_limit(self.event_bytes);
        if self.is_decoded {
            config.with_encoding(PageEncoding::UTF_8)
        } else {
            config
        }
    }

    /// The scope of the blank nodes of a document. They do not leave it.
    pub(crate) fn scope() -> Iri<String> {
        Iri::parse("urn:graphfmt:document")
            .expect("the scope is an IRI")
            .into()
    }

    const fn nonzero(value: usize) -> NonZeroUsize {
        match NonZeroUsize::new(value) {
            Some(value) => value,
            None => NonZeroUsize::MIN,
        }
    }
}

impl Default for FormatBudget {
    fn default() -> Self {
        Self {
            ordering:    OrderingLimits::default(),
            event_bytes: Self::nonzero(16 * 1024 * 1024),
            name_bytes:  Self::nonzero(16 * 1024 * 1024),
            is_decoded:  false,
        }
    }
}
