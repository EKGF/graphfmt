/** The requests of `graphfmt lsp` that the Language Server Protocol does not have. */

/** What tells graphfmt the format of a document. */
export interface DocumentIdentity {
  readonly uri: string;
  readonly languageId: string;
}

/** A format that graphfmt can convert a document to. */
export interface Target {
  /** Its name in the request to convert. */
  readonly syntax: string;
  readonly name: string;
  /** The languages for a document in it, the best one first. */
  readonly languages: readonly string[];
}

export interface ConvertRequest extends DocumentIdentity {
  readonly text: string;
  readonly syntax: string;
  /** The address of the document on the web. */
  readonly base?: string;
}

/** A line that the command would print. The type is that of `window/logMessage`. */
export interface Remark {
  readonly type: number;
  readonly message: string;
}

export interface Converted {
  readonly text: string;
  readonly remarks: readonly Remark[];
}

const WARNING = 2;

/** The remarks about one conversion. */
export class Remarks {
  readonly warnings: readonly string[];
  readonly notes: readonly string[];

  constructor(remarks: readonly Remark[]) {
    const messages = (isWarning: boolean) =>
      remarks.filter(({ type }) => type <= WARNING === isWarning).map(({ message }) => message);
    this.warnings = messages(true);
    this.notes = messages(false);
  }

  /** One message for all warnings, if there are any. The log has the others. */
  get summary(): string | undefined {
    const [first, ...others] = this.warnings;
    if (first === undefined) {
      return undefined;
    }
    return others.length === 0 ? first : `${first} (and ${others.length} more in the log)`;
  }
}

/** The first of the languages that the editor knows. Without one, it shows plain text. */
export function knownLanguage(target: Target, known: readonly string[]): string {
  return target.languages.find((language) => known.includes(language)) ?? 'plaintext';
}

/** Whether graphfmt needs the address of the document to convert it. */
export function needsBase(error: unknown): boolean {
  if (typeof error !== 'object' || error === null || !('data' in error)) {
    return false;
  }
  const { data } = error;
  return (
    typeof data === 'object' && data !== null && 'needsBase' in data && data.needsBase === true
  );
}
