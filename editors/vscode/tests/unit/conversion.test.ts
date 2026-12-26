import assert from 'node:assert/strict';
import { test } from 'node:test';
import { knownLanguage, needsBase, Remarks } from '../../src/conversion.ts';

test('a new document gets the first language that the editor knows', () => {
  const target = { syntax: 'rdf-xml', name: 'RDF/XML', languages: ['rdfxml', 'xml'] };
  assert.equal(knownLanguage(target, ['xml', 'turtle']), 'xml');
  assert.equal(knownLanguage(target, ['xml', 'rdfxml']), 'rdfxml');
  assert.equal(knownLanguage(target, ['turtle']), 'plaintext');
});

test('warnings are shown in one message, and notes are not', () => {
  const note = { type: 3, message: 'a note' };
  const first = { type: 2, message: 'first' };
  const second = { type: 1, message: 'second' };
  assert.equal(new Remarks([note]).summary, undefined);
  assert.deepEqual(new Remarks([note]).notes, ['a note']);
  assert.equal(new Remarks([note, first]).summary, 'first');
  assert.equal(new Remarks([first, note, second]).summary, 'first (and 1 more in the log)');
});

test('only an error that says so asks for the address of the document', () => {
  assert.ok(needsBase(Object.assign(new Error('x'), { data: { needsBase: true } })));
  for (const error of [undefined, 'x', new Error('x'), { data: null }, { data: {} }]) {
    assert.ok(!needsBase(error));
  }
});
