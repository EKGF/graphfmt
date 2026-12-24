# graphfmt contributor guidance

## Principle

One graph, one document. The output depends on the statements of the input and
on the prefixes it declares, never on their order or on blank node labels.
What the layout cannot say is an error that names the statement. Never drop,
change or repeat a statement; the three changes of literals under `--fibo` are
the only exception, and each one is reported.

## Architecture

`RdfXmlReader` (rdf-xml-codec) → `LiteralNormaliser` → `OrderingStage`
(rdf-canonical-form, sorted on disk when large) → `DocumentWriter`
(rdf-xml-codec) → `DocumentSink`.

- The order of statements belongs in
  [rdf-canonical-form](https://github.com/legra-ai/rdf-canonical-form), the
  layout of RDF/XML in
  [rdf-xml-codec](https://github.com/legra-ai/rdf-xml-codec), and where an IRI
  splits into a prefix and a name in
  [iri-namespace](https://github.com/legra-ai/iri-namespace). Change them there.
- This crate has what FIBO's commit hook adds: the base IRI taken from the
  first ontology, the three changes of literals, and the command line.
- `src/tool/replace.rs` compares the output with the file while it is made. It
  writes a new file beside it from the first difference on, and renames it at
  the end.

Nothing that grows with the document is held in memory outside the sorts. A
`// bounded:` comment says why a collection is small.

All file I/O, in tests too, goes through
[async-fs-io](https://github.com/legra-ai/async-fs-io);
`.scripts/lint-fs-io.sh` fails on `std::fs` and `tokio::fs`. Never do blocking
file I/O on a Tokio task.

## Conventions

- Rust 2024, pinned nightly (`rust-toolchain.toml`); rustfmt and clippy
  config as in the other EKGF tools.
- Conventional commits with one scope from: `cli`, `fibo`, `order`, `docs`,
  `ci`, `deps`, `release`.
- Fail fast, with no silent fallbacks. Write a regression test first for bugs.
- Never `set -e` in shell scripts.
- Every release is a patch bump (`x.y.z` → `x.y.z+1`), including breaking
  changes and new APIs. Never bump the minor or major version.

## Releases

`publish = false` in `Cargo.toml` is the release gate: while it is closed, no
merge and no tag releases or publishes anything. Only the owner opens it. A new
job that can write to the repository or publish has to need `release-gate`.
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
python3 -m unittest discover -s packaging/tests
node --test npm/tests/launcher.test.cjs
```

Two tests are slow and need a release build. The first formats all of FIBO at
a pinned commit, also with its statements in random orders; the second
measures memory.

```sh
./.scripts/fetch-fibo.sh target/fibo
GRAPHFMT_FIBO_DIR=target/fibo \
  cargo test --release --test fibo -- --ignored --nocapture
cargo test --release --test memory -- --ignored --nocapture
```

`tests/fixtures/out` is the output of rdf-toolkit 2.0 for `tests/fixtures/in`:

```sh
java -jar rdf-toolkit.jar -sd tests/fixtures/in -sdp '(.*)\.rdf' \
  -td tests/fixtures/out -tdp '$1.rdf' -sfmt rdf-xml -tfmt rdf-xml \
  -dtd -ibn -ibi -oxn
```
