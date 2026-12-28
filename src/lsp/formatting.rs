//! How the server answers a request to format.

use {
    super::{
        failure::Failure,
        format::{Formatted, Order, Press},
        server::LanguageServer,
    },
    crate::Syntax,
    async_lsp::{
        ResponseError,
        lsp_types::{DocumentFormattingParams, TextEdit, Url},
    },
    std::sync::Arc,
    tokio::sync::Semaphore,
    tokio_util::task::AbortOnDropHandle,
};

impl LanguageServer {
    /// Format a document. The answer is `null` if graphfmt leaves the document
    /// alone, and an empty list only if it is formatted already. An editor may
    /// change more after formatting, such as line ends, and has to know.
    pub(super) fn format(
        &mut self,
        params: DocumentFormattingParams,
    ) -> impl Future<Output = Result<Option<Vec<TextEdit>>, ResponseError>>
    + Send
    + use<> {
        let uri = params.text_document.uri;
        let client = self.client.clone();
        let name = self.documents.get(&uri).map(|it| it.name.clone());
        let press = self.press.clone();
        let queue = Arc::clone(&self.queue);
        let order = self.order(uri);
        async move {
            let formatted = match order {
                Ok(Some(order)) => Self::run(press, &queue, order).await,
                Ok(None) => return Ok(None),
                Err(failure) => Err(failure),
            };
            match formatted {
                Ok(Formatted { edits, lines }) => {
                    for (kind, line) in lines {
                        client.log(kind, line);
                    }
                    Ok(edits)
                },
                Err(failure) => {
                    if failure.is_for_a_person() {
                        client.show(name.as_deref(), &failure);
                    }
                    Err(failure.response())
                },
            }
        }
    }

    /// What to do for a request, unless graphfmt leaves the document alone.
    fn order(&self, uri: Url) -> Result<Option<Order>, Failure> {
        let Some(snapshot) = self.documents.snapshot(&uri)? else {
            return Ok(None);
        };
        let syntax = snapshot.syntax().map_err(|error| {
            // There is no advice about a base in this error, for any syntax.
            Failure::format(error, &snapshot.text, Syntax::RdfXml)
        })?;
        let layout = self.settings.clone()?.layout(syntax)?;
        let encoding = self.documents.encoding;
        Ok(Some(Order { uri, snapshot, layout, encoding }))
    }

    /// Format in a task of its own, which ends with this future.
    async fn run(
        press: Press,
        queue: &Semaphore,
        order: Order,
    ) -> Result<Formatted, Failure> {
        let _place = queue.try_acquire().map_err(|_| Failure::Busy)?;
        let outdated = order.snapshot.outdated.clone();
        let task = tokio::spawn(press.format(order));
        let task = AbortOnDropHandle::new(task);
        tokio::select! {
            // A result for an old version is never sent.
            biased;
            () = outdated.cancelled() => Err(Failure::Outdated),
            formatted = task => formatted.unwrap_or(Err(Failure::Stopped)),
        }
    }
}
