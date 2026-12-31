import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';

/**
 * What extensions in the Marketplace call the languages of `.rdf`, `.owl`, `.ofn` and `.omn` files.
 * If one of them wins, VS Code starts graphfmt only for a language that the manifest names.
 */
const NAMES_OF_OTHERS = ['xml', 'rdfxml', 'rdf', 'owl', 'owl-xml', 'ofn', 'manchester'];

test('graphfmt starts for its files whatever another extension calls their language', async () => {
  const file = new URL('../../package.json', import.meta.url);
  const { activationEvents } = JSON.parse(await readFile(file, 'utf8')) as {
    activationEvents: string[];
  };
  for (const name of NAMES_OF_OTHERS) {
    assert.ok(activationEvents.includes(`onLanguage:${name}`), name);
  }
});
