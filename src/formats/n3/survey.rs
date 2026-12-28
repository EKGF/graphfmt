//! [`Survey`] — what the prefixes of a document allow.

use {
    super::{
        declaration::Topic,
        meaning::Meaning,
        piece::{Piece, PieceKind},
        renames::Renames,
    },
    crate::{DirectedComments, FormatError, PrefixRename, ProjectPrefixes},
    iri_namespace::{
        BuiltInPrefixes,
        PrefixBinding,
        PrefixFinding,
        PrefixPrecedence,
        PrefixResolver,
        PrefixSource,
        TableDistance,
    },
    iri_rfc3987::Iri,
    std::{
        collections::{BTreeMap, BTreeSet},
        sync::Arc,
    },
};

/// What the declarations of a document are, and whether they can move to its
/// top without a change of meaning.
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is a fact of its own about the document"
)]
#[derive(Debug)]
pub(super) struct Survey {
    // bounded: by `left` bytes, as are the other sets.
    bindings:  BTreeMap<(Arc<str>, String), PrefixBinding>,
    labels:    BTreeSet<String>,
    /// The prefixes for relative IRIs. Nothing else can get them.
    reserved:  BTreeSet<String>,
    /// The namespaces of names that have no declared prefix to change.
    pinned:    BTreeSet<Meaning>,
    left:      usize,
    limit:     usize,
    can_move:  bool,
    /// Whether the empty prefix is used without a declaration before it.
    is_empty:  bool,
    has_base:  bool,
    /// Whether there was something other than a declaration.
    has_other: bool,
    /// Whether a declared namespace depends on the base.
    relative:  bool,
    /// The comments that can look different from what they say.
    directed:  DirectedComments,
}

/// The prefixes that a document gets.
pub(super) struct Choice {
    pub(super) names:    Renames,
    // bounded: a few for each prefix, as `renames`.
    pub(super) findings: Vec<PrefixFinding>,
    /// The changes that a `.namespaces` file causes.
    pub(super) renames:  Vec<PrefixRename>,
}

impl Survey {
    /// What an entry takes beside its text.
    const OVERHEAD: usize = 256;

    /// A survey that may keep `limit` bytes.
    pub(super) const fn new(limit: usize) -> Self {
        Self {
            bindings: BTreeMap::new(),
            labels: BTreeSet::new(),
            reserved: BTreeSet::new(),
            pinned: BTreeSet::new(),
            left: limit,
            limit,
            can_move: true,
            is_empty: false,
            has_base: false,
            has_other: false,
            relative: false,
            directed: DirectedComments::NONE,
        }
    }

    /// Whether the declarations can move to the top, as far as is known.
    pub(super) const fn can_move(&self) -> bool { self.can_move }

    pub(super) const fn directed(&self) -> DirectedComments { self.directed }

    pub(super) fn observe(&mut self, piece: &Piece) -> Result<(), FormatError> {
        match piece.kind {
            PieceKind::Comment { .. } => {
                let found = DirectedComments::of(&piece.text, piece.position);
                self.directed.add(found);
            },
            PieceKind::Declaration => self.declare(piece)?,
            PieceKind::Name(length) => {
                self.has_other = true;
                if !self.labels.contains(&piece.text[..length]) {
                    self.pin(piece)?;
                }
            },
            PieceKind::BareName => {
                self.has_other = true;
                self.pin(piece)?;
            },
            _ => self.has_other = true,
        }
        Ok(())
    }

    /// A name whose prefix cannot change: there is no declaration of it, or it
    /// is not written.
    fn pin(&mut self, piece: &Piece) -> Result<(), FormatError> {
        self.is_empty |= !self.labels.contains("");
        if let Some(meaning) = &piece.meaning &&
            !self.pinned.contains(meaning)
        {
            self.spend(meaning.len())?;
            self.pinned.insert(meaning.clone());
        }
        Ok(())
    }

    fn spend(&mut self, bytes: usize) -> Result<(), FormatError> {
        let left = self.left.checked_sub(bytes + Self::OVERHEAD);
        self.left =
            left.ok_or(FormatError::Namespaces { limit: self.limit })?;
        Ok(())
    }

    fn declare(&mut self, piece: &Piece) -> Result<(), FormatError> {
        let Some(declaration) = &piece.declaration else {
            return Ok(());
        };
        let is_relative = declaration.is_relative();
        let label = match declaration.topic() {
            // `Split` knows whether it moves, whatever the others do.
            Topic::Version => return Ok(()),
            Topic::Base => {
                // Whatever is relative has another meaning behind another
                // base.
                self.can_move &= piece.depth == 0 &&
                    !self.has_base &&
                    !self.has_other &&
                    !self.relative;
                self.has_base = true;
                return Ok(());
            },
            Topic::Prefix(label) => label,
        };
        self.can_move &= piece.depth == 0;
        self.relative |= is_relative;
        let is_new = !self.labels.contains(label.as_str());
        self.can_move &=
            is_new && !(self.is_empty && label.as_str().is_empty());
        let Some(meaning) = declaration.meaning() else {
            return Ok(());
        };
        let label_text = label.as_str().to_owned();
        let Some(namespace) = meaning.absolute() else {
            if !self.reserved.contains(&label_text) {
                self.spend(2 * label_text.len())?;
                self.labels.insert(label_text.clone());
                self.reserved.insert(label_text);
            }
            return Ok(());
        };
        let key = (Arc::clone(namespace), label_text);
        if self.bindings.contains_key(&key) {
            return Ok(());
        }
        self.spend(2 * namespace.len() + 3 * key.1.len())?;
        let Ok(iri) = Iri::parse_owned(namespace.as_ref().to_owned()) else {
            return Ok(());
        };
        self.labels.insert(key.1.clone());
        self.bindings
            .insert(key, PrefixBinding::new(label.clone(), iri));
        Ok(())
    }

    /// Choose the prefixes. Those of the document stay, unless the project has
    /// others and `precedence` says that these win.
    pub(super) fn choose(
        &self,
        project: &ProjectPrefixes,
        precedence: PrefixPrecedence,
    ) -> Choice {
        let mut resolver = PrefixResolver::new().with_precedence(precedence);
        let document: Vec<PrefixBinding> =
            self.bindings.values().cloned().collect();
        resolver.declare_all(PrefixSource::Document, document.iter().cloned());
        let mut distance = TableDistance::NEAREST;
        for table in project.tables() {
            let usable = table.bindings().filter(|it| self.can_get(it));
            resolver
                .declare_all(PrefixSource::Project(distance), usable.cloned());
            distance = distance.above();
        }
        let built_in = BuiltInPrefixes::bindings();
        resolver.declare_all(
            PrefixSource::BuiltIn,
            built_in.filter(|it| self.can_get(it)),
        );
        for binding in &document {
            if let Some(namespace) = binding.namespace().as_iri() {
                resolver.require(&namespace);
            }
        }
        let resolution = resolver.resolve();
        let mut choice = Choice {
            names:    Renames::default(),
            renames:  Vec::new(),
            findings: resolution.findings().to_vec(),
        };
        if precedence != PrefixPrecedence::ProjectFirst {
            // Every prefix stays, so no two of them are in conflict.
            choice.findings.retain(|finding| {
                matches!(finding, PrefixFinding::NearDuplicate { .. })
            });
            return choice;
        }
        choice.renames = PrefixRename::all(&document, &resolution);
        for prefix in resolution.prefixes() {
            let binding = prefix.binding();
            let namespace: Arc<str> = Arc::from(binding.namespace().as_str());
            choice.names.add(namespace, binding.label().clone());
        }
        choice
    }

    /// Whether a prefix of another source can be used in the document.
    fn can_get(&self, binding: &PrefixBinding) -> bool {
        let label = binding.label().as_str();
        let is_taken = self.reserved.contains(label) ||
            (!self.pinned.is_empty() && label.is_empty());
        let namespace = Arc::from(binding.namespace().as_str());
        !is_taken && !self.pinned.contains(&Meaning::Absolute(namespace))
    }
}
