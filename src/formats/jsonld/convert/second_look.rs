//! [`SecondLook`] — reads a document again that was refused.

use {
    super::{super::tokens::Tokens, shared::Shared},
    crate::{DocumentBase, FormatBudget, FormatError},
    iri_rfc3987::IriRef,
    rdf_jsonld_codec::{DecodeError, JsonLdErrorCode, JsonToken},
    rdf_structural_model::DocumentPosition,
};

/// Finds what the reader does not tell with its error.
pub(super) struct SecondLook<'a> {
    pub(super) document: &'a Shared,
    pub(super) budget:   &'a FormatBudget,
    pub(super) base:     Option<&'a DocumentBase>,
}

/// What an error says about the place where it is.
#[derive(Clone, Copy)]
pub(super) struct Clue<'a> {
    /// A name or a value, as the document has it.
    text:    &'a str,
    /// What the object has in which the error is.
    keyword: Option<&'static str>,
}

impl<'a> Clue<'a> {
    pub(super) fn of(error: &'a DecodeError) -> Option<Self> {
        match error {
            DecodeError::Syntax(error) => {
                let text = error.detail();
                Some(Self { text, keyword: Self::keyword(error.code()) })
            },
            DecodeError::DataLoss(lost) if lost.position().is_none() => {
                Some(Self { text: lost.text(), keyword: None })
            },
            _ => None,
        }
    }

    const fn keyword(code: JsonLdErrorCode) -> Option<&'static str> {
        use JsonLdErrorCode as Code;
        match code {
            Code::InvalidValueObject |
            Code::InvalidValueObjectValue |
            Code::InvalidTypedValue |
            Code::InvalidLanguageTaggedString |
            Code::InvalidLanguageTaggedValue |
            Code::InvalidBaseDirection => Some("@value"),
            Code::InvalidIdValue => Some("@id"),
            Code::InvalidTypeValue => Some("@type"),
            Code::InvalidIndexValue => Some("@index"),
            Code::InvalidIncludedValue => Some("@included"),
            Code::InvalidNestValue => Some("@nest"),
            Code::InvalidReverseValue |
            Code::InvalidReversePropertyMap |
            Code::InvalidReversePropertyValue => Some("@reverse"),
            Code::InvalidSetOrListObject |
            Code::InvalidLanguageMapValue |
            Code::CollidingKeywords |
            Code::InvalidJsonLiteral => None,
            // All others are about a context, or its local copy.
            _ => Some("@context"),
        }
    }

    fn is_text(&self, text: &str) -> bool {
        match self.text {
            // It tells of a blank node only that it is one.
            "_:" => text.starts_with("_:"),
            "" => false,
            it => text == it,
        }
    }
}

impl SecondLook<'_> {
    /// Where the document has the address of a context.
    pub(super) async fn context(
        &self,
        iri: &str,
    ) -> Result<Option<DocumentPosition>, FormatError> {
        let mut tokens = Tokens::new(self.document.read().await?, self.budget);
        let mut depth = 0_usize;
        // How deep the innermost context is that is being read.
        let mut context = None;
        let mut is_context = false;
        while let Some(placed) = tokens.next().await? {
            match placed.token {
                JsonToken::StartObject | JsonToken::StartArray => {
                    depth += 1;
                    if is_context && context.is_none() {
                        context = Some(depth);
                    }
                },
                JsonToken::End => {
                    if context == Some(depth) {
                        context = None;
                    }
                    depth -= 1;
                },
                JsonToken::Name(name) => {
                    is_context = name.value() == "@context";
                    continue;
                },
                JsonToken::String(text)
                    if (is_context || context.is_some()) &&
                        self.is_address(&text.value(), iri) =>
                {
                    return Ok(Some(placed.start));
                },
                _ => {},
            }
            is_context = false;
        }
        Ok(None)
    }

    /// Where the `clue` is in the item that ends at `end`: the document, an
    /// object that it lists, or its context. If it is not there, where the
    /// item starts.
    pub(super) async fn inside(
        &self,
        clue: Clue<'_>,
        end: DocumentPosition,
    ) -> Result<Option<DocumentPosition>, FormatError> {
        let Some(start) = self.start_of(end).await? else {
            return Ok(Some(end));
        };
        let mut tokens = Tokens::new(self.document.read().await?, self.budget);
        let (mut keyword, mut count) = (None, 0_u64);
        while let Some(placed) = tokens.next().await? {
            let offset = placed.start.byte_offset();
            if offset >= end.byte_offset() {
                break;
            }
            if offset < start.byte_offset() {
                continue;
            }
            let is_name = matches!(placed.token, JsonToken::Name(_));
            if let JsonToken::Name(it) | JsonToken::String(it) = &placed.token {
                let it = it.value();
                if clue.is_text(&it) {
                    return Ok(Some(placed.start));
                }
                if is_name && clue.keyword == Some(it.as_ref()) {
                    keyword = Some(placed.start);
                    count += 1;
                }
            }
        }
        // With more of them, any of them can be the one.
        Ok(keyword.filter(|_| count == 1).or(Some(start)))
    }

    /// Where the object or array starts that ends before `end`.
    async fn start_of(
        &self,
        end: DocumentPosition,
    ) -> Result<Option<DocumentPosition>, FormatError> {
        let mut tokens = Tokens::new(self.document.read().await?, self.budget);
        // bounded: by the depth that the reader allows.
        let mut open = Vec::new();
        while let Some(placed) = tokens.next().await? {
            match placed.token {
                JsonToken::StartObject | JsonToken::StartArray => {
                    open.push(placed.start);
                },
                JsonToken::End => {
                    let start = open.pop();
                    if placed.start.byte_offset() + 1 >= end.byte_offset() {
                        return Ok(start);
                    }
                },
                _ => {},
            }
        }
        Ok(None)
    }

    fn is_address(&self, text: &str, iri: &str) -> bool {
        text == iri ||
            self.base.is_some_and(|base| {
                IriRef::parse(text)
                    .ok()
                    .and_then(|it| it.resolve_against(base.as_iri()).ok())
                    .is_some_and(|it| it.as_str() == iri)
            })
    }
}
