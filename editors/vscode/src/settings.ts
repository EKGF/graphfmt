/** The settings that the language server knows, under the same names. */

const LAYOUTS = ['canonical', 'fibo'] as const;
const COMMENTS = ['notes', 'keep', 'remove'] as const;

export type Layout = (typeof LAYOUTS)[number];
export type CommentHandling = (typeof COMMENTS)[number];

/** Reads one setting of the section `graphfmt`. */
export type SettingReader = (name: string) => unknown;

export class ServerSettings {
  readonly layout: Layout;
  readonly comments: CommentHandling;
  readonly overridePrefixes: boolean;

  private constructor(layout: Layout, comments: CommentHandling, overridePrefixes: boolean) {
    this.layout = layout;
    this.comments = comments;
    this.overridePrefixes = overridePrefixes;
  }

  /** A value that is not allowed counts as the default; VS Code marks it in the settings. */
  static read(setting: SettingReader): ServerSettings {
    return new ServerSettings(
      oneOf(LAYOUTS, setting('layout')),
      oneOf(COMMENTS, setting('comments')),
      setting('overridePrefixes') === true,
    );
  }
}

function oneOf<const T extends string>(values: readonly [T, ...T[]], value: unknown): T {
  return values.find((candidate) => candidate === value) ?? values[0];
}
