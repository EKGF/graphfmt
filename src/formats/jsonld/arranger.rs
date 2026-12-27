//! [`Arranger`] — puts the tokens of a document in their new order.

use {
    super::{
        aliases::Aliases,
        frame::{Content, Frame, Name},
        log::Log,
        members::{Member, Members, Names, SortedMembers, Text},
        record::Span,
        role::{self, MemberKey, Role},
    },
    crate::FormatError,
    rdf_jsonld_codec::{JsonToken, PlacedToken},
    rdf_structural_model::DocumentPosition,
    sort_governor::SorterHandle,
};

/// A value whose end was read.
struct Value {
    span:        Span,
    /// Where it started in the log at first.
    from:        u64,
    /// Whether the log has it behind what comes before it in the document.
    is_in_place: bool,
    key:         MemberKey,
    position:    DocumentPosition,
}

/// Writes the tokens of a document in a log, and puts the members of each
/// object, and the nodes of the graph, in order when it ends.
///
/// As long as an object can still change in the log, it is put in order there.
/// If not, the log gets another version of it, which refers to the parts of
/// the first one. So each byte is written a few times at most.
pub(super) struct Arranger<'a> {
    log:          Log,
    sorter:       &'a SorterHandle,
    aliases:      &'a Aliases,
    // bounded: the depth that the reader allows.
    open:         Vec<Frame>,
    /// The memory that the members of all of them take, and may take.
    member_bytes: usize,
    most:         usize,
    whole:        Option<Span>,
    /// Whether the document, or an object that it lists, has a keyword.
    has_keyword:  bool,
}

impl<'a> Arranger<'a> {
    pub(super) const fn new(
        log: Log,
        sorter: &'a SorterHandle,
        aliases: &'a Aliases,
        most: usize,
    ) -> Self {
        Self {
            log,
            sorter,
            aliases,
            open: Vec::new(),
            member_bytes: 0,
            most,
            whole: None,
            has_keyword: false,
        }
    }

    /// Add the next token of the document.
    pub(super) async fn add(
        &mut self,
        placed: PlacedToken,
    ) -> Result<(), FormatError> {
        self.log.relieve().await?;
        let PlacedToken { token, start: position } = placed;
        let start = self.log.end();
        if token == JsonToken::End {
            return self.end().await;
        }
        self.log.token(&token);
        match token {
            JsonToken::Name(written) => {
                let value = written.value().into_owned();
                self.has_keyword |=
                    self.is_at_top() && role::is_keyword(&value);
                if let Some(Frame {
                    content: Content::Object { name, .. },
                    ..
                }) = self.open.last_mut()
                {
                    *name = Some(Name { written, value, start, position });
                }
                return Ok(());
            },
            JsonToken::StartObject | JsonToken::StartArray => {
                let is_object = token == JsonToken::StartObject;
                let role = match self.open.last() {
                    Some(parent) => parent.child(is_object, self.aliases),
                    None if is_object => Role::Document,
                    None => Role::Other,
                };
                if let Some(parent) = self.open.last_mut() {
                    Self::show(parent, None, self.aliases);
                }
                let frame = Frame::new(role, is_object, start, position);
                self.open.push(frame);
                return Ok(());
            },
            _ => {},
        }
        if let Some(parent) = self.open.last_mut() {
            let text = match &token {
                JsonToken::String(text) => Some(text.value()),
                _ => None,
            };
            Self::show(parent, text.as_deref(), self.aliases);
        }
        let value = Value {
            span: start..self.log.end(),
            from: start,
            is_in_place: true,
            key: MemberKey::node(None),
            position,
        };
        self.value(value).await
    }

    /// Whether the innermost object is the document, or an item of it.
    fn is_at_top(&self) -> bool {
        match self.open.as_slice() {
            [_] => true,
            [first, _] => !matches!(first.content, Content::Object { .. }),
            _ => false,
        }
    }

    /// Let a node of the graph look at the member that has a value now.
    fn show(parent: &mut Frame, value: Option<&str>, aliases: &Aliases) {
        if parent.role == Role::Node &&
            let Content::Object { name: Some(name), iri, .. } =
                &mut parent.content
        {
            iri.see(&name.value, value, aliases);
        }
    }

    /// Give a complete value to the object or array that it is in.
    async fn value(&mut self, value: Value) -> Result<(), FormatError> {
        let Value { mut span, from, is_in_place, mut key, mut position } =
            value;
        let Some(parent) = self.open.last_mut() else {
            self.whole = Some(span);
            return Ok(());
        };
        match &mut parent.content {
            Content::Array { parts, next } => {
                if !is_in_place {
                    parts.extend([*next..from, span]);
                    *next = self.log.end();
                    parent.is_in_place = false;
                }
                return Ok(());
            },
            Content::Object { name, .. } => {
                let Some(name) = name.take() else {
                    return Ok(())
                };
                if is_in_place {
                    span.start = name.start;
                } else {
                    // The name again, and its value by reference.
                    let start = self.log.end();
                    self.log.token(&JsonToken::Name(name.written));
                    self.log.elsewhere(&span);
                    span = start..self.log.end();
                }
                position = name.position;
                key = MemberKey::member(parent.role, name.value);
            },
            Content::Graph(_) => {},
        }
        parent.is_in_place &= is_in_place;
        self.member_bytes += parent.count(&key);
        if let Some(members) = parent.members() {
            let member = Member { key, span, position };
            members.add(member, &mut self.log).await?;
        }
        self.relieve().await
    }

    /// If all members take too much memory, sort those of the object or graph
    /// with the most on disk.
    async fn relieve(&mut self) -> Result<(), FormatError> {
        while self.member_bytes > self.most {
            let longest = self.open.iter_mut().max_by_key(|it| it.member_bytes);
            let Some(frame) = longest.filter(|it| it.member_bytes > 0) else {
                break;
            };
            if let Some(members) = frame.members() {
                members.spill(self.sorter).await?;
            }
            frame.is_in_place = false;
            self.member_bytes -= std::mem::take(&mut frame.member_bytes);
        }
        Ok(())
    }

    /// The last object or array ends.
    async fn end(&mut self) -> Result<(), FormatError> {
        let Some(mut frame) = self.open.pop() else {
            return Ok(())
        };
        self.member_bytes -= frame.member_bytes;
        let key = frame.content.node_key();
        let position = frame.position;
        let (start, is_in_place) = match frame.content {
            Content::Array { parts, next } => {
                self.end_array(frame.start, &parts, next)
            },
            Content::Object { members, .. } => {
                let names = Names::Unique(None);
                self.end_members(
                    (frame.start, frame.is_in_place),
                    JsonToken::StartObject,
                    members,
                    names,
                )
                .await?
            },
            Content::Graph(members) => {
                self.end_members(
                    (frame.start, frame.is_in_place),
                    JsonToken::StartArray,
                    members,
                    Names::CanRepeat,
                )
                .await?
            },
        };
        let (span, from) = (start..self.log.end(), frame.start);
        self.value(Value { span, from, is_in_place, key, position })
            .await
    }

    /// Returns where the array starts, and whether it is in place.
    fn end_array(
        &mut self,
        start: u64,
        parts: &[Span],
        next: u64,
    ) -> (u64, bool) {
        if parts.is_empty() {
            self.log.token(&JsonToken::End);
            return (start, true);
        }
        let end = self.log.end();
        self.log.token(&JsonToken::StartArray);
        for part in parts.iter().chain([&(next..end)]) {
            self.log.elsewhere(part);
        }
        self.log.token(&JsonToken::End);
        (end, false)
    }

    /// Put the `members` in order. Returns where the object or the graph
    /// starts, and whether it is in place.
    async fn end_members(
        &mut self,
        (start, is_in_place): (u64, bool),
        first: JsonToken,
        members: Members,
        mut names: Names,
    ) -> Result<(u64, bool), FormatError> {
        let mut members = match members {
            Members::Listed(members) => members,
            Members::Sorting(sort) => {
                let sorted = SortedMembers::new(*sort, names).await?;
                return self.end_sorted(&first, sorted).await;
            },
        };
        let is_sorted = members.is_sorted_by(|a, b| a.key <= b.key);
        if !is_sorted {
            members.sort_by(|a, b| a.key.cmp(&b.key));
        }
        for member in &members {
            names.check(&member.key.name, member.position)?;
        }
        if is_sorted && is_in_place {
            self.log.token(&JsonToken::End);
            return Ok((start, true));
        }
        let spans = members.iter().map(|it| &it.span);
        if is_in_place && self.log.can_change(start) {
            self.log.rearrange(start + 1, spans);
            self.log.token(&JsonToken::End);
            return Ok((start, true));
        }
        let start = self.log.end();
        self.log.token(&first);
        for span in Self::joined(spans) {
            self.log.elsewhere(&span);
        }
        self.log.token(&JsonToken::End);
        Ok((start, false))
    }

    async fn end_sorted(
        &mut self,
        first: &JsonToken,
        mut members: SortedMembers,
    ) -> Result<(u64, bool), FormatError> {
        let start = self.log.end();
        self.log.token(first);
        while let Some(text) = members.next().await? {
            match text {
                Text::Here(bytes) => self.log.bytes(&bytes),
                Text::There(span) => self.log.elsewhere(&span),
            }
            self.log.relieve().await?;
        }
        self.log.token(&JsonToken::End);
        Ok((start, false))
    }

    /// Spans that follow each other in the log become one.
    fn joined<'s>(
        spans: impl Iterator<Item = &'s Span>,
    ) -> impl Iterator<Item = Span> {
        let mut spans = spans.cloned().peekable();
        std::iter::from_fn(move || {
            let mut joined = spans.next()?;
            while let Some(next) = spans.next_if(|it| it.start == joined.end) {
                joined.end = next.end;
            }
            Some(joined)
        })
    }

    /// The log, and where the document is in it. If `needs_keyword`, a
    /// document without a keyword is refused.
    pub(super) fn finish(
        self,
        needs_keyword: bool,
    ) -> Result<(Log, Span), FormatError> {
        match self.whole {
            Some(whole) if self.has_keyword || !needs_keyword => {
                Ok((self.log, whole))
            },
            _ => Err(FormatError::NoJsonLd),
        }
    }
}
