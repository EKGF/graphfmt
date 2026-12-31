import {
  commands,
  Disposable,
  type DocumentFilter,
  EndOfLine,
  type ExtensionContext,
  env,
  type LogOutputChannel,
  languages,
  type TextDocument,
  TextEdit,
  Uri,
  window,
  workspace,
} from 'vscode';
import {
  CloseAction,
  type CloseHandlerResult,
  DidChangeConfigurationNotification,
  ErrorAction,
  type ErrorHandler,
  LanguageClient,
  RevealOutputChannelOn,
} from 'vscode-languageclient/node';
import { GraphfmtExecutable } from './executable.ts';
import { type NextStep, StartupProblem } from './problem.ts';
import { ServerSettings } from './settings.ts';

const SECTION = 'graphfmt';
const INSTALL_PAGE = 'https://ekgf.org/graphfmt/install/';

/**
 * RDF/XML and OWL/XML by the name of the file, because most XML is neither. JSON-LD and OWL/JSON also by their names, for
 * people who told VS Code that it is JSON. OWL functional and Manchester syntax also by their names, because
 * extensions do not agree on their languages. The others by their language.
 */
const DOCUMENTS: DocumentFilter[] = [
  { scheme: 'file', language: 'turtle' },
  { scheme: 'untitled', language: 'turtle' },
  { scheme: 'file', language: 'trig' },
  { scheme: 'untitled', language: 'trig' },
  { scheme: 'file', language: 'ntriples' },
  { scheme: 'untitled', language: 'ntriples' },
  { scheme: 'file', language: 'nquads' },
  { scheme: 'untitled', language: 'nquads' },
  { scheme: 'file', language: 'n3' },
  { scheme: 'untitled', language: 'n3' },
  { scheme: 'file', language: 'jsonld' },
  { scheme: 'untitled', language: 'jsonld' },
  { scheme: 'file', language: 'owl-functional' },
  { scheme: 'untitled', language: 'owl-functional' },
  { scheme: 'file', language: 'owl-manchester' },
  { scheme: 'untitled', language: 'owl-manchester' },
  { scheme: 'file', language: 'owl-json' },
  { scheme: 'untitled', language: 'owl-json' },
  { scheme: 'file', pattern: '**/*.{rdf,owl,ofn,owx,omn,owj,owjl,jsonld}' },
];

/** Runs `graphfmt lsp` from the first graph file that is opened. */
export class GraphfmtServer implements Disposable {
  readonly #context: ExtensionContext;
  readonly log: LogOutputChannel;
  readonly #subscriptions: Disposable;
  #client: LanguageClient | undefined;
  /** Starting and stopping happen one after the other. */
  #turn: Promise<void> = Promise.resolve();
  #needed = false;

  constructor(context: ExtensionContext) {
    this.#context = context;
    this.log = window.createOutputChannel('graphfmt', { log: true });
    this.#subscriptions = Disposable.from(
      this.log,
      workspace.onDidOpenTextDocument((document) => this.#opened(document)),
      workspace.onDidChangeConfiguration(async (event) => {
        if (event.affectsConfiguration(`${SECTION}.path`)) {
          await this.#restart();
        } else if (event.affectsConfiguration(SECTION)) {
          await this.#sendSettings();
        }
      }),
    );
  }

  async startWhenNeeded(): Promise<void> {
    await Promise.all(workspace.textDocuments.map((document) => this.#opened(document)));
  }

  /** The running server, which can convert; or nothing, after a message that says why. */
  async converting(): Promise<LanguageClient | undefined> {
    this.#needed = true;
    await this.#inTurn(async () => {
      if (!this.#client) {
        await this.#startClient();
      }
    });
    const client = this.#client;
    const extras: unknown = client?.initializeResult?.capabilities.experimental;
    if (client && !canConvert(extras)) {
      this.#report(StartupProblem.cannotConvert());
      return undefined;
    }
    return client;
  }

  stop(): Promise<void> {
    return this.#inTurn(() => this.#stopClient());
  }

  dispose(): void {
    this.#subscriptions.dispose();
  }

  async #opened(document: TextDocument): Promise<void> {
    if (!this.#needed && languages.match(DOCUMENTS, document) > 0) {
      this.#needed = true;
      await this.#inTurn(() => this.#startClient());
    }
  }

  async #restart(): Promise<void> {
    if (this.#needed) {
      await this.#inTurn(async () => {
        await this.#stopClient();
        await this.#startClient();
      });
    }
  }

  #inTurn(action: () => Promise<void>): Promise<void> {
    this.#turn = this.#turn.then(action).catch((error: unknown) => {
      this.log.error(error instanceof Error ? error : String(error));
    });
    return this.#turn;
  }

  async #startClient(): Promise<void> {
    const executable = GraphfmtExecutable.choose(
      workspace.getConfiguration(SECTION).get<string>('path', ''),
      this.#context.extensionPath,
    );
    const problem = await executable.problem();
    if (problem) {
      this.#report(problem);
      return;
    }
    this.log.info(`Starting ${executable.path}`);
    const closed = new CloseHandler();
    const client = new LanguageClient(
      SECTION,
      'graphfmt',
      { command: executable.path, args: ['lsp'], options: { cwd: executable.folder } },
      {
        documentSelector: DOCUMENTS as { language: string }[],
        errorHandler: closed,
        initializationOptions: readSettings(),
        outputChannel: this.log,
        // `#startClient` shows its own message, with a next step.
        initializationFailedHandler: () => false,
        // The server tells the user why it refused a file; one message is enough.
        revealOutputChannelOn: RevealOutputChannelOn.Never,
        middleware: {
          provideDocumentFormattingEdits: async (document, options, token, next) =>
            withLineFeeds(document, await next(document, options, token)),
        },
      },
    );
    try {
      await client.start();
      closed.handOver(client.createDefaultErrorHandler());
      this.#client = client;
    } catch (error) {
      this.#report(await executable.explain(error, this.#extensionVersion));
    }
  }

  async #stopClient(): Promise<void> {
    const client = this.#client;
    this.#client = undefined;
    await client?.dispose();
  }

  /** In turn, because a program that is starting has been given the settings from before. */
  #sendSettings(): Promise<void> {
    return this.#inTurn(async () => {
      await this.#client?.sendNotification(DidChangeConfigurationNotification.type, {
        settings: { [SECTION]: readSettings() },
      });
    });
  }

  get #extensionVersion(): string {
    const manifest: unknown = this.#context.extension.packageJSON;
    return typeof manifest === 'object' && manifest !== null && 'version' in manifest
      ? String(manifest.version)
      : '';
  }

  #report(problem: StartupProblem): void {
    this.log.error(problem.message);
    // Not awaited: the message can stay open for a long time.
    void window.showErrorMessage(problem.message, ...problem.steps).then(async (step) => {
      if (step) {
        await this.#take(step);
      }
    });
  }

  async #take(step: NextStep): Promise<void> {
    switch (step) {
      case 'Open Settings':
        await commands.executeCommand('workbench.action.openSettings', `${SECTION}.path`);
        return;
      case 'Show Log':
        this.log.show();
        return;
      case 'How to Install':
        await env.openExternal(Uri.parse(INSTALL_PAGE));
        return;
    }
  }
}

/** Never restarts a program that did not start; after that, does what VS Code does by default. */
class CloseHandler implements ErrorHandler {
  #running: ErrorHandler | undefined;

  handOver(running: ErrorHandler): void {
    this.#running = running;
  }

  error(...details: Parameters<ErrorHandler['error']>): ReturnType<ErrorHandler['error']> {
    return this.#running?.error(...details) ?? { action: ErrorAction.Shutdown, handled: true };
  }

  closed(): CloseHandlerResult | Promise<CloseHandlerResult> {
    return this.#running?.closed() ?? { action: CloseAction.DoNotRestart, handled: true };
  }
}

function canConvert(extras: unknown): boolean {
  return (
    typeof extras === 'object' &&
    extras !== null &&
    'graphfmtConvert' in extras &&
    extras.graphfmtConvert === true
  );
}

function readSettings(): ServerSettings {
  const configuration = workspace.getConfiguration(SECTION);
  return ServerSettings.read((name) => configuration.get(name));
}

/**
 * Both layouts end lines with a line feed on every system. VS Code would keep the CRLF of a
 * document, and `graphfmt --check` would then refuse the file. No list of edits means that graphfmt
 * leaves the document alone; an empty list does not.
 */
function withLineFeeds(
  document: TextDocument,
  edits: TextEdit[] | null | undefined,
): TextEdit[] | null | undefined {
  return edits && document.eol === EndOfLine.CRLF
    ? [...edits, TextEdit.setEndOfLine(EndOfLine.LF)]
    : edits;
}
