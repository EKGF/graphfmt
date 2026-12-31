//! [`WiderForm`] — what the OWL API writes and the W3C grammar does not have.

use {
    crate::SourceRemark,
    owl_manchester_codec::{Deviation, GrammarDeviation},
    owl_structural_model::Axiom,
    rdf_structural_model::DocumentPosition,
    std::{
        fmt,
        sync::{Arc, Mutex, PoisonError},
    },
};

/// A form of the OWL API, and so of Protégé and ROBOT, that the grammar of the
/// W3C does not have.
///
/// This is the one place that decides which of them are read and written, and
/// which are refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum WiderForm {
    /// `Class: ex:Pot and ex:Red`.
    ClassExpressionFrame,
    /// `ObjectProperty: inverse (ex:pours)`.
    InversePropertyFrame,
    /// Annotations between `Class:` and the name, which are those of the
    /// declaration.
    AnnotatedDeclaration,
    /// `HasKey: ex:street, ex:number`. The standard has spaces there, but no
    /// version of the OWL API that was tried reads those. So a key with more
    /// than one property is always written with commas.
    KeyCommas,
}

impl WiderForm {
    /// Whether graphfmt reads and writes this form.
    const fn is_kept(self) -> bool {
        match self {
            Self::ClassExpressionFrame |
            Self::AnnotatedDeclaration |
            Self::KeyCommas => true,
            // No version of the OWL API reads what the others write.
            Self::InversePropertyFrame => false,
        }
    }
}

/// The wider forms of a document, which its reader finds.
#[derive(Debug, Clone, Default)]
pub(super) struct FoundForms(Arc<Mutex<Found>>);

#[derive(Debug, Default)]
struct Found {
    // bounded: one for each form.
    kept:    Vec<Place>,
    /// The first form that is not kept.
    refused: Option<(WiderForm, DocumentPosition)>,
    /// Where the last frame about a class expression starts.
    frame:   Option<DocumentPosition>,
}

/// A form, how often it is there, and where it is first.
#[derive(Debug, Clone, Copy)]
struct Place {
    form:  WiderForm,
    count: u64,
    first: DocumentPosition,
}

impl Found {
    fn keep(&mut self, form: WiderForm, position: DocumentPosition) {
        if let Some(it) = self.kept.iter_mut().find(|it| it.form == form) {
            it.count += 1;
        } else {
            self.kept.push(Place { form, count: 1, first: position });
        }
    }
}

impl FoundForms {
    fn with<T>(&self, see: impl FnOnce(&mut Found) -> T) -> T {
        see(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    pub(super) fn add(&self, deviation: &Deviation) {
        let form = WiderForm::from(deviation.construct);
        let position = deviation.position;
        self.with(|found| {
            if form == WiderForm::ClassExpressionFrame {
                found.frame = Some(position);
            }
            if !form.is_kept() {
                found.refused.get_or_insert((form, position));
            } else if form != WiderForm::KeyCommas {
                // `see` counts the keys, also those with spaces.
                found.keep(form, position);
            }
        });
    }

    /// See an axiom that starts at `position`. A key with more than one
    /// property gets commas, whether it had them or not.
    pub(super) fn see(&self, axiom: &Axiom, position: DocumentPosition) {
        if let Axiom::HasKey { properties, .. } = axiom &&
            properties.object_properties().len() +
                properties.data_properties().len() >
                1
        {
            self.with(|found| found.keep(WiderForm::KeyCommas, position));
        }
    }

    /// The first form that graphfmt does not read, so far.
    pub(super) fn refused(&self) -> Option<(WiderForm, DocumentPosition)> {
        self.with(|found| found.refused)
    }

    /// Where the last frame about a class expression starts.
    pub(super) fn frame(&self) -> Option<DocumentPosition> {
        self.with(|found| found.frame)
    }

    /// What a person should know about these forms.
    pub(super) fn remarks(&self) -> Vec<SourceRemark> {
        self.with(|found| {
            let remark = |it: &Place| {
                SourceRemark::WiderForm {
                    form:  it.form,
                    count: it.count,
                    first: it.first,
                }
            };
            found.kept.iter().map(remark).collect()
        })
    }
}

impl From<GrammarDeviation> for WiderForm {
    fn from(construct: GrammarDeviation) -> Self {
        match construct {
            GrammarDeviation::ClassExpressionFrame => {
                Self::ClassExpressionFrame
            },
            GrammarDeviation::InversePropertyFrame => {
                Self::InversePropertyFrame
            },
            GrammarDeviation::AnnotationsBeforeName => {
                Self::AnnotatedDeclaration
            },
            GrammarDeviation::KeyCommas => Self::KeyCommas,
        }
    }
}

impl fmt::Display for WiderForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::ClassExpressionFrame => {
                "a class expression after `Class:`; the standard has only a \
                 name there"
            },
            Self::InversePropertyFrame => {
                "an inverse property after `ObjectProperty:`; the standard has \
                 only a name there"
            },
            Self::AnnotatedDeclaration => {
                "annotations before the name of a frame; the standard has none \
                 there"
            },
            Self::KeyCommas => {
                "a comma in `HasKey:`; the standard has only spaces there"
            },
        })
    }
}
