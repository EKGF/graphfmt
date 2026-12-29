//! [`LanguageServer`] — answers an editor.

use {
    super::{
        checking::{Checked, Due},
        client::Client,
        converting::{Convert, Extras, Targets},
        documents::Documents,
        failure::Failure,
        format::Press,
        framing::MessageLimit,
        position::Encoding,
        settings::{Accepted, Settings, SettingsError},
    },
    crate::{ExitCode, tool::Console},
    async_lsp::{
        ClientSocket,
        Error,
        MainLoop,
        concurrency::ConcurrencyBuilder,
        lsp_types::{
            Diagnostic,
            InitializeParams,
            InitializeResult,
            MessageType,
            OneOf,
            ServerCapabilities,
            ServerInfo,
            TextDocumentSyncCapability,
            TextDocumentSyncKind,
            TextDocumentSyncOptions,
            Url,
            notification,
            request,
        },
        router::Router,
        server::LifecycleLayer,
    },
    std::{
        io,
        num::NonZeroUsize,
        ops::ControlFlow,
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
        },
        time::Duration,
    },
    tokio::sync::Semaphore,
    tokio_util::compat::{TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt},
    tower_layer::Layer,
};

/// Whether the server goes on.
pub(super) type Next = ControlFlow<async_lsp::Result<()>>;

/// Answers an editor. Changes of documents are taken in the order in which
/// they come; formatting and reading for errors are tasks beside that.
pub(crate) struct LanguageServer {
    pub(super) client:      Client,
    pub(super) documents:   Documents,
    pub(super) settings:    Result<Settings, SettingsError>,
    pub(super) press:       Press,
    /// The requests that may wait or run.
    pub(super) queue:       Arc<Semaphore>,
    /// Finds the errors, one document at a time. It is another press, so that
    /// nobody has to wait for the other.
    pub(super) checker:     Press,
    /// The conversions that may wait or run. Each has a text of its own.
    pub(super) conversions: Arc<Semaphore>,
    is_shutdown:            Arc<AtomicBool>,
}

impl LanguageServer {
    /// The conversions that may wait for each other. A person asks for them
    /// one by one.
    const CONVERSIONS: usize = 4;
    /// How long nobody may type before a changed document is read for errors.
    const PAUSE: Duration = Duration::from_millis(300);
    /// The formatting requests that may wait for each other.
    const QUEUE: usize = 64;
    /// The requests that the protocol library lets in. It must never reach
    /// this: it would read no message then, not even one that cancels. More
    /// than `QUEUE` cannot be open, because the others are refused at once.
    const REQUESTS: NonZeroUsize = NonZeroUsize::new(1024).unwrap();

    /// Serve the editor on standard input and output until it leaves.
    ///
    /// # Errors
    ///
    /// Only when standard error cannot be written.
    pub(crate) async fn serve(mut console: Console) -> io::Result<ExitCode> {
        let (press, checker) = (Press::default(), Press::default());
        let presses = [press.clone(), checker.clone()];
        let is_shutdown = Arc::new(AtomicBool::new(false));
        let server_flag = is_shutdown.clone();
        let (main_loop, _) = MainLoop::new_server(move |socket| {
            let server = Self::new(&socket, (press, checker), server_flag);
            let router = server.router();
            let router = ConcurrencyBuilder::new(Self::REQUESTS).layer(router);
            LifecycleLayer::default().layer(router)
        });
        let input = MessageLimit::new(tokio::io::stdin()).compat();
        let output = tokio::io::stdout().compat_write();
        let ended = Box::pin(main_loop.run_buffered(input, output)).await;
        let mut code = match ended {
            // It left, or it is gone.
            Ok(()) | Err(Error::Eof) => {
                if is_shutdown.load(Ordering::Relaxed) {
                    ExitCode::Success
                } else {
                    ExitCode::WouldChange
                }
            },
            Err(error) => {
                let line = format!("graphfmt lsp: error: {error}\n");
                console.warn(&line).await?;
                ExitCode::Io
            },
        };
        for press in presses {
            if let Err(error) = press.close().await {
                let line = format!("graphfmt lsp: error: {error}\n");
                console.warn(&line).await?;
                code = code.then(ExitCode::Io);
            }
        }
        Ok(code)
    }

    fn new(
        socket: &ClientSocket,
        (press, checker): (Press, Press),
        is_shutdown: Arc<AtomicBool>,
    ) -> Self {
        Self {
            client: Client::new(socket.clone()),
            documents: Documents::new(),
            settings: Ok(Settings::default()),
            press,
            queue: Arc::new(Semaphore::new(Self::QUEUE)),
            checker,
            conversions: Arc::new(Semaphore::new(Self::CONVERSIONS)),
            is_shutdown,
        }
    }

    fn router(self) -> Router<Self> {
        let mut router = Router::new(self);
        router
            .request::<request::Initialize, _>(|server, params| {
                std::future::ready(Ok(server.initialize(params)))
            })
            .request::<request::Shutdown, _>(|server, ()| {
                server.is_shutdown.store(true, Ordering::Relaxed);
                std::future::ready(Ok(()))
            })
            .request::<request::Formatting, _>(Self::format)
            .request::<Targets, _>(|server, params| {
                std::future::ready(server.targets(&params))
            })
            .request::<Convert, _>(Self::convert)
            .notification::<notification::DidOpenTextDocument>(
                |server, params| {
                    let uri = params.text_document.uri.clone();
                    let document = server.documents.open(params.text_document);
                    Self::plan(&server.client, uri, document, Duration::ZERO)
                },
            )
            .notification::<notification::DidChangeTextDocument>(
                |server, params| {
                    let uri = params.text_document.uri.clone();
                    match server.documents.change(params) {
                        Some(document) => {
                            let client = &server.client;
                            Self::plan(client, uri, document, Self::PAUSE)
                        },
                        None => Next::Continue(()),
                    }
                },
            )
            .notification::<notification::DidCloseTextDocument>(
                |server, params| server.close(params.text_document.uri),
            )
            .notification::<notification::DidChangeConfiguration>(
                |server, params| {
                    let Some(settings) = Settings::in_all(params.settings)
                    else {
                        return Next::Continue(());
                    };
                    let last = server.settings.clone();
                    server.set(settings);
                    if server.settings == last {
                        return Next::Continue(());
                    }
                    server.plan_all()
                },
            )
            // An editor may send what this server has no use for.
            .unhandled_notification(|_, _| Next::Continue(()))
            .event::<Due>(Self::check)
            .event::<Checked>(Self::publish);
        router
    }

    fn initialize(&mut self, params: InitializeParams) -> InitializeResult {
        let encoding = Encoding::negotiate(&params.capabilities);
        self.documents.encoding = encoding;
        if let Some(options) = params.initialization_options &&
            !options.is_null()
        {
            self.set(Settings::of_section(options));
        }
        let sync = TextDocumentSyncOptions {
            open_close: Some(true),
            change: Some(TextDocumentSyncKind::INCREMENTAL),
            ..TextDocumentSyncOptions::default()
        };
        InitializeResult {
            capabilities: ServerCapabilities {
                position_encoding: Some(encoding.kind()),
                text_document_sync: Some(TextDocumentSyncCapability::Options(
                    sync,
                )),
                document_formatting_provider: Some(OneOf::Left(true)),
                experimental: serde_json::to_value(Extras::ALL).ok(),
                ..ServerCapabilities::default()
            },
            server_info:  Some(ServerInfo {
                name:    env!("CARGO_PKG_NAME").to_owned(),
                version: Some(env!("CARGO_PKG_VERSION").to_owned()),
            }),
        }
    }

    /// Take new settings. With settings that are not valid nothing is
    /// formatted: the old ones, or the defaults, would be a surprise.
    fn set(&mut self, settings: Result<Accepted, SettingsError>) {
        self.settings = match settings {
            Ok((settings, unknown)) => {
                for name in unknown {
                    let line = format!("there is no setting '{name}'");
                    self.client.log(MessageType::WARNING, line);
                }
                Ok(settings)
            },
            Err(error) => {
                self.client.show(None, &Failure::from(error.clone()));
                Err(error)
            },
        };
    }

    fn close(&mut self, uri: Url) -> Next {
        if let Some(document) = self.documents.close(&uri) &&
            document.syntax.is_some()
        {
            self.diagnose(uri, None, Vec::new());
        }
        Next::Continue(())
    }

    /// Tell the editor the errors in a document. After `shutdown` it wants to
    /// know nothing more: only answers and `exit` may follow.
    pub(super) fn diagnose(
        &self,
        uri: Url,
        version: Option<i32>,
        diagnostics: Vec<Diagnostic>,
    ) {
        if !self.is_shutdown.load(Ordering::Relaxed) {
            self.client.diagnose(uri, version, diagnostics);
        }
    }
}
