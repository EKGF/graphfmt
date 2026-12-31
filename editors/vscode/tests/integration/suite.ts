/** Runs inside VS Code, with the packaged extension installed. `run.ts` prepares the workspace. */
import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { copyFile, readFile, stat } from 'node:fs/promises';
import { join } from 'node:path';
import { promisify } from 'node:util';
import {
  ConfigurationTarget,
  commands,
  type Diagnostic,
  EndOfLine,
  extensions,
  languages,
  type TextDocument,
  TextEdit,
  Uri,
  window,
  workspace,
} from 'vscode';

const TIMEOUT_MS = 20_000;

type Test = readonly [name: string, body: () => Promise<void>];

function inWorkspace(name: string): string {
  const folder = workspace.workspaceFolders?.[0];
  assert.ok(folder, 'a folder is open');
  return join(folder.uri.fsPath, name);
}

async function open(name: string): Promise<TextDocument> {
  return workspace.openTextDocument(inWorkspace(name));
}

async function until<T>(what: string, attempt: () => T | Promise<T>): Promise<NonNullable<T>> {
  const end = Date.now() + TIMEOUT_MS;
  while (Date.now() < end) {
    const result = await attempt();
    if (result) {
      return result;
    }
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  throw new Error(`Waited too long until ${what}`);
}

async function edits(document: TextDocument): Promise<TextEdit[] | undefined> {
  return commands.executeCommand('vscode.executeFormatDocumentProvider', document.uri, {
    tabSize: 4,
    insertSpaces: true,
  });
}

/** Formats as a person does, and saves. */
async function formatAndSave(name: string): Promise<Buffer> {
  const document = await open(name);
  await window.showTextDocument(document);
  // This command of VS Code cannot return a change of the line ends.
  if (document.eol === EndOfLine.LF) {
    await until(`${name} has a formatter`, async () => (await edits(document))?.length);
  }
  await commands.executeCommand('editor.action.formatDocument');
  assert.ok(await document.save(), `${name} is saved`);
  return readFile(document.uri.fsPath);
}

/** Adds a space after the first brace and saves, with the settings of the README for JSON-LD. */
async function editAndSave(name: string): Promise<string> {
  const document = await open(name);
  const editor = await window.showTextDocument(document);
  if (document.languageId === 'jsonld') {
    await until(`${name} has a formatter`, async () => (await edits(document))?.length);
  }
  const settings = workspace.getConfiguration('editor', { languageId: 'jsonld' });
  const values = { formatOnSave: true, defaultFormatter: 'EKGF.graphfmt' };
  for (const [key, value] of Object.entries(values)) {
    await settings.update(key, value, ConfigurationTarget.Global, true);
  }
  await editor.edit((edit) =>
    edit.insert(document.positionAt(document.getText().indexOf('{') + 1), ' '),
  );
  assert.ok(await document.save(), `${name} is saved`);
  for (const key of Object.keys(values)) {
    await settings.update(key, undefined, ConfigurationTarget.Global, true);
  }
  return readFile(document.uri.fsPath, 'utf8');
}

async function expected(name: string): Promise<string> {
  return readFile(inWorkspace(`expected/${name}`), 'utf8');
}

/** The text after these edits. VS Code splits an edit into the parts that really change. */
function apply(document: TextDocument, changes: readonly TextEdit[]): string {
  return changes
    .map(({ range, newText }) => ({
      start: document.offsetAt(range.start),
      end: document.offsetAt(range.end),
      newText,
    }))
    .sort((one, other) => other.start - one.start)
    .reduce(
      (text, { start, end, newText }) => text.slice(0, start) + newText + text.slice(end),
      document.getText(),
    );
}

/** What the fake server says that it was told. */
async function told(document: TextDocument): Promise<Record<string, unknown>> {
  const changes = await until('the server answers', async () => {
    const found = await edits(document);
    return found?.length ? found : undefined;
  });
  const [line] = apply(document, changes).split('\n');
  return JSON.parse(line ?? '') as Record<string, unknown>;
}

/** Runs the graphfmt inside the extension, as a person does in a terminal. */
async function command(...args: readonly string[]): Promise<void> {
  const extension = extensions.getExtension('EKGF.graphfmt');
  assert.ok(extension);
  await promisify(execFile)(join(extension.extensionPath, 'server', 'graphfmt'), args);
}

/** The bytes that the command makes of a file, which stays as it is. */
async function formattedByCommand(name: string, ...options: readonly string[]): Promise<Buffer> {
  const copy = inWorkspace(`copy-of-${name}`);
  await copyFile(inWorkspace(name), copy);
  await command(...options, copy);
  return readFile(copy);
}

/** Converts a file in the menu of the explorer, and returns the new document. */
async function convert(name: string, format?: string): Promise<TextDocument> {
  const file = Uri.file(inWorkspace(name));
  const before = window.activeTextEditor?.document;
  const running = commands.executeCommand('graphfmt.convertTo', file, format);
  if (format === undefined) {
    // A person accepts the first format in the list.
    await until('a format is picked', async () => {
      await commands.executeCommand('workbench.action.acceptSelectedQuickOpenItem');
      // One that was open before is not the result.
      const now = window.activeTextEditor?.document;
      return now?.isUntitled && now !== before;
    });
  }
  await running;
  const document = window.activeTextEditor?.document;
  assert.ok(document?.isUntitled, `${name} is converted`);
  return document;
}

/**
 * Waits until VS Code formats at all. In a new window it registers what chooses a formatter only
 * after the window is restored; until then, Format Document does nothing and asks no extension. So
 * this uses a formatter of its own, and the tests never have to try graphfmt twice.
 */
async function formattingWorks(): Promise<void> {
  const document = await workspace.openTextDocument({ language: 'plaintext', content: 'before' });
  const provider = languages.registerDocumentFormattingEditProvider(
    { scheme: 'untitled', language: 'plaintext' },
    { provideDocumentFormattingEdits: () => [TextEdit.insert(document.positionAt(0), 'not ')] },
  );
  try {
    await window.showTextDocument(document);
    await until('VS Code formats', async () => {
      await commands.executeCommand('editor.action.formatDocument');
      return document.getText() !== 'before';
    });
    await commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
  } finally {
    provider.dispose();
  }
}

/**
 * Waits until VS Code formats when it saves. It begins with that a few seconds after it can format,
 * for all extensions; until then it saves a file as it is. This uses a formatter of its own too.
 */
async function formattingOnSaveWorks(): Promise<void> {
  const document = await open('plain.txt');
  const provider = languages.registerDocumentFormattingEditProvider(
    { scheme: 'file', language: 'plaintext' },
    { provideDocumentFormattingEdits: () => [TextEdit.insert(document.positionAt(0), 'not ')] },
  );
  const settings = workspace.getConfiguration('editor');
  await settings.update('formatOnSave', true, ConfigurationTarget.Global);
  try {
    const editor = await window.showTextDocument(document);
    await until('VS Code formats when it saves', async () => {
      await editor.edit((edit) => edit.insert(document.positionAt(0), ' '));
      await document.save();
      return document.getText().startsWith('not ');
    });
    await commands.executeCommand('workbench.action.closeActiveEditor');
  } finally {
    await settings.update('formatOnSave', undefined, ConfigurationTarget.Global);
    provider.dispose();
  }
}

const DEFAULTS = {
  layout: 'canonical',
  comments: 'notes',
  overridePrefixes: false,
  relativeIris: 'auto',
};

const fake: Test[] = [
  [
    'nothing runs until a graph file is open',
    async () => {
      const document = await open('other.xml');
      assert.equal(document.languageId, 'xml');
      await extensions.getExtension('EKGF.graphfmt')?.activate();
      assert.equal((await edits(document))?.length ?? 0, 0);
    },
  ],
  [
    'the files of each format are formatted, saved or not, with the default settings',
    async () => {
      const languageIds = {
        'a.ttl': 'turtle',
        'b.rdf': 'xml',
        'c.owl': 'turtle',
        'd.n3': 'n3',
        'e.trig': 'trig',
        'f.nt': 'ntriples',
        'g.nq': 'nquads',
        'h.jsonld': 'jsonld',
        'i.ofn': 'owl-functional',
        'j.owx': 'xml',
        'k.omn': 'owl-manchester',
        'l.owj': 'owl-json',
        'm.owjl': 'owl-json',
      };
      for (const [name, languageId] of Object.entries(languageIds)) {
        const document = await open(name);
        assert.equal(document.languageId, languageId, name);
        assert.deepEqual(await told(document), { initial: DEFAULTS, languageId });
      }
      for (const language of [
        'turtle',
        'trig',
        'ntriples',
        'nquads',
        'n3',
        'jsonld',
        'owl-functional',
        'owl-json',
      ]) {
        const unsaved = await workspace.openTextDocument({ language, content: 'x' });
        assert.equal((await told(unsaved))['languageId'], language);
      }
    },
  ],
  [
    'the formats to convert to are those of the server, and the result is a new document',
    async () => {
      const { languageId, eol, ...document } = await convert('other.xml').then((it) => ({
        languageId: it.languageId,
        eol: it.eol,
        text: it.getText(),
      }));
      assert.equal(languageId, 'xml');
      assert.equal(eol, EndOfLine.LF);
      assert.deepEqual(JSON.parse(document.text), {
        languageId: 'xml',
        text: 'text\n',
        syntax: 'new',
      });
      assert.equal((await convert('a.ttl', 'other')).languageId, 'plaintext');
      assert.equal(await readFile(inWorkspace('a.ttl'), 'utf8'), 'text\n');
      await commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
      await commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
    },
  ],
  [
    'other XML files are left alone, also while the server runs',
    async () => {
      assert.equal((await edits(await open('other.xml')))?.length ?? 0, 0);
    },
  ],
  [
    'errors are shown while typing',
    async () => {
      const document = await open('a.ttl');
      const editor = await window.showTextDocument(document);
      await editor.edit((edit) => edit.insert(document.positionAt(0), 'ERROR\n'));
      const [error] = await until<Diagnostic[] | undefined>('the error is shown', () => {
        const found = languages.getDiagnostics(document.uri);
        return found.length ? found : undefined;
      });
      assert.equal(error?.source, 'graphfmt');
      await commands.executeCommand('undo');
      await until('the error is gone', () => !languages.getDiagnostics(document.uri).length);
    },
  ],
  [
    'a changed setting reaches the server',
    async () => {
      const settings = workspace.getConfiguration('graphfmt');
      await settings.update('layout', 'fibo', ConfigurationTarget.Global);
      const document = await open('b.rdf');
      await until('the server knows', async () => (await told(document))['changed']);
      assert.deepEqual((await told(document))['changed'], {
        graphfmt: { ...DEFAULTS, layout: 'fibo' },
      });
      await settings.update('layout', undefined, ConfigurationTarget.Global);
    },
  ],
  [
    'a setting that changes while the server starts is not lost',
    async () => {
      const settings = workspace.getConfiguration('graphfmt');
      const own = settings.get<string>('path');
      const document = await open('b.rdf');
      await settings.update('path', process.env['GRAPHFMT_SLOW'], ConfigurationTarget.Global);
      // Now the program is running, and has not answered yet.
      await until('the slow server has been started', () =>
        stat(`${process.env['GRAPHFMT_SLOW']}.started`).catch(() => undefined),
      );
      await settings.update('comments', 'keep', ConfigurationTarget.Global);
      await until('the server knows', async () => (await told(document))['changed']);
      assert.deepEqual(await told(document), {
        initial: DEFAULTS,
        changed: { graphfmt: { ...DEFAULTS, comments: 'keep' } },
        languageId: 'xml',
      });
      await settings.update('comments', undefined, ConfigurationTarget.Global);
      await settings.update('path', own, ConfigurationTarget.Global);
      await until('the first server is back', async () => !(await told(document))['changed']);
    },
  ],
  [
    'a file with CRLF gets the line ends that graphfmt writes',
    async () => {
      const document = await open('crlf.ttl');
      assert.equal(document.eol, EndOfLine.CRLF);
      const saved = await formatAndSave('crlf.ttl');
      assert.match(saved.toString(), /\nformatted\n$/);
      assert.ok(!saved.includes('\r'));
    },
  ],
  [
    'a program that is too old stops nothing, and the next one is used at once',
    async () => {
      const settings = workspace.getConfiguration('graphfmt');
      const own = settings.get<string>('path');
      const document = await open('a.ttl');
      await settings.update('path', process.env['GRAPHFMT_TOO_OLD'], ConfigurationTarget.Global);
      await until('the server is gone', async () => !(await edits(document))?.length);
      await settings.update('path', own, ConfigurationTarget.Global);
      assert.equal((await told(document))['languageId'], 'turtle');
    },
  ],
];

const real: Test[] = [
  [
    'the workspace is not trusted',
    async () => {
      assert.equal(workspace.isTrusted, false);
    },
  ],
  [
    'a JSON-LD file that is opened first starts graphfmt, and saving formats it',
    async () => {
      const extension = extensions.getExtension('EKGF.graphfmt');
      assert.equal(extension?.isActive, false);
      const document = await open('shop.jsonld');
      assert.equal(document.languageId, 'jsonld');
      assert.equal(await editAndSave('shop.jsonld'), await expected('shop.jsonld'));
      assert.equal(extension?.isActive, true);
    },
  ],
  [
    'the settings for JSON-LD change no other JSON file',
    async () => {
      const document = await open('package.json');
      assert.equal(document.languageId, 'json');
      // The formatter of VS Code itself is there, and would change the file.
      await until('VS Code can format JSON', async () => (await edits(document))?.length);
      const before = document.getText();
      assert.equal(await editAndSave('package.json'), `{ ${before.slice(1)}`);
    },
  ],
  [
    'the graphfmt in the extension formats each syntax as the command does',
    async () => {
      for (const name of [
        'order.ttl',
        'graphs.trig',
        'orders.nq',
        'entities.rdf',
        'entities.owl',
        'rules.n3',
        'shop.ofn',
        'ontology.owl',
        'shop.owx',
        'xml.owl',
        'shop.omn',
        'shop.owj',
        'frames.owl',
      ]) {
        const formatted = await formatAndSave(name);
        assert.equal(
          formatted.toString(),
          await readFile(inWorkspace(`expected/${name}`), 'utf8'),
          name,
        );
      }
    },
  ],
  [
    'a file with CRLF is saved as the command writes it, and passes its check',
    async () => {
      for (const name of ['crlf.ttl', 'only-line-ends.ttl', 'long-strings.ttl', 'crlf.rdf']) {
        assert.ok((await readFile(inWorkspace(name))).includes('\r\n'), name);
        const expected = await formattedByCommand(name);
        assert.deepEqual(await formatAndSave(name), expected, name);
        await command('--check', inWorkspace(name));
      }
    },
  ],
  [
    'format on save does the same',
    async () => {
      const editor = workspace.getConfiguration('editor');
      await editor.update('formatOnSave', true, ConfigurationTarget.Global);
      const name = 'on-save.ttl';
      const document = await open(name);
      const shown = await window.showTextDocument(document);
      // VS Code saves only what changed; the command ignores this space.
      await shown.edit((edit) => edit.insert(document.lineAt(0).range.end, ' '));
      const expected = await formattedByCommand(name);
      assert.ok(await document.save());
      assert.deepEqual(await readFile(document.uri.fsPath), expected);
      await editor.update('formatOnSave', undefined, ConfigurationTarget.Global);
    },
  ],
  [
    'the FIBO layout ends lines the same way',
    async () => {
      const settings = workspace.getConfiguration('graphfmt');
      await settings.update('layout', 'fibo', ConfigurationTarget.Global);
      const expected = await formattedByCommand('fibo.rdf', '--fibo');
      assert.deepEqual(await formatAndSave('fibo.rdf'), expected);
      await settings.update('layout', undefined, ConfigurationTarget.Global);
    },
  ],
  [
    'a file that graphfmt leaves alone or refuses keeps its line ends',
    async () => {
      for (const name of ['excluded.ttl', 'other.xml', 'broken-crlf.ttl']) {
        const document = await open(name);
        const before = await readFile(document.uri.fsPath);
        await window.showTextDocument(document);
        await commands.executeCommand('editor.action.formatDocument');
        assert.equal(document.eol, EndOfLine.CRLF, name);
        assert.equal(document.isDirty, false, name);
        assert.deepEqual(await readFile(document.uri.fsPath), before, name);
      }
    },
  ],
  [
    'a file is converted as the command does it',
    async () => {
      for (const [name, format, extension, languageId] of [
        ['order.ttl', 'rdf-xml', 'rdf', 'xml'],
        ['crlf.rdf', 'turtle', 'ttl', 'turtle'],
        ['page.html', 'turtle', 'ttl', 'turtle'],
      ] as const) {
        const before = await readFile(inWorkspace(name));
        const document = await convert(name, format);
        assert.equal(document.languageId, languageId, name);
        const output = inWorkspace(`converted-${name}.${extension}`);
        await command(inWorkspace(name), '--output', output);
        assert.equal(document.getText(), await readFile(output, 'utf8'), name);
        assert.deepEqual(await readFile(inWorkspace(name)), before, name);
        await commands.executeCommand('workbench.action.revertAndCloseActiveEditor');
      }
    },
  ],
  [
    'what cannot be converted makes no document',
    async () => {
      const count = () => workspace.textDocuments.filter((it) => it.isUntitled).length;
      const before = count();
      for (const [name, format] of [
        ['no-name.ttl', 'rdf-xml'],
        ['broken.ttl', 'rdf-xml'],
        ['order.ttl', 'html'],
      ] as const) {
        await commands.executeCommand('graphfmt.convertTo', Uri.file(inWorkspace(name)), format);
        assert.equal(count(), before, name);
      }
    },
  ],
  [
    'an error in a file is shown, and the file stays as it is',
    async () => {
      const document = await open('broken.ttl');
      await until('the error is shown', () => languages.getDiagnostics(document.uri).length);
      const before = document.getText();
      await window.showTextDocument(document);
      await commands.executeCommand('editor.action.formatDocument');
      assert.equal(document.getText(), before);
    },
  ],
  [
    'the settings of the workspace never choose the program',
    async () => {
      assert.equal(workspace.getConfiguration('graphfmt').get('path'), '');
      await assert.rejects(stat(inWorkspace('it-ran')));
    },
  ],
];

export async function run(): Promise<void> {
  const tests = process.env['GRAPHFMT_SCENARIO'] === 'real' ? real : fake;
  await formattingWorks();
  await formattingOnSaveWorks();
  for (const [name, body] of tests) {
    await body().catch((error: unknown) => {
      // VS Code prints only the outer error.
      console.error(error);
      throw new Error(`FAILED: ${name}`, { cause: error });
    });
    console.log(`passed: ${name}`);
  }
}
