//! [`Members`] — the members of an object, or the nodes of a graph, in their
//! new order.

use {
    super::{log::Log, record::Span, role::MemberKey},
    crate::FormatError,
    futures_util::TryStreamExt,
    rdf_structural_model::DocumentPosition,
    sort_governor::{SortOutput, SortSession, SortSpec, SorterHandle},
    std::num::NonZeroU64,
};

/// One member, with its name, or one node.
#[derive(Debug)]
pub(super) struct Member {
    pub(super) key:      MemberKey,
    /// Where it is in the log.
    pub(super) span:     Span,
    pub(super) position: DocumentPosition,
}

/// Where the text of a sorted member is.
pub(super) enum Text {
    Here(Vec<u8>),
    There(Span),
}

/// Whether it is in the row itself, that text, the span in the log, the name,
/// and the offset and the line in the source.
type Row = (bool, Vec<u8>, (u64, u64), String, (u64, u64));

/// The rank and the name of a [`MemberKey`].
type SortKey = (u8, String);

/// The members of one object or graph so far.
pub(super) enum Members {
    // bounded: `Arranger::relieve` moves the longest to a sort when all of
    // them together have more than the budget for names.
    Listed(Vec<Member>),
    /// Many, which are sorted on disk.
    Sorting(Box<SortSession<SortKey, Row>>),
}

impl Members {
    /// Add one. A short one goes from the log to the sort, if there is one.
    pub(super) async fn add(
        &mut self,
        member: Member,
        log: &mut Log,
    ) -> Result<(), FormatError> {
        match self {
            Self::Listed(members) => members.push(member),
            Self::Sorting(sort) => {
                let text = log.take(&member.span);
                Self::sort(sort, member, text).await?;
            },
        }
        Ok(())
    }

    /// Go on with a sort on disk.
    pub(super) async fn spill(
        &mut self,
        sorter: &SorterHandle,
    ) -> Result<(), FormatError> {
        let Self::Listed(members) = self else {
            return Ok(());
        };
        let members = std::mem::take(members);
        let spec = SortSpec::new(0, 0).labelled("members");
        let mut sort = sorter.submit(spec).await?.into_session(false);
        for member in members {
            Self::sort(&mut sort, member, None).await?;
        }
        *self = Self::Sorting(Box::new(sort));
        Ok(())
    }

    async fn sort(
        sort: &mut SortSession<SortKey, Row>,
        member: Member,
        text: Option<Vec<u8>>,
    ) -> Result<(), FormatError> {
        let Member { key, span, position } = member;
        let is_here = text.is_some();
        let text = text.unwrap_or_default();
        let bytes = text.len() + 2 * key.name.len() + size_of::<Row>();
        let row = (
            is_here,
            text,
            (span.start, span.end),
            key.name.clone(),
            (position.byte_offset(), position.line().get()),
        );
        Ok(sort
            .push_with_size((key.rank, key.name), row, bytes)
            .await?)
    }
}

/// The members of an object in their new order. A name that comes twice is an
/// error.
pub(super) struct SortedMembers {
    rows:  SortOutput<Row>,
    names: Names,
}

impl SortedMembers {
    pub(super) async fn new(
        mut sort: SortSession<SortKey, Row>,
        names: Names,
    ) -> Result<Self, FormatError> {
        Ok(Self { rows: sort.finish().await?, names })
    }

    pub(super) async fn next(&mut self) -> Result<Option<Text>, FormatError> {
        let Some(row) = self.rows.try_next().await? else {
            self.rows.close().await?;
            return Ok(None);
        };
        let (is_here, text, (start, end), name, (offset, line)) = row;
        let line = NonZeroU64::new(line).unwrap_or(NonZeroU64::MIN);
        self.names
            .check(&name, DocumentPosition::new(offset, line))?;
        Ok(Some(
            if is_here {
                Text::Here(text)
            } else {
                Text::There(start..end)
            },
        ))
    }
}

/// Finds a name that an object has twice, in sorted names.
pub(super) enum Names {
    /// Nodes of a graph, which can come twice.
    CanRepeat,
    Unique(Option<String>),
}

impl Names {
    pub(super) fn check(
        &mut self,
        name: &str,
        position: DocumentPosition,
    ) -> Result<(), FormatError> {
        let Self::Unique(last) = self else {
            return Ok(());
        };
        if last.as_deref() == Some(name) {
            let name = name.to_owned();
            return Err(FormatError::RepeatedName { name, position });
        }
        *last = Some(name.to_owned());
        Ok(())
    }
}
