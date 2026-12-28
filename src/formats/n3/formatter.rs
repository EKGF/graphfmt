//! [`N3Formatter`] — formats Notation3.

use {
    super::{
        header::Header,
        layout::Printer,
        proof::Proof,
        renames::Renames,
        split::Split,
        survey::{Choice, Survey},
    },
    crate::{
        DocumentSink,
        FormatBudget,
        FormatError,
        PrefixPrecedence,
        ProjectPrefixes,
        formats::store::Store,
        tool::Reporter,
    },
    rdf_n3_codec::ReadError,
    std::path::PathBuf,
    tokio::io::AsyncRead,
};

#[cfg(feature = "lsp")]
use super::tokens::Tokens;

/// What a caller can choose about Notation3.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct N3Options {
    pub(crate) keeps_comments: bool,
    pub(crate) precedence:     PrefixPrecedence,
}

/// Formats Notation3 in the order of the author.
pub(crate) struct N3Formatter {
    scratch: PathBuf,
    budget:  FormatBudget,
}

impl N3Formatter {
    /// A formatter that keeps long documents in the folder `scratch`.
    pub(crate) const fn new(scratch: PathBuf, budget: FormatBudget) -> Self {
        Self { scratch, budget }
    }

    /// Write the document in `source` to `sink`. Nothing is written before it
    /// is certain that the new document says the same. Returns whether two of
    /// its namespaces are almost equal.
    pub(crate) async fn format(
        &self,
        source: impl AsyncRead + Unpin + Send,
        project: &ProjectPrefixes,
        options: N3Options,
        reporter: &mut impl Reporter,
        sink: &mut impl DocumentSink,
    ) -> Result<bool, FormatError> {
        let budget = &self.budget;
        let keeps_comments = options.keeps_comments;
        let mut source = Store::filled(&self.scratch, source, |error| {
            ReadError::Io(error).into()
        })
        .await?;
        let unchanged = Renames::default();
        let (mut header, survey) =
            self.survey(&mut source, &unchanged, keeps_comments).await?;
        reporter
            .directed(survey.directed())
            .await
            .map_err(FormatError::Write)?;
        let choice = survey.choose(project, options.precedence);
        let is_doubtful = Self::report(&choice, reporter).await?;
        let names = &choice.names;
        if header.is_empty() && !names.is_empty() {
            // With other names the declarations may be able to move.
            (header, _) =
                self.survey(&mut source, names, keeps_comments).await?;
        }
        // Without a declaration to move, everything is in the body.
        let moves = !header.is_empty();
        if !moves {
            header = Header::new(0);
        }
        header.arrange(names);
        let split = Split::new(
            source.read().await?,
            budget,
            names,
            keeps_comments,
            moves,
        );
        let mut result = Store::new(&self.scratch);
        Printer::new(split, header.write())
            .print(&mut result)
            .await?;
        let before = Split::new(
            source.read().await?,
            budget,
            names,
            keeps_comments,
            moves,
        );
        let after = Split::new(
            result.read().await?,
            budget,
            &unchanged,
            keeps_comments,
            moves,
        );
        Proof::new(before, after).check(&header).await?;
        result.send(sink).await?;
        Ok(is_doubtful)
    }

    /// Read everything, and find what can move to the top.
    async fn survey(
        &self,
        source: &mut Store,
        names: &Renames,
        keeps_comments: bool,
    ) -> Result<(Header, Survey), FormatError> {
        let source = source.read().await?;
        let survey = Survey::new(self.budget.name_bytes());
        let mut split =
            Split::new(source, &self.budget, names, keeps_comments, true)
                .with_survey(survey);
        while split.next().await?.is_some() {}
        let (header, survey) = split.finish();
        Ok((header, survey.expect("it was given one")))
    }

    async fn report(
        choice: &Choice,
        reporter: &mut impl Reporter,
    ) -> Result<bool, FormatError> {
        reporter
            .renames(&choice.renames)
            .await
            .map_err(FormatError::Write)?;
        reporter
            .findings(&choice.findings)
            .await
            .map_err(FormatError::Write)
    }

    /// Read the document in `source`, and keep nothing.
    #[cfg(feature = "lsp")]
    pub(crate) async fn check(
        source: impl AsyncRead + Unpin + Send,
        budget: &FormatBudget,
    ) -> Result<(), FormatError> {
        let names = Renames::default();
        let mut tokens = Tokens::new(source, budget, &names, false);
        while tokens.next().await?.is_some() {}
        Ok(())
    }
}
