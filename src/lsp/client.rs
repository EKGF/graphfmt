//! [`Client`] — what the server tells the editor.

use {
    super::{
        checking::{Checked, Due},
        failure::Failure,
    },
    async_lsp::{
        ClientSocket,
        lsp_types::{
            Diagnostic,
            LogMessageParams,
            MessageType,
            PublishDiagnosticsParams,
            ShowMessageParams,
            Url,
            notification::{LogMessage, PublishDiagnostics, ShowMessage},
        },
    },
    std::path::Path,
};

/// The editor. A message to one that is gone is dropped: the server ends then.
#[derive(Clone)]
pub(super) struct Client(ClientSocket);

impl Client {
    pub(super) const fn new(socket: ClientSocket) -> Self { Self(socket) }

    /// Add a line to the log, which nobody has to look at.
    pub(super) fn log(&self, typ: MessageType, message: String) {
        let params = LogMessageParams { typ, message };
        let _ = self.0.notify::<LogMessage>(params);
    }

    /// Show a person why their document stays as it is.
    pub(super) fn show(&self, name: Option<&Path>, failure: &Failure) {
        let message = match name {
            Some(name) => format!("graphfmt: {}: {failure}", name.display()),
            None => format!("graphfmt: {failure}"),
        };
        let params = ShowMessageParams { typ: MessageType::ERROR, message };
        let _ = self.0.notify::<ShowMessage>(params);
    }

    pub(super) fn diagnose(
        &self,
        uri: Url,
        version: Option<i32>,
        diagnostics: Vec<Diagnostic>,
    ) {
        let params = PublishDiagnosticsParams { uri, diagnostics, version };
        let _ = self.0.notify::<PublishDiagnostics>(params);
    }

    /// Tell the server itself that a document waits to be read for errors.
    pub(super) fn due(&self, due: Due) { let _ = self.0.emit(due); }

    /// Hand the result of a check to the server itself, which knows whether
    /// the document changed in the meantime.
    pub(super) fn checked(&self, checked: Checked) {
        let _ = self.0.emit(checked);
    }
}
