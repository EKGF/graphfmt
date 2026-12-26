/** A version of graphfmt, which is also the version of the extension. */
export class Version {
  readonly #parts: readonly [number, number, number];

  private constructor(parts: readonly [number, number, number]) {
    this.#parts = parts;
  }

  /** Finds the version in a text such as `graphfmt 1.2.3`. */
  static find(text: string): Version | undefined {
    const match = /\b(\d+)\.(\d+)\.(\d+)\b/.exec(text);
    return match ? new Version([Number(match[1]), Number(match[2]), Number(match[3])]) : undefined;
  }

  isOlderThan(other: Version): boolean {
    const [major, minor, patch] = other.#parts;
    const [ownMajor, ownMinor, ownPatch] = this.#parts;
    return (ownMajor - major || ownMinor - minor || ownPatch - patch) < 0;
  }

  toString(): string {
    return this.#parts.join('.');
  }
}
