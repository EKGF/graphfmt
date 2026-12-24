//! [`Writer`] — the document, subject by subject.

use {
    super::{
        FormError,
        NameRole,
        indent::IndentedXml,
        namespaces::NamespaceTable,
    },
    iri_namespace::{RdfToolkitName, RdfToolkitNameError},
    iri_rfc3987::Iri,
    rdf_canonical_form::{NodeId, Property, SubjectTree, Value},
    rdf_structural_model::{Literal, LiteralFacets, Subject},
    std::borrow::Cow,
};

const RDF_TYPE: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#type";
const RDF_DESCRIPTION: &str =
    "http://www.w3.org/1999/02/22-rdf-syntax-ns#Description";
const OWL_THING: &str = "http://www.w3.org/2002/07/owl#Thing";
const XSD_STRING: &str = "http://www.w3.org/2001/XMLSchema#string";

/// The types that name the element of a subject even if it has others.
const ELEMENT_TYPES: [&str; 3] = [
    "http://www.w3.org/2002/07/owl#NamedIndividual",
    "http://www.w3.org/2002/07/owl#DatatypeProperty",
    "http://www.w3.org/2002/07/owl#ObjectProperty",
];

/// Writes the parts of one document into a buffer.
pub(crate) struct Writer<'a> {
    table: &'a NamespaceTable,
    /// The prefix of the RDF namespace.
    rdf:   String,
    xml:   IndentedXml,
}

/// The element of a subject.
struct Element {
    name: Cow<'static, str>,
    /// The type that the name stands for.
    kind: Option<String>,
}

impl<'a> Writer<'a> {
    /// When to hand the buffer over.
    const FULL: usize = 64 * 1024;

    pub(crate) fn new(table: &'a NamespaceTable) -> Self {
        Self {
            table,
            rdf: String::new(),
            xml: IndentedXml::default(),
        }
    }

    /// Write everything before the first subject.
    pub(crate) fn start(
        &mut self,
        base: Option<&Iri<String>>,
    ) -> Result<(), FormError> {
        let table = self.table;
        let root = format!("{}RDF", NamespaceTable::RDF);
        let root = self.element_name(&root, NameRole::Type)?;
        let rdf = root.prefix().to_owned();
        let root = Self::qualified(root);
        self.rdf = rdf;
        self.xml.raw("<?xml version=\"1.0\" encoding=\"UTF-8\"?>");
        self.xml.end_line();
        self.xml.raw("<!DOCTYPE rdf:RDF [");
        self.xml.deeper();
        for (prefix, namespace) in table.declarations() {
            self.xml.end_line();
            self.xml.raw("<!ENTITY ");
            self.xml.raw(prefix);
            self.xml.raw(" \"");
            self.xml.escaped(namespace)?;
            self.xml.raw("\">");
        }
        self.xml.shallower();
        self.xml.end_line();
        self.xml.raw("]>");
        self.xml.start_element(root);
        if let Some(base) = base {
            self.xml.attribute(&["xml:base"], None, base.as_str())?;
        }
        for (prefix, namespace) in table.declarations() {
            self.xml.end_line();
            self.xml.raw("xmlns:");
            self.xml.raw(prefix);
            self.xml.raw("=\"");
            self.xml.escaped(namespace)?;
            self.xml.raw("\"");
        }
        self.xml.characters("")?;
        self.xml.end_line();
        Ok(())
    }

    /// Write a top-level subject.
    pub(crate) fn subject(
        &mut self,
        tree: &SubjectTree,
    ) -> Result<(), FormError> {
        self.node(tree, tree.top())
    }

    pub(crate) fn end(&mut self) { self.xml.end_element(); }

    pub(crate) const fn is_full(&self) -> bool { self.xml.len() >= Self::FULL }

    pub(crate) fn take(&mut self) -> String { self.xml.take() }

    fn node(
        &mut self,
        tree: &SubjectTree,
        node: NodeId,
    ) -> Result<(), FormError> {
        let element = self.element(tree, node)?;
        self.xml.start_element(element.name);
        let subject = tree.subject(node);
        if let Subject::Iri(iri) = subject {
            let name = self.table.names().subject(iri.as_str());
            self.reference("about", iri, NameRole::Subject, name)?;
        }
        for property in tree.properties(node) {
            let hidden = match property.predicate().as_str() {
                RDF_TYPE => element.kind.as_deref(),
                _ => None,
            };
            self.property(tree, subject, property, hidden)?;
        }
        self.xml.end_element();
        if matches!(subject, Subject::Iri(_)) {
            self.xml.end_line();
        }
        Ok(())
    }

    /// The type that names the element of a subject: one of the three
    /// special ones, or else the only one.
    fn element(
        &self,
        tree: &SubjectTree,
        node: NodeId,
    ) -> Result<Element, FormError> {
        let types = tree
            .properties(node)
            .iter()
            .find(|property| property.predicate().as_str() == RDF_TYPE)
            .map_or(&[][..], Property::values);
        let is = |value: &Value, iri: &str| matches!(value, Value::Iri(value) if value.as_str() == iri);
        if types.iter().any(|value| is(value, RDF_DESCRIPTION)) {
            let subject = Self::named(tree.subject(node));
            return Err(FormError::DescriptionType { subject });
        }
        let special = ELEMENT_TYPES
            .into_iter()
            .find(|iri| types.iter().any(|value| is(value, iri)));
        let only = || {
            let mut others = types
                .iter()
                .filter(|value| types.len() < 2 || !is(value, OWL_THING));
            match (others.next(), others.next()) {
                (Some(Value::Iri(only)), None) => Some(only.as_str()),
                _ => None,
            }
        };
        if let Some(kind) = special.or_else(only) {
            match self.table.names().element(kind) {
                Ok(name) => {
                    let name = Self::qualified(name);
                    return Ok(Element { name, kind: Some(kind.to_owned()) });
                },
                // Without a prefix the type is written as a property.
                Err(RdfToolkitNameError::NoPrefix) => {},
                Err(reason) => {
                    return Err(Self::name_error(NameRole::Type, kind, reason));
                },
            }
        }
        Ok(Element { name: self.description(), kind: None })
    }

    /// Write one element per value, except for the value `hidden`.
    fn property(
        &mut self,
        tree: &SubjectTree,
        subject: &Subject,
        property: &Property,
        hidden: Option<&str>,
    ) -> Result<(), FormError> {
        let predicate = property.predicate().as_str();
        let name = self.element_name(predicate, NameRole::Property)?;
        let name = Self::qualified(name);
        for value in property.values() {
            match value {
                Value::Iri(iri) if hidden == Some(iri.as_str()) => {},
                Value::Iri(iri) => {
                    self.xml.empty_element(name.clone());
                    let object = self.table.names().attribute(iri.as_str());
                    self.reference("resource", iri, NameRole::Object, object)?;
                    self.xml.end_element();
                },
                Value::Literal(literal) => {
                    self.xml.start_element(name.clone());
                    self.literal(literal)?;
                    self.xml.end_element();
                },
                Value::Node(node) => {
                    self.xml.start_element(name.clone());
                    match tree.collection(*node) {
                        None => self.node(tree, *node)?,
                        Some(Ok(members)) => self.collection(tree, &members)?,
                        Some(Err(loss)) => {
                            return Err(FormError::Collection {
                                subject: Self::named(subject),
                                property: predicate.to_owned(),
                                loss,
                            });
                        },
                    }
                    self.xml.end_element();
                },
            }
        }
        Ok(())
    }

    fn collection(
        &mut self,
        tree: &SubjectTree,
        members: &[&Value],
    ) -> Result<(), FormError> {
        let rdf = self.rdf.clone();
        self.xml
            .attribute(&[&rdf, ":parseType"], None, "Collection")?;
        for member in members {
            match member {
                Value::Node(node) => self.node(tree, *node)?,
                Value::Iri(iri) => {
                    self.xml.start_element(self.description());
                    let name = self.table.names().attribute(iri.as_str());
                    self.reference("about", iri, NameRole::Object, name)?;
                    self.xml.end_element();
                },
                Value::Literal(_) => {
                    unreachable!("a collection has no literal members")
                },
            }
        }
        Ok(())
    }

    fn literal(&mut self, literal: &Literal<String>) -> Result<(), FormError> {
        let datatype = literal.metadata().datatype();
        match literal.metadata().facets() {
            LiteralFacets::Language(language) => {
                self.xml.attribute(&["xml:lang"], None, language.as_str())?;
            },
            LiteralFacets::None if datatype.as_str() == XSD_STRING => {},
            LiteralFacets::None => {
                let name = self.table.names().attribute(datatype.as_str());
                self.reference("datatype", datatype, NameRole::Datatype, name)?;
            },
            LiteralFacets::Directional { .. } => {
                unreachable!("the ordering stage refuses base directions")
            },
        }
        self.xml.characters(literal.lexical())
    }

    /// Write an attribute of the RDF namespace with an IRI as value.
    fn reference(
        &mut self,
        attribute: &str,
        iri: &Iri<String>,
        role: NameRole,
        name: Result<Option<RdfToolkitName<'_>>, RdfToolkitNameError>,
    ) -> Result<(), FormError> {
        let name = name
            .map_err(|reason| Self::name_error(role, iri.as_str(), reason))?;
        let (entity, text) = match name {
            Some(name) => (Some(name.prefix()), name.local()),
            None => (None, iri.as_str()),
        };
        let attribute = [self.rdf.as_str(), ":", attribute];
        self.xml.attribute(&attribute, entity, text)
    }

    fn element_name<'n>(
        &'n self,
        iri: &'n str,
        role: NameRole,
    ) -> Result<RdfToolkitName<'n>, FormError> {
        self.table
            .names()
            .element(iri)
            .map_err(|reason| Self::name_error(role, iri, reason))
    }

    fn description(&self) -> Cow<'static, str> {
        Cow::Owned(format!("{}:Description", self.rdf))
    }

    fn qualified(name: RdfToolkitName<'_>) -> Cow<'static, str> {
        Cow::Owned(format!("{}:{}", name.prefix(), name.local()))
    }

    fn name_error(
        role: NameRole,
        iri: &str,
        reason: RdfToolkitNameError,
    ) -> FormError {
        FormError::Name { role, iri: iri.to_owned(), reason }
    }

    fn named(subject: &Subject) -> String {
        match subject {
            Subject::Iri(iri) => format!("<{iri}>"),
            Subject::BlankNode(node) => format!("_:{}", node.label()),
            Subject::Extension(never) => match *never {},
        }
    }
}
