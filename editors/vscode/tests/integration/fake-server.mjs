#!/usr/bin/env node
// A language server that answers a format request with what it was told, instead of a layout.
import { writeSync } from 'node:fs';

const [, , ...args] = process.argv;
if (args.length !== 1 || args[0] !== 'lsp') {
  process.stdout.write('graphfmt 0.0.0\n');
  process.exit(args[0] === '--version' ? 0 : 2);
}

const documents = new Map();
const told = {};
let pending = Buffer.alloc(0);

function send(message) {
  const body = Buffer.from(JSON.stringify({ jsonrpc: '2.0', ...message }));
  writeSync(1, `Content-Length: ${body.length}\r\n\r\n`);
  writeSync(1, body);
}

function publishDiagnostics({ uri, text }) {
  const line = text.split('\n').findIndex((candidate) => candidate.includes('ERROR'));
  const range = { start: { line, character: 0 }, end: { line, character: 5 } };
  const diagnostics = line < 0 ? [] : [{ range, severity: 1, source: 'graphfmt', message: 'no' }];
  send({ method: 'textDocument/publishDiagnostics', params: { uri, diagnostics } });
}

const handlers = {
  initialize(params) {
    told.initial = params.initializationOptions;
    return {
      capabilities: {
        textDocumentSync: 1,
        documentFormattingProvider: true,
        experimental: { graphfmtConvert: true },
      },
    };
  },
  'textDocument/didOpen'({ textDocument }) {
    documents.set(textDocument.uri, { ...textDocument });
    publishDiagnostics(textDocument);
  },
  'textDocument/didChange'({ textDocument, contentChanges }) {
    const document = documents.get(textDocument.uri);
    document.text = contentChanges.at(-1).text;
    publishDiagnostics(document);
  },
  'workspace/didChangeConfiguration'({ settings }) {
    told.changed = settings;
  },
  'textDocument/formatting'({ textDocument }) {
    const { text, languageId } = documents.get(textDocument.uri);
    const end = { line: text.split('\n').length, character: 0 };
    const newText = `${JSON.stringify({ ...told, languageId })}\nformatted\n`;
    return [{ range: { start: { line: 0, character: 0 }, end }, newText }];
  },
  'graphfmt/targets': () => [
    { syntax: 'new', name: 'A new format', languages: ['unknown', 'xml'] },
    { syntax: 'other', name: 'Another', languages: ['unknown'] },
  ],
  'graphfmt/convert'({ languageId, text, syntax, base }) {
    return {
      text: `${JSON.stringify({ languageId, text, syntax, base })}\n`,
      remarks: [{ type: 2, message: 'a warning' }],
    };
  },
  shutdown: () => null,
  exit: () => process.exit(0),
};

process.stdin.on('data', (chunk) => {
  pending = Buffer.concat([pending, chunk]);
  for (;;) {
    const header = pending.indexOf('\r\n\r\n');
    const length = Number(/Content-Length: (\d+)/i.exec(pending.toString('utf8', 0, header))?.[1]);
    if (header < 0 || pending.length < header + 4 + length) {
      return;
    }
    const message = JSON.parse(pending.toString('utf8', header + 4, header + 4 + length));
    pending = pending.subarray(header + 4 + length);
    const result = handlers[message.method]?.(message.params);
    if (message.id !== undefined && message.method) {
      send({ id: message.id, result: result ?? null });
    }
  }
});
process.stdin.on('end', () => process.exit(0));
