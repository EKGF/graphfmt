// Bundles the extension, writes the licences of what it bundles, and bundles the integration tests.
import { readdir, readFile, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { build } from 'esbuild';

const shared = {
  bundle: true,
  external: ['vscode'],
  format: 'cjs',
  platform: 'node',
  target: 'node20',
  logLevel: 'warning',
};

/** The folder of the package that a bundled file belongs to. */
function packageFolder(file) {
  return /^(.*node_modules\/(?:@[^/]+\/)?[^/]+)\//.exec(file)?.[1];
}

async function notice(folder) {
  const { name, version, license } = JSON.parse(
    await readFile(join(folder, 'package.json'), 'utf8'),
  );
  const file = (await readdir(folder)).find((entry) => /^licen[cs]e(\.|$)/i.test(entry));
  if (!file) {
    throw new Error(`${name} has no licence file`);
  }
  const text = (await readFile(join(folder, file), 'utf8')).replaceAll('\r\n', '\n').trim();
  return `## ${name} ${version}\n\nLicence: ${license}\n\n\`\`\`text\n${text}\n\`\`\`\n`;
}

const { metafile } = await build({
  ...shared,
  entryPoints: ['src/extension.ts'],
  outfile: 'dist/extension.cjs',
  minify: true,
  metafile: true,
});
const folders = new Set(Object.keys(metafile.inputs).map(packageFolder).filter(Boolean));
const notices = await Promise.all([...folders].sort().map(notice));
await writeFile(
  'dist/THIRD-PARTY-NOTICES.md',
  `# Third-party notices\n\nThe extension contains these packages.\n\n${notices.join('\n')}`,
);
await build({
  ...shared,
  entryPoints: ['tests/integration/suite.ts'],
  outfile: join('.vscode-test', 'suite.cjs'),
});
