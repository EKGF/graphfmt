import type { Version } from './version.ts';

/** What a person can do about a problem, as a button in its message. */
export type NextStep = 'Open Settings' | 'Show Log' | 'How to Install';

/** Why the language server is not running, in words for the user. */
export class StartupProblem {
  readonly message: string;
  readonly steps: readonly NextStep[];

  private constructor(message: string, steps: readonly NextStep[]) {
    this.message = message;
    this.steps = steps;
  }

  static pathNotAbsolute(path: string): StartupProblem {
    return new StartupProblem(
      `The setting graphfmt.path needs a full path, but it is "${path}". ` +
        'Correct it, or clear it to use the graphfmt in this extension.',
      ['Open Settings'],
    );
  }

  static ownMissing(path: string): StartupProblem {
    return new StartupProblem(
      `There is no graphfmt at "${path}". ` +
        'Correct the setting graphfmt.path, or clear it to use the graphfmt in this extension.',
      ['Open Settings'],
    );
  }

  static unsupportedPlatform(): StartupProblem {
    return new StartupProblem(
      'This extension has no graphfmt for your system. ' +
        'Install graphfmt, and put its full path in the setting graphfmt.path.',
      ['How to Install', 'Open Settings'],
    );
  }

  static tooOld(version: Version, path: string): StartupProblem {
    return new StartupProblem(
      `graphfmt ${version} at "${path}" is too old for this extension. ` +
        'Update it, or clear the setting graphfmt.path to use the graphfmt in this extension.',
      ['How to Install', 'Open Settings'],
    );
  }

  static cannotConvert(): StartupProblem {
    return new StartupProblem(
      'The graphfmt in the setting graphfmt.path cannot convert files for an editor. ' +
        'Update it, or clear the setting to use the graphfmt in this extension.',
      ['How to Install', 'Open Settings'],
    );
  }

  static failed(path: string, error: unknown): StartupProblem {
    const reason = error instanceof Error ? error.message : String(error);
    return new StartupProblem(`graphfmt at "${path}" did not start: ${reason}`, [
      'Show Log',
      'Open Settings',
    ]);
  }
}
