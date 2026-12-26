# Changelog

## Unreleased
### Features

- **`graphfmt --fibo`** writes RDF/XML in the layout that rdf-toolkit 2.0 gives
  FIBO, in place or from standard input to standard output.
- **`--check`** lists the files that would change, and writes nothing.
- **Comments**: in the canonical form a remark above a subject becomes a
  `skos:editorialNote`, unless you pass `--keep-comments`. The comments
  that the OWL API generated are left out, with a note that says how many. Every
  other comment stays with what it belongs to, and `--remove-comments` leaves
  them out. `--fibo` says how many it leaves out.
- **`graphfmt namespaces`** creates or updates a `.namespaces` file from the
  documents in a folder.
- **`--override-prefixes`** gives every file the prefixes of the `.namespaces`
  files.
- **`--output`** converts a file from Turtle to RDF/XML, or from RDF/XML to
  Turtle, with its comments.
- **Installation** with uv, pip, pipx, Homebrew, Cargo and npm, or as a ZIP
  with a checksum, for Linux, macOS and Windows.
- **A [pre-commit](https://pre-commit.com) hook**, `graphfmt-fibo`.
