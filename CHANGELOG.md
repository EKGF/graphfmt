# Changelog

## Unreleased
### Features

- **`graphfmt --fibo`** writes RDF/XML in the layout that rdf-toolkit 2.0 gives
  FIBO, in place or from standard input to standard output.
- **`--check`** lists the files that would change, and writes nothing.
- **Comments** stay with what they belong to in the canonical form, and
  `--remove-comments` leaves them out. `--fibo` says how many it leaves out.
- **Installation** with uv, pip, pipx, Homebrew, Cargo and npm, or as a ZIP
  with a checksum, for Linux, macOS and Windows.
- **A [pre-commit](https://pre-commit.com) hook**, `graphfmt-fibo`.
