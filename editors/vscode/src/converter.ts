import {
  type LogOutputChannel,
  languages,
  ProgressLocation,
  type TextDocument,
  Uri,
  window,
  workspace,
} from 'vscode';
import type { LanguageClient } from 'vscode-languageclient/node';
import {
  type Converted,
  type ConvertRequest,
  type DocumentIdentity,
  knownLanguage,
  needsBase,
  Remarks,
  type Target,
} from './conversion.ts';
import type { GraphfmtServer } from './server.ts';

/** Shows a document in another format, as a new document that is not saved yet. */
export class DocumentConverter {
  readonly #server: GraphfmtServer;
  readonly #log: LogOutputChannel;

  constructor(server: GraphfmtServer) {
    this.#server = server;
    this.#log = server.log;
  }

  /**
   * The command. The explorer gives it the file, and then a list of files; a key or another
   * extension can also give the format.
   */
  async run(file?: unknown, format?: unknown): Promise<void> {
    try {
      await this.#convert(
        file instanceof Uri ? file : undefined,
        typeof format === 'string' ? format : undefined,
      );
    } catch (error) {
      this.#warn('error', error instanceof Error ? error.message : String(error));
    }
  }

  async #convert(file: Uri | undefined, format: string | undefined): Promise<void> {
    const document = file
      ? await workspace.openTextDocument(file)
      : window.activeTextEditor?.document;
    if (!document) {
      this.#warn('warning', 'Open the file that you want to convert first.');
      return;
    }
    const client = await this.#server.converting();
    if (!client) {
      // A message says why.
      return;
    }
    const identity = {
      uri: client.code2ProtocolConverter.asUri(document.uri),
      languageId: document.languageId,
    };
    const target = await this.#choose(client, identity, format);
    if (!target) {
      return;
    }
    const request = { ...identity, text: document.getText(), syntax: target.syntax };
    const converted = await this.#ask(client, document, target, request);
    if (converted) {
      await this.#show(target, converted);
    }
  }

  /** The format that a person picks, or the one that was asked for. */
  async #choose(
    client: LanguageClient,
    identity: DocumentIdentity,
    format: string | undefined,
  ): Promise<Target | undefined> {
    const targets = await client.sendRequest<Target[]>('graphfmt/targets', identity);
    if (format !== undefined) {
      const target = targets.find(({ syntax }) => syntax === format);
      if (!target) {
        throw new Error(`This document cannot be converted to "${format}".`);
      }
      return target;
    }
    const items = targets.map((target) => ({ label: target.name, target }));
    const picked = await window.showQuickPick(items, { placeHolder: 'Convert to' });
    return picked?.target;
  }

  /** Asks for the address of the document only if graphfmt cannot do without it. */
  async #ask(
    client: LanguageClient,
    document: TextDocument,
    target: Target,
    request: ConvertRequest,
  ): Promise<Converted | undefined> {
    try {
      return await this.#send(client, target, request);
    } catch (error) {
      if (!needsBase(error)) {
        throw error;
      }
    }
    const base = await window.showInputBox({
      title: `The address of ${workspace.asRelativePath(document.uri)} on the web`,
      prompt: 'It has relative links or IRIs, which are only complete with its address.',
      placeHolder: 'https://example.com/file',
      ignoreFocusOut: true,
    });
    return base ? this.#send(client, target, { ...request, base: base.trim() }) : undefined;
  }

  async #send(
    client: LanguageClient,
    target: Target,
    request: ConvertRequest,
  ): Promise<Converted | undefined> {
    return window.withProgress(
      {
        location: ProgressLocation.Notification,
        title: `Converting to ${target.name}`,
        cancellable: true,
      },
      async (_, token) => {
        try {
          return await client.sendRequest<Converted>('graphfmt/convert', request, token);
        } catch (error) {
          if (token.isCancellationRequested) {
            return undefined;
          }
          throw error;
        }
      },
    );
  }

  async #show(target: Target, converted: Converted): Promise<void> {
    const document = await workspace.openTextDocument({
      language: knownLanguage(target, await languages.getLanguages()),
      content: converted.text,
    });
    await window.showTextDocument(document, { preview: false });
    const remarks = new Remarks(converted.remarks);
    for (const note of remarks.notes) {
      this.#log.info(note);
    }
    for (const warning of remarks.warnings) {
      this.#log.warn(warning);
    }
    if (remarks.summary !== undefined) {
      this.#tell('warning', remarks.summary);
    }
  }

  #warn(kind: 'error' | 'warning', message: string): void {
    this.#log[kind === 'error' ? 'error' : 'warn'](message);
    this.#tell(kind, message);
  }

  #tell(kind: 'error' | 'warning', message: string): void {
    const show = kind === 'error' ? window.showErrorMessage : window.showWarningMessage;
    // Not awaited: the message can stay open for a long time.
    void show(`graphfmt: ${message}`, 'Show Log').then((step) => {
      if (step) {
        this.#log.show();
      }
    });
  }
}
