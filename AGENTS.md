# graphfmt contributor guidance

## Principle

One graph, one document. The output depends on the statements of the input and
on the prefixes it declares, never on their order or on blank node labels.
Notation3 and JSON-LD are the exceptions: the one keeps the order of the author, the
other the context and the shape.
In canonical form 1 it also depends on the `.namespaces` files of the project.
What the layout cannot say is an error that names the statement. Never drop,
change or repeat a statement; the three changes of literals under `--fibo` are
the only exception, and each one is reported.

## Architecture

Canonical form 1 (`src/canonical`): `TurtleReader` (rdf-turtle-codec) →
`PrefixCollector` and `OrderingStage` → `DocumentWriter` (rdf-turtle-codec) →
`Body` → `DocumentSink`. The body is kept, on disk when long, until the header
is known. `src/project` finds the `.namespaces` files. Which namespaces get a
generated prefix is decided in `src/prefixes/vocabulary.rs` alone.

Notation3 (`src/formats/n3`) is formatted as syntax, in the order of the author:
`N3TokenReader` (rdf-n3-codec) → `Tokens` → `Split`, which takes the declarations
out → `Printer` (`layout`) → `Proof`, which reads the new text beside the source and
compares them token by token → `DocumentSink`. The layout looks at most 64 KiB
ahead.

JSON-LD (`src/formats/jsonld`) is formatted as JSON: `JsonTokenReader`
(rdf-jsonld-codec) → `Arranger`, which sorts the members of each object and the top
`@graph` in a `Log` → `Walk` → `JsonLayout` (rdf-jsonld-codec) → `Digest`, which
compares the new text with the source → `DocumentSink`. The log and long sorts are
on disk. To convert it (`src/formats/jsonld/convert`), `JsonLdSource` is a reader like those
of the other formats, on the `JsonLdReader` of the codec. To make it from another format,
`JsonLdWriter` writes a `JsonLdDraft`, which goes through the same formatter.

OWL functional syntax (`src/formats/functional`), OWL/XML (`src/formats/owl_xml`), OWL
Manchester syntax (`src/formats/manchester`) and OWL/JSON (`src/formats/owl_json`) are formatted as axioms, never as triples. They share `src/formats/ontology`, and an
`OntologySyntax` says what differs. For functional syntax:
`FunctionalReader` (owl-functional-codec) → `Intake`, which gives every comment its axiom →
`OrderingStage` (owl-canonical-form, sorted on disk when large) → `Printer`, with
`FunctionalWriter` (owl-functional-codec) → `Digest`, which reads the new text and compares it with
what was to be written → `DocumentSink`. Never compare axioms with `==`: on large sets
that takes the square of their number.

`--fibo` (`src/formatter.rs`): `RdfXmlReader` (rdf-xml-codec) → `LiteralNormaliser` → `OrderingStage`
(rdf-canonical-form, sorted on disk when large) → `DocumentWriter`
(rdf-xml-codec) → `DocumentSink`.

- The order of axioms belongs in
  [owl-canonical-form](https://github.com/legra-ai/owl-canonical-form), and the layout of OWL
  functional syntax in
  [owl-functional-codec](https://github.com/legra-ai/owl-functional-codec), and that of OWL/XML in
  [owl-xml-codec](https://github.com/legra-ai/owl-xml-codec), and that of OWL Manchester syntax in
  [owl-manchester-codec](https://github.com/legra-ai/owl-manchester-codec), and that of OWL/JSON in
  [owl-json-codec](https://github.com/legra-ai/owl-json-codec).
- The order of statements belongs in
  [rdf-canonical-form](https://github.com/legra-ai/rdf-canonical-form), the
  layout of Turtle in
  [rdf-turtle-codec](https://github.com/legra-ai/rdf-turtle-codec), the layout of
  RDF/XML in
  [rdf-xml-codec](https://github.com/legra-ai/rdf-xml-codec), and where an IRI
  splits into a prefix and a name in
  [iri-namespace](https://github.com/legra-ai/iri-namespace). Change them there.
- This crate has what FIBO's commit hook adds: the base IRI taken from the
  first ontology, the three changes of literals, and the command line.
- `graphfmt lsp` (`src/lsp`, feature `lsp`) formats with `Layout::format` in
  `src/tool/job.rs`, as the command does, so that both write the same bytes and
  report the same remarks. `server.rs` takes messages in order; formatting
  (`format.rs`) and reading for errors (`checking.rs`) are tasks that a new
  version of the document stops. `edits.rs` makes the small edits.
  `converting.rs` has the requests to convert, which are not in the protocol.
- `src/tool/replace.rs` compares the output with the file while it is made. It
  writes a new file beside it from the first difference on, and renames it at
  the end.

Nothing that grows with the document is held in memory outside the sorts. A
`// bounded:` comment says why a collection is small.

All file I/O, in tests too, goes through
[async-fs-io](https://github.com/legra-ai/async-fs-io);
`.scripts/lint-fs-io.sh` fails on `std::fs` and `tokio::fs`. Never do blocking
file I/O on a Tokio task.

The extension for VS Code is in `editors/vscode`. It only starts `graphfmt lsp`:
what an editor shows or changes is decided in the server.

## Conventions

- Rust 2024, pinned nightly (`rust-toolchain.toml`); rustfmt and clippy
  config as in the other EKGF tools.
- Conventional commits with one scope from: `cli`, `fibo`, `form`, `order`, `docs`,
  `ci`, `deps`, `release`, `vscode`.
- Fail fast, with no silent fallbacks. Write a regression test first for bugs.
- Never `set -e` in shell scripts.
- Every release is a patch bump (`x.y.z` → `x.y.z+1`), including breaking
  changes and new APIs. Never bump the minor or major version.

## Releases

The release gate is closed now. While it is open, every merge that runs CI is
released as the next patch version, on all channels. Describe what users notice under "## Unreleased" in `CHANGELOG.md`. The `publish`
key in `Cargo.toml` is the release gate: with `publish = false`, no merge and no
tag releases or publishes anything. Only the owner opens or closes it. A new job
that can write to the repository or publish has to need `release-gate`.
[packaging/README.md](packaging/README.md) says how releases work.

## Verification

`cog install-hook --all` installs the Git hooks from `cog.toml`.

```sh
./.scripts/lint-fs-io.sh
cargo fmt --all --check
cargo clippy --lib -- -D warnings
cargo clippy --bins -- -D warnings
cargo clippy --tests -- -D warnings
cargo test --lib
cargo test --tests
python3 packaging/third_party_licenses.py
python3 -m unittest discover -s packaging/tests
node --test npm/tests/launcher.test.cjs
(cd editors/vscode && pnpm install && pnpm check && pnpm test && pnpm build)
```

`editors/vscode/tests/integration/run.ts` says how to test the extension in a real
VS Code, as CI does.

Some tests are slow and need a release build. The first formats all of FIBO at
a pinned commit in both layouts, also with its statements in random orders; the
second measures memory. The others format or convert the documents of
the W3C tests.

```sh
./.scripts/fetch-fibo.sh target/fibo
GRAPHFMT_FIBO_DIR=target/fibo \
  cargo test --release --test fibo -- --ignored --nocapture
cargo test --release --test memory -- --ignored --nocapture
./.scripts/fetch-w3c.sh target/w3c
GRAPHFMT_W3C_DIR=target/w3c cargo test --test w3c -- --ignored --nocapture
./.scripts/fetch-n3.sh target/n3
GRAPHFMT_N3_DIR=target/n3 cargo test --test w3c_n3 -- --ignored --nocapture
./.scripts/fetch-jsonld.sh target/jsonld
GRAPHFMT_JSONLD_DIR=target/jsonld cargo test --test w3c_jsonld -- --ignored --nocapture
```

`tests/fixtures/form1/out` is the canonical form of `tests/fixtures/form1/in`.
`tests/fixtures/n3`, `tests/fixtures/jsonld`, `tests/fixtures/functional`,
`tests/fixtures/owl_xml`, `tests/fixtures/owl_manchester` and `tests/fixtures/owl_json` are the same
for Notation3, JSON-LD, OWL functional syntax, OWL/XML, OWL Manchester syntax and OWL/JSON.
Look at every changed line before you replace a file there.

`tests/fixtures/out` is the output of rdf-toolkit 2.0 for `tests/fixtures/in`:

```sh
java -jar rdf-toolkit.jar -sd tests/fixtures/in -sdp '(.*)\.rdf' \
  -td tests/fixtures/out -tdp '$1.rdf' -sfmt rdf-xml -tfmt rdf-xml \
  -dtd -ibn -ibi -oxn
```
