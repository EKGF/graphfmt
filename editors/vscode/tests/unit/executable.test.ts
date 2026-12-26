import assert from 'node:assert/strict';
import { chmod, mkdtemp, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { type TestContext, test } from 'node:test';
import { GraphfmtExecutable } from '../../src/executable.ts';
import { Version } from '../../src/version.ts';

const isWindows = process.platform === 'win32';

/** A program that prints this text, whatever it is asked. */
async function program(context: TestContext, output: string): Promise<string> {
  const folder = await mkdtemp(join(tmpdir(), 'graphfmt test '));
  context.after(() => rm(folder, { recursive: true }));
  const path = join(folder, 'graphfmt');
  await writeFile(path, `#!/bin/sh\necho '${output}'\n`);
  await chmod(path, 0o755);
  return path;
}

test('the program inside the extension is used unless a path is set', () => {
  const bundled = GraphfmtExecutable.choose(' ', '/extension');
  assert.equal(bundled.path, join('/extension', 'server', isWindows ? 'graphfmt.exe' : 'graphfmt'));
  assert.equal(bundled.isOwn, false);
  const own = GraphfmtExecutable.choose(' /opt/graphfmt ', '/extension');
  assert.equal(own.path, '/opt/graphfmt');
  assert.equal(own.isOwn, true);
});

test('a path that is not absolute, or names no file, is refused before anything runs', async () => {
  const relative = await GraphfmtExecutable.choose('bin/graphfmt', '/extension').problem();
  assert.match(relative?.message ?? '', /needs a full path, but it is "bin\/graphfmt"/);
  const missing = await GraphfmtExecutable.choose(join(tmpdir(), 'none'), '/extension').problem();
  assert.match(missing?.message ?? '', /There is no graphfmt at/);
  assert.deepEqual(missing?.steps, ['Open Settings']);
  const folder = await GraphfmtExecutable.choose(tmpdir(), '/extension').problem();
  assert.match(folder?.message ?? '', /There is no graphfmt at/);
});

test('an extension without a program for this system says how to get one', async () => {
  const problem = await GraphfmtExecutable.choose('', '/no-such-extension').problem();
  assert.match(problem?.message ?? '', /no graphfmt for your system/);
  assert.deepEqual(problem?.steps, ['How to Install', 'Open Settings']);
});

test('an older program is called too old, and another one gets its own error', {
  skip: isWindows,
}, async (context) => {
  const error = new Error('it stopped');
  const old = GraphfmtExecutable.choose(await program(context, 'graphfmt 0.0.1'), '/extension');
  assert.equal(await old.problem(), undefined);
  assert.match((await old.explain(error, '0.0.10')).message, /^graphfmt 0\.0\.1 at .* is too old/);
  assert.match((await old.explain(error, '0.0.1')).message, /did not start: it stopped/);
  const other = GraphfmtExecutable.choose(await program(context, 'something else'), '/extension');
  assert.match((await other.explain(error, '0.0.10')).message, /did not start: it stopped/);
});

test('versions are compared by number', () => {
  const [nine, ten] = [Version.find('graphfmt 0.0.9'), Version.find('graphfmt 0.0.10\n')];
  assert.ok(nine && ten);
  assert.ok(nine.isOlderThan(ten));
  assert.ok(!ten.isOlderThan(nine) && !ten.isOlderThan(ten));
  assert.equal(String(ten), '0.0.10');
  assert.equal(Version.find('graphfmt'), undefined);
});
