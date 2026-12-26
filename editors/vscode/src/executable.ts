import { execFile } from 'node:child_process';
import { stat } from 'node:fs/promises';
import { dirname, isAbsolute, join } from 'node:path';
import { promisify } from 'node:util';
import { StartupProblem } from './problem.ts';
import { Version } from './version.ts';

const VERSION_TIMEOUT_MS = 10_000;

/** The graphfmt program that serves the editor. */
export class GraphfmtExecutable {
  readonly path: string;
  /** Whether the user chose it, with the setting `graphfmt.path`. */
  readonly isOwn: boolean;

  private constructor(path: string, isOwn: boolean) {
    this.path = path;
    this.isOwn = isOwn;
  }

  /** The program that the user named, or else the one inside the extension. */
  static choose(ownPath: string, extensionFolder: string): GraphfmtExecutable {
    const trimmed = ownPath.trim();
    if (trimmed !== '') {
      return new GraphfmtExecutable(trimmed, true);
    }
    const name = process.platform === 'win32' ? 'graphfmt.exe' : 'graphfmt';
    return new GraphfmtExecutable(join(extensionFolder, 'server', name), false);
  }

  /** Not the workspace, so that a program never picks up a library from there. */
  get folder(): string {
    return dirname(this.path);
  }

  /** What is wrong before the program is started, if anything. */
  async problem(): Promise<StartupProblem | undefined> {
    if (this.isOwn && !isAbsolute(this.path)) {
      return StartupProblem.pathNotAbsolute(this.path);
    }
    const isFile = await stat(this.path).then(
      (stats) => stats.isFile(),
      () => false,
    );
    if (isFile) {
      return undefined;
    }
    return this.isOwn ? StartupProblem.ownMissing(this.path) : StartupProblem.unsupportedPlatform();
  }

  /** Why the program did not start its language server. */
  async explain(error: unknown, extensionVersion: string): Promise<StartupProblem> {
    const version = await this.#version();
    const expected = Version.find(extensionVersion);
    if (this.isOwn && version && expected && version.isOlderThan(expected)) {
      return StartupProblem.tooOld(version, this.path);
    }
    return StartupProblem.failed(this.path, error);
  }

  async #version(): Promise<Version | undefined> {
    try {
      const { stdout } = await promisify(execFile)(this.path, ['--version'], {
        cwd: this.folder,
        timeout: VERSION_TIMEOUT_MS,
        windowsHide: true,
      });
      return Version.find(stdout);
    } catch {
      // It does not run at all; the first error says why.
      return undefined;
    }
  }
}
