//! How the server finds the errors in a document.

use {
    super::{
        client::Client,
        document::{Document, Snapshot},
        input::Input,
        position::{Cursor, Encoding},
        server::{LanguageServer, Next},
    },
    crate::{CanonicalFormatter, FormatBudget, FormatError},
    async_lsp::lsp_types::{
        Diagnostic,
        DiagnosticSeverity,
        MessageType,
        Range,
        Url,
    },
    std::{sync::Arc, time::Duration},
    tokio_util::task::AbortOnDropHandle,
};

/// It is time to read a document for errors.
pub(super) struct Due {
    uri:     Url,
    version: i32,
}

/// A version of a document was read.
pub(super) struct Checked {
    uri:        Url,
    version:    i32,
    diagnostic: Option<Diagnostic>,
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
        let checks = Arc::clone(&self.checks);
        let encoding = self.documents.encoding;
        let target = uri.clone();
        let task = tokio::spawn(async move {
            let Ok(_place) = checks.acquire().await else {
                return;
            };
            let diagnostic = Self::read(&snapshot, encoding).await;
            client.checked(Checked { uri, version, diagnostic });
        });
        if let Some(document) = self.documents.get_mut(&target) {
            document.set_check(AbortOnDropHandle::new(task));
        }
        Next::Continue(())
    }

    /// Read a whole document, and return its first error.
    async fn read(
        snapshot: &Snapshot,
        encoding: Encoding,
    ) -> Option<Diagnostic> {
        let text = &snapshot.text;
        let budget = FormatBudget::default();
        let checked = CanonicalFormatter::check(
            Input::new(Arc::clone(text)),
            text.len() as u64,
            snapshot.syntax,
            &budget,
        );
        let error = Box::pin(checked).await.err()?;
        let advice = error.base_advice(snapshot.syntax).unwrap_or_default();
        Some(Diagnostic {
            range: Self::range(&error, text, encoding),
            severity: Some(DiagnosticSeverity::ERROR),
            source: Some(env!("CARGO_PKG_NAME").to_owned()),
            message: format!("{error}{advice}"),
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
        let Checked { uri, version, diagnostic } = checked;
        let is_current = self
            .documents
            .get(&uri)
            .is_some_and(|it| it.version == version);
        if is_current {
            let diagnostics = diagnostic.into_iter().collect();
            self.diagnose(uri, Some(version), diagnostics);
        }
        Next::Continue(())
    }
}
