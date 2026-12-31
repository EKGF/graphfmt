import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { ServerSettings } from '../../src/settings.ts';

function read(values: Readonly<Record<string, unknown>>): object {
  return { ...ServerSettings.read((name) => values[name]) };
}

test('the server gets the settings under their own names', () => {
  const values = {
    layout: 'fibo',
    comments: 'keep',
    overridePrefixes: true,
    relativeIris: 'owl-api',
  };
  assert.deepEqual(read({ ...values, path: '/x' }), values);
});

test('a missing or wrong value is the default that the settings page shows', async () => {
  const file = new URL('../../package.json', import.meta.url);
  const { contributes } = JSON.parse(await readFile(file, 'utf8')) as {
    contributes: { configuration: { properties: Record<string, { default: unknown }> } };
  };
  const properties = contributes.configuration.properties;
  const defaults = Object.fromEntries(
    ['layout', 'comments', 'overridePrefixes', 'relativeIris'].map((name) => [
      name,
      properties[`graphfmt.${name}`]?.default,
    ]),
  );
  assert.deepEqual(read({}), defaults);
  const wrong = { layout: 'Fibo', comments: 1, overridePrefixes: 'true', relativeIris: 'W3C' };
  assert.deepEqual(read(wrong), defaults);
});
