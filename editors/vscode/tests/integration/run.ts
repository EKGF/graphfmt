/**
 * Installs a packaged extension in VS Code and tests it there:
 *
 *     node tests/integration/run.ts <file.vsix> [fake|real]...
 *
 * `fake` uses a small server that repeats what it was told, in the oldest VS Code that the extension
 * supports. `real` uses the graphfmt inside the extension, in the latest one, in a folder that is
 * not trusted.
 */
import { spawnSync } from 'node:child_process';
import { chmod, copyFile, mkdir, mkdtemp, readFile, rm, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import {
  downloadAndUnzipVSCode,
  resolveCliArgsFromVSCodeExecutablePath,
} from '@vscode/test-electron';

type Scenario = 'fake' | 'real';

const HERE = import.meta.dirname;
const EXTENSION = resolve(HERE, '../..');
const FIXTURES = resolve(EXTENSION, '../../tests/fixtures/form1');
const N3_FIXTURES = resolve(FIXTURES, '../n3');
const OWL_FIXTURES = resolve(FIXTURES, '../functional');
const OWL_XML_FIXTURES = resolve(FIXTURES, '../owl_xml');
const OWL_MANCHESTER_FIXTURES = resolve(FIXTURES, '../owl_manchester');
const OWL_JSON_FIXTURES = resolve(FIXTURES, '../owl_json');
const JSONLD_FIXTURES = resolve(FIXTURES, '../jsonld');
const TIMEOUT_MS = 180_000;
const PAGE = '<p about="http://e.x/a" property="http://e.x/b">x</p>\n';

class TestRun {
  readonly #root: string;
  readonly #scenario: Scenario;

  private constructor(root: string, scenario: Scenario) {
    this.#root = root;
    this.#scenario = scenario;
  }

  static async execute(scenario: Scenario, vsix: string): Promise<void> {
    // Short, because VS Code makes sockets in it.
    const root = await mkdtemp(join(tmpdir(), 'gf-'));
    try {
      const run = new TestRun(root, scenario);
      await run.#prepare();
      await run.#start(vsix);
    } finally {
      await rm(root, { recursive: true, force: true, maxRetries: 5 });
    }
  }

  get #workspace(): string {
    return join(this.#root, 'workspace');
  }

  async #prepare(): Promise<void> {
    await mkdir(join(this.#workspace, '.vscode'), { recursive: true });
    await mkdir(join(this.#root, 'user/User'), { recursive: true });
    const settings: Record<string, unknown> = {
      'security.workspace.trust.startupPrompt': 'never',
      'telemetry.telemetryLevel': 'off',
      'update.mode': 'none',
      // The chat there takes the focus in a new window, and Format Document then formats no file.
      'workbench.secondarySideBar.defaultVisibility': 'hidden',
    };
    await writeFile(join(this.#workspace, 'plain.txt'), 'before\n');
    if (this.#scenario === 'fake') {
      settings['graphfmt.path'] = join(HERE, 'fake-server.mjs');
      await this.#prepareFake();
    } else {
      await this.#prepareReal();
    }
    await writeFile(join(this.#root, 'user/User/settings.json'), JSON.stringify(settings));
  }

  async #prepareFake(): Promise<void> {
    const names =
      'a.ttl b.rdf c.owl d.n3 e.trig f.nt g.nq h.jsonld i.ofn j.owx k.omn l.owj m.owjl other.xml';
    for (const name of names.split(' ')) {
      await writeFile(join(this.#workspace, name), 'text\n');
    }
    await writeFile(join(this.#workspace, 'crlf.ttl'), 'one\r\ntwo\r\n');
    const slow = join(this.#root, 'slow');
    await this.#program(
      'slow',
      `#!/bin/sh\ntouch '${slow}.started'\nsleep 1\nexec '${join(HERE, 'fake-server.mjs')}' "$@"\n`,
    );
    await this.#program(
      'too-old',
      '#!/bin/sh\n[ "$1" = --version ] && echo graphfmt 0.0.0\nexit 2\n',
    );
  }

  async #prepareReal(): Promise<void> {
    await mkdir(join(this.#workspace, 'expected'));
    const files = {
      'order.ttl': 'order.ttl',
      'graphs.trig': 'graphs.trig',
      'orders.nq': 'orders.nq',
      'entities.rdf': 'entities.rdf',
      'entities.owl': 'entities.rdf',
    };
    for (const [name, fixture] of Object.entries(files)) {
      await copyFile(join(FIXTURES, 'in', fixture), join(this.#workspace, name));
      await copyFile(join(FIXTURES, 'out', fixture), join(this.#workspace, 'expected', name));
    }
    const rules = join(this.#workspace, 'rules.n3');
    await copyFile(join(N3_FIXTURES, 'in/rules.n3'), rules);
    await copyFile(join(N3_FIXTURES, 'out/rules.n3'), join(this.#workspace, 'expected/rules.n3'));
    for (const name of ['shop.ofn', 'ontology.owl']) {
      await copyFile(join(OWL_FIXTURES, 'in/shop.ofn'), join(this.#workspace, name));
      await copyFile(join(OWL_FIXTURES, 'out/shop.ofn'), join(this.#workspace, 'expected', name));
    }
    for (const name of ['shop.owx', 'xml.owl']) {
      await copyFile(join(OWL_XML_FIXTURES, 'in/shop.owx'), join(this.#workspace, name));
      await copyFile(
        join(OWL_XML_FIXTURES, 'out/shop.owx'),
        join(this.#workspace, 'expected', name),
      );
    }
    for (const name of ['shop.omn', 'frames.owl']) {
      await copyFile(join(OWL_MANCHESTER_FIXTURES, 'in/shop.omn'), join(this.#workspace, name));
      await copyFile(
        join(OWL_MANCHESTER_FIXTURES, 'out/shop.omn'),
        join(this.#workspace, 'expected', name),
      );
    }
    const json = join(this.#workspace, 'shop.owj');
    await copyFile(join(OWL_JSON_FIXTURES, 'in/shop.owj'), json);
    await copyFile(
      join(OWL_JSON_FIXTURES, 'out/shop.owj'),
      join(this.#workspace, 'expected/shop.owj'),
    );
    const shop = join(this.#workspace, 'shop.jsonld');
    await copyFile(join(JSONLD_FIXTURES, 'in/shop.jsonld'), shop);
    await copyFile(
      join(JSONLD_FIXTURES, 'out/shop.jsonld'),
      join(this.#workspace, 'expected/shop.jsonld'),
    );
    await writeFile(join(this.#workspace, 'package.json'), '{"name":"x","files":["a"]}\n');
    await writeFile(join(this.#workspace, 'broken.ttl'), '<http://example.com/a> .\n');
    await writeFile(join(this.#workspace, 'page.html'), PAGE);
    await writeFile(join(this.#workspace, 'no-name.ttl'), '<urn:a> <http://e.x/1> 1 .\n');
    await this.#prepareLineEnds();
    const evil = await this.#program(
      'workspace/evil',
      `#!/bin/sh\ntouch '${join(this.#workspace, 'it-ran')}'\n`,
    );
    await writeFile(
      join(this.#workspace, '.vscode/settings.json'),
      JSON.stringify({ 'graphfmt.path': evil }),
    );
  }

  /** Files with CRLF, as an editor or Git makes them on Windows. */
  async #prepareLineEnds(): Promise<void> {
    const files = {
      'crlf.ttl': 'in/order.ttl',
      'on-save.ttl': 'in/order.ttl',
      'long-strings.ttl': 'in/literals.ttl',
      'only-line-ends.ttl': 'out/order.ttl',
      'crlf.rdf': 'in/entities.rdf',
      'excluded.ttl': 'in/order.ttl',
      'fibo.rdf': 'in/entities.rdf',
    };
    for (const [name, fixture] of Object.entries(files)) {
      const text = await readFile(join(FIXTURES, fixture), 'utf8');
      await writeFile(join(this.#workspace, name), text.replaceAll('\n', '\r\n'));
    }
    await writeFile(join(this.#workspace, '.namespaces'), '!excluded.ttl\n');
    await writeFile(join(this.#workspace, 'other.xml'), '<a>\r\n<b/></a>\r\n');
    await writeFile(join(this.#workspace, 'broken-crlf.ttl'), '<http://example.com/a>\r\n.\r\n');
  }

  async #program(name: string, text: string): Promise<string> {
    const path = join(this.#root, name);
    await writeFile(path, text);
    await chmod(path, 0o755);
    return path;
  }

  async #start(vsix: string): Promise<void> {
    const version = this.#scenario === 'fake' ? await oldestVersion() : 'stable';
    const code = await downloadAndUnzipVSCode({
      version,
      cachePath: join(EXTENSION, '.vscode-test'),
    });
    const folders = [
      `--user-data-dir=${join(this.#root, 'user')}`,
      `--extensions-dir=${join(this.#root, 'extensions')}`,
    ];
    const [cli, ...cliArgs] = resolveCliArgsFromVSCodeExecutablePath(code, {
      reuseMachineInstall: true,
    });
    this.#run(cli ?? code, [...cliArgs, ...folders, '--install-extension', vsix]);
    // Not `runTests`, because that switches workspace trust off.
    this.#run(code, [
      this.#workspace,
      ...folders,
      '--no-sandbox',
      '--disable-gpu',
      '--skip-welcome',
      '--skip-release-notes',
      `--extensionDevelopmentPath=${join(HERE, 'other-extension')}`,
      `--extensionTestsPath=${join(EXTENSION, '.vscode-test/suite.cjs')}`,
    ]);
  }

  #run(command: string, args: readonly string[]): void {
    const { status, signal, error } = spawnSync(command, args, {
      stdio: 'inherit',
      timeout: TIMEOUT_MS,
      env: {
        ...process.env,
        GRAPHFMT_SCENARIO: this.#scenario,
        GRAPHFMT_SLOW: join(this.#root, 'slow'),
        GRAPHFMT_TOO_OLD: join(this.#root, 'too-old'),
      },
    });
    if (error || status !== 0) {
      throw new Error(`${command} failed: ${status ?? signal}`, { cause: error });
    }
  }
}

async function oldestVersion(): Promise<string> {
  const manifest = JSON.parse(await readFile(join(EXTENSION, 'package.json'), 'utf8')) as {
    engines: { vscode: string };
  };
  return manifest.engines.vscode.replace('^', '');
}

const [vsix, ...chosen] = process.argv.slice(2);
if (!vsix) {
  throw new Error('usage: run.ts <file.vsix> [fake|real]...');
}
const scenarios: Scenario[] = ['fake', 'real'];
for (const scenario of scenarios) {
  if (chosen.length === 0 || chosen.includes(scenario)) {
    console.log(`== ${scenario}`);
    await TestRun.execute(scenario, resolve(vsix));
  }
}
