---
title: "Contributing"
description: "How to report a problem, build and test graphfmt, and send a change."
permalink: /contributing/
nav_order: 16
grapharch:
  subject: urn:graphfmt:website:page:contributing
---

# Contributing

graphfmt is open source under the MIT licence. Issues and pull requests are welcome
on [GitHub](https://github.com/EKGF/graphfmt).

## Report a problem

You do not have to be a programmer to help. If graphfmt refuses a file that you think
it should accept, or writes something that you did not expect,
[open an issue](https://github.com/EKGF/graphfmt/issues) with the message and, if you
can share it, a small file that shows the problem.

## Build from source

```sh
git clone https://github.com/EKGF/graphfmt
cd graphfmt
cargo build --release --locked
./target/release/graphfmt --version
```

`rust-toolchain.toml` pins the Rust toolchain, and `rustup` installs it.

## Principle

One graph, one document. The output depends on the statements of the input and on the
prefixes that it declares, never on their order or on blank node labels.
[Notation3](notation3.md) and [JSON-LD](json-ld.md) are the exceptions: the one keeps the order
of the author, the other the shape. What the
layout cannot say is an error that names the statement. The
[three changes of literals](fibo-layout.md#three-changes-to-literals) under `--fibo`
are the only changes of a statement, and each one is reported.

## Architecture

```text
--fibo:    RdfXmlReader → LiteralNormaliser → OrderingStage → DocumentWriter → DocumentSink
otherwise: the reader of the format → PrefixCollector → OrderingStage
           → the writer of the format → DocumentSink
```

A document goes from any reader through one stream of statements to any writer, so a
conversion gives the same bytes as formatting the same graph in the new format. The
folder `src/formats` has a folder for each format, with its reader, its writer and the
facts on which the rest depends, such as its file extensions and what it cannot hold. In a
format with one statement on each line, the lines are sorted, and `OrderingStage` has no part.
`src/formats/mod.rs` says how to add one.

Most of the work is done in libraries of their own. Change them there:

- [rdf-canonical-form](https://github.com/legra-ai/rdf-canonical-form) decides the
  order of the statements, and sorts them on disk when there are many;
- [rdf-xml-codec](https://github.com/legra-ai/rdf-xml-codec) reads RDF/XML, and
  writes the FIBO layout and the canonical layout;
- [rdf-turtle-codec](https://github.com/legra-ai/rdf-turtle-codec) reads Turtle, and
  writes the canonical layout, as it does for TriG;
- [rdf-line-codec](https://github.com/legra-ai/rdf-line-codec) reads N-Triples and N-Quads,
  and writes their lines;
- [rdf-n3-codec](https://github.com/legra-ai/rdf-n3-codec) reads Notation3. Its layout is
  in `src/formats/n3` here;
- [rdf-jsonld-codec](https://github.com/legra-ai/rdf-jsonld-codec) reads JSON and breaks its
  lines. The order is in `src/formats/jsonld` here;
- [owl-functional-codec](https://github.com/legra-ai/owl-functional-codec) reads and writes OWL
  functional syntax, and [owl-canonical-form](https://github.com/legra-ai/owl-canonical-form)
  decides the order of the axioms. They never become statements;
- [owl-xml-codec](https://github.com/legra-ai/owl-xml-codec) reads and writes OWL/XML,
  [owl-manchester-codec](https://github.com/legra-ai/owl-manchester-codec) OWL Manchester syntax, and
  [owl-json-codec](https://github.com/legra-ai/owl-json-codec) OWL/JSON;
- [rdf-rdfa-codec](https://github.com/legra-ai/rdf-rdfa-codec) reads the RDFa in web
  pages;
- [iri-namespace](https://github.com/legra-ai/iri-namespace) decides where an IRI
  splits into a prefix and a name, and which prefix a namespace gets.

This repository has the command line, the `.namespaces` files, the choice of which
namespaces need a prefix, and for `--fibo` the changes of literals and the base IRI.

## Verification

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
```

Five slow tests are left out by default. The first formats all of FIBO, also with its
statements in random orders. The second does that with five ontologies of the
[OBO Foundry](https://obofoundry.org/). The third formats the files of the W3C tests for
Turtle, TriG, N-Triples, N-Quads and RDF/XML, and the fourth those for Notation3. The
fifth measures memory.

```sh
./.scripts/fetch-fibo.sh target/fibo
GRAPHFMT_FIBO_DIR=target/fibo \
  cargo test --release --test fibo -- --ignored --nocapture
./.scripts/fetch-obo.sh target/obo
GRAPHFMT_OBO_DIR=target/obo \
  cargo test --release --test obo -- --ignored --nocapture
./.scripts/fetch-w3c.sh target/w3c
GRAPHFMT_W3C_DIR=target/w3c \
  cargo test --release --test w3c -- --ignored --nocapture
./.scripts/fetch-n3.sh target/n3
GRAPHFMT_N3_DIR=target/n3 \
  cargo test --release --test w3c_n3 -- --ignored --nocapture
cargo test --release --test memory -- --ignored --nocapture
```

Write a failing test first when you correct a bug.

## Commits

Commits follow [Conventional Commits](https://www.conventionalcommits.org/) with
exactly one scope: `cli`, `fibo`, `form`, `order`, `docs`, `ci`, `deps` or `release`. CI checks
the messages. Commits have to be signed.

## Releases

There are no releases at the moment: the next one follows when graphfmt knows more
formats. If users will notice the change, describe it under
`## Unreleased` in `CHANGELOG.md`.
[packaging/README.md](https://github.com/EKGF/graphfmt/blob/main/packaging/README.md)
says how the packages are built and published.

## This website

[GraphArch](https://github.com/EKGF/grapharch) builds this website from the Markdown
pages in `docs/site/` and the definitions in `docs/site/grapharch.ttl`. It is published on
every push to `main`.
