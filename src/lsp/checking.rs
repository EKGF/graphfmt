//! How the server finds what to mark in a document.

use {
    super::{
        client::Client,
        document::{Document, Snapshot},
        failure::Failure,
        position::{Cursor, Encoding},
        server::{LanguageServer, Next},
    },
    crate::{Comments, DirectedComments, ExitCode, FormatError, RelativeIris},
    async_lsp::lsp_types::{
        Diagnostic,
        DiagnosticSeverity,
        MessageType,
        Range,
        Url,
    },
    std::time::Duration,
    tokio_util::task::AbortOnDropHandle,
};

/// It is time to read a document for errors.
pub(super) struct Due {
    uri:     Url,
    version: i32,
}

/// A version of a document was read.
pub(super) struct Checked {
    uri:         Url,
    version:     i32,
    // bounded: an error and a warning.
    diagnostics: Vec<Diagnostic>,
}

impl LanguageServer {
    /// Read a document for errors after a pause, unless it changes again.
    pub(super) fn plan(
        client: &Client,
        uri: Url,
        document: &mut Document,
        pause: Duration,
    ) -> Next {
        if document.syntax.is_some() {
            let (client, version) = (client.clone(), document.version);
            let task = tokio::spawn(async move {
                tokio::time::sleep(pause).await;
                client.due(Due { uri, version });
            });
            document.set_check(AbortOnDropHandle::new(task));
        }
        Next::Continue(())
    }

    pub(super) fn check(&mut self, Due { uri, version }: Due) -> Next {
        let is_current = self
            .documents
            .get(&uri)
            .is_some_and(|it| it.version == version);
        if !is_current {
            return Next::Continue(());
        }
        let snapshot = match self.documents.snapshot(&uri) {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return Next::Continue(()),
            Err(failure) => {
                // Errors of a text that is not known any more are no help.
                let line = format!("{uri}: warning: {failure}");
                self.client.log(MessageType::WARNING, line);
                self.diagnose(uri, Some(version), Vec::new());
                return Next::Continue(());
            },
        };
        let client = self.client.clone();
        let checker = self.checker.clone();
        let encoding = self.documents.encoding;
        let options = self.reading(&snapshot);
        let target = uri.clone();
        let task = tokio::spawn(async move {
            let mut directed = DirectedComments::NONE;
            let read = checker.check(&snapshot, options, &mut directed);
            let error = match read.await {
                Ok(()) => None,
                Err(error) if error.exit_code() == ExitCode::Io => {
                    // This says nothing about the document.
                    let line = format!("{uri}: warning: {error}");
                    client.log(MessageType::WARNING, line);
                    None
                },
                Err(error) => {
                    Some(Self::diagnostic(&error, &snapshot, encoding))
                },
            };
            let warning = Self::warning(&directed, &snapshot, encoding);
            let diagnostics = error.into_iter().chain(warning).collect();
            client.checked(Checked { uri, version, diagnostics });
        });
        if let Some(document) = self.documents.get_mut(&target) {
            document.set_check(AbortOnDropHandle::new(task));
        }
        Next::Continue(())
    }

    /// What formatting would do with the comments and the relative IRIs of a
    /// document. A document that is not formatted with these settings is read
    /// without comments.
    fn reading(&self, snapshot: &Snapshot) -> (Comments, Option<RelativeIris>) {
        let settings = self.settings.as_ref().ok();
        settings
            .zip(snapshot.syntax().ok())
            .and_then(|(it, syntax)| it.layout(syntax).ok())
            .map_or((Comments::Remove, None), |it| {
                (it.comments(), it.relative_iris())
            })
    }

    /// Read all documents again, because the settings changed.
    pub(super) fn plan_all(&mut self) -> Next {
        for (uri, document) in self.documents.all_mut() {
            Self::plan(
                &self.client,
                uri.clone(),
                document,
                Duration::ZERO,
            )?;
        }
        Next::Continue(())
    }

    fn diagnostic(
        error: &FormatError,
        snapshot: &Snapshot,
        encoding: Encoding,
    ) -> Diagnostic {
        let syntax = snapshot.syntax().ok();
        let advice = syntax.map(|it| Failure::advice_while_typing(error, it));
        let advice = advice.unwrap_or_default();
        Diagnostic {
            range: Self::range(error, &snapshot.text, encoding),
            severity: Some(DiagnosticSeverity::ERROR),
            source: Some(env!("CARGO_PKG_NAME").to_owned()),
            message: format!("{error}{advice}"),
            ..Diagnostic::default()
        }
    }

    /// The mark on the first comment that can look different from what it
    /// says. It is about the text that a person sees now, so it is there too
    /// if formatting makes a note of the comment.
    fn warning(
        directed: &DirectedComments,
        snapshot: &Snapshot,
        encoding: Encoding,
    ) -> Option<Diagnostic> {
        let place = directed.first_place(&snapshot.text)?;
        let mut cursor = Cursor::new(&snapshot.text, encoding);
        let start = cursor.position(place.start);
        Some(Diagnostic {
            range: Range::new(start, cursor.position(place.end)),
            severity: Some(DiagnosticSeverity::WARNING),
            source: Some(env!("CARGO_PKG_NAME").to_owned()),
            message: directed.to_string(),
            ..Diagnostic::default()
        })
    }

    /// From where the error is to the end of the word there.
    fn range(error: &FormatError, text: &str, encoding: Encoding) -> Range {
        let start = error.position().map_or(0, |position| {
            usize::try_from(position.byte_offset()).unwrap_or(usize::MAX)
        });
        let mut start = text.floor_char_boundary(start);
        if text[..start].ends_with('\r') && text[start..].starts_with('\n') {
            start -= 1;
        }
        let rest = &text[start..];
        let end = start + rest.find(char::is_whitespace).unwrap_or(rest.len());
        let mut cursor = Cursor::new(text, encoding);
        Range::new(cursor.position(start), cursor.position(end))
    }

    pub(super) fn publish(&mut self, checked: Checked) -> Next {
        let Checked { uri, version, diagnostics } = checked;
        let is_current = self
            .documents
            .get(&uri)
            .is_some_and(|it| it.version == version);
        if is_current {
            self.diagnose(uri, Some(version), diagnostics);
        }
        Next::Continue(())
    }
}
