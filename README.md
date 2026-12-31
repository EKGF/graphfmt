# graphfmt

A formatter and converter for graph files. It works on any RDF: data, vocabularies,
SHACL shapes and ontologies. It writes one document for one graph, whatever the order
of the statements in the file, so that a small change is a small diff, whichever tool
saved it.

It formats Turtle, TriG, N-Triples, N-Quads and RDF/XML in its own canonical form, and
RDF/XML also in the layout that FIBO uses. It converts each of them to the others, and
web pages with RDFa to any of them. [Notation3](https://ekgf.org/graphfmt/notation3/)
files, with rules, get one layout too, but keep the order of their author.
[JSON-LD](https://ekgf.org/graphfmt/json-ld/) files keep their context and shape. They
convert to Turtle, TriG, N-Triples, N-Quads and RDF/XML, and back. Ontologies in
[OWL functional syntax](https://ekgf.org/graphfmt/owl-functional/),
[OWL/XML](https://ekgf.org/graphfmt/owl-xml/),
[OWL Manchester syntax](https://ekgf.org/graphfmt/owl-manchester/) and
[OWL/JSON](https://ekgf.org/graphfmt/owl-json/) have one document too.

**Documentation: <https://ekgf.org/graphfmt/>**

```sh
graphfmt products.ttl ontology.rdf           # rewrite the files in place
graphfmt rules.n3                            # Notation3, in your own order
graphfmt shop.jsonld                         # JSON-LD, in the same shape
graphfmt shop.ofn                            # OWL functional syntax
graphfmt shop.owx                            # OWL/XML
graphfmt shop.omn                            # OWL Manchester syntax
graphfmt shop.owj                            # OWL/JSON
graphfmt --check *.ttl                       # list the files that would change
graphfmt --syntax turtle < in.ttl > out.ttl  # standard input to standard output
graphfmt shop.rdf --output shop.ttl          # RDF/XML to Turtle, or back
graphfmt shop.html --output shop.ttl         # the RDFa of a web page to Turtle
graphfmt --fibo ontology.rdf                 # RDF/XML in the layout of FIBO
```

The file name tells the syntax: `.ttl` is Turtle, `.trig` is TriG, `.nt` is N-Triples,
`.nq` is N-Quads, `.n3` is Notation3, `.jsonld` is JSON-LD, `.ofn` is OWL functional
syntax, `.owx` is OWL/XML, `.omn` is OWL Manchester syntax, `.owj` and `.owjl` are OWL/JSON,
and `.rdf` and `.xml` are RDF/XML.
An `.owl` file can be RDF/XML, OWL/XML, OWL functional syntax, OWL Manchester syntax or Turtle:
graphfmt looks at how it starts. `.html`, `.htm` and `.xhtml` are web pages with RDFa, which graphfmt reads but
never writes. A `.json` file is JSON-LD if it has a keyword such as `@context` at its top,
and is left alone if not.
`--syntax` overrules the name, and is needed for standard input.

## Install

```sh
uv tool install graphfmt
```

Or run it once with `uvx graphfmt --help`. The other ways to install the native
executable, on Linux, macOS (Apple silicon) and Windows:

```sh
python -m pip install graphfmt
npm install --save-dev @ekgf/graphfmt
brew install ekgf/tap/graphfmt
cargo binstall graphfmt
```

`cargo install graphfmt --locked` compiles it. See
[Install](https://ekgf.org/graphfmt/install/) for standalone downloads, supported
platforms and pinning a version.

### As a pre-commit hook

With [pre-commit](https://pre-commit.com), add this to
`.pre-commit-config.yaml`:

```yaml
repos:
  - repo: https://github.com/EKGF/graphfmt
    rev: v0.0.1
    hooks:
      - id: graphfmt-fibo
```

It writes the `.rdf` and `.owl` files of each commit in the layout of FIBO.
pre-commit builds graphfmt the first time, which needs a Rust toolchain and takes
minutes. [CI and pre-commit](https://ekgf.org/graphfmt/automation/) shows how to
use an installed graphfmt instead, also for the canonical form.

## The canonical form

```turtle
PREFIX ex: <http://example.org/>
PREFIX owl: <http://www.w3.org/2002/07/owl#>
PREFIX rdfs: <http://www.w3.org/2000/01/rdf-schema#>

ex:Account a ex:Reviewed , owl:Class ;
    rdfs:subClassOf
        ex:Agreement ,
        [ a owl:Restriction ;
            owl:onProperty ex:hasHolder ;
            owl:someValuesFrom ex:Party
        ] ;
    rdfs:label "account"@en , "rekening"@nl ;
    owl:disjointWith ex:Person , ex:Place ;
.
```

The [Turtle design](https://legra-ai.github.io/rdf-turtle-codec/docs/deterministic-serialization/#form-1-turtle-layout)
has every rule. In short:

- **One order.** Ontologies come first, then the other IRIs, then blank nodes.
  `rdf:type`, `rdfs:subClassOf`, `rdfs:label` and a few other properties come
  first in a subject. The rest is in the order of Unicode code points.
- **One rule for several values.** Types, other values and the members of a
  list stay on one line if the whole line has at most 120 characters (Unicode
  code points). Otherwise each one has a line of its own.
- **Blank nodes** are written where they are used. One that is used twice, or
  that refers to itself, gets a label made from its content, not a number, so
  that a change elsewhere in the file does not rename it.
- **An empty list** is `()`, not `rdf:nil`.
- **Literals** are never changed.

RDF/XML has the same order, blank node labels and prefixes, and needs a few rules
of its own:

- An individual is an `owl:NamedIndividual` element, and the element of any other
  subject is its first type. Other types are `rdf:type` elements. Blank nodes are nested, and labels are `rdf:nodeID`.
- There are no entities, and every IRI is written in full.
- The name of an element always has a prefix. A property whose IRI has no part
  that can be such a name is an error, and so is a character that XML 1.0 does
  not have.
- The content of `rdf:parseType="Literal"` is written as text with the datatype
  `rdf:XMLLiteral`, in the canonical form that the RDF/XML standard prescribes.

In a test with 300 random graphs, one more statement changed at most 10 lines
of the Turtle file, and at most 5 in 299 of them.

### Prefixes

Only the prefixes that the text uses are declared, the shortest first. A prefix
comes from the first of these that has one for the namespace:

1. the document itself;
2. the nearest `.namespaces` file: in the folder of the document, or in one
   above it, up to the root of the repository (the folder with `.git`);
3. the well-known vocabularies that are built in;
4. the namespace itself: graphfmt makes a readable prefix from it, and says so.

graphfmt makes a prefix only for a namespace of terms: those of subjects,
properties, datatypes and classes. Links to other pages stay whole, and so does
the IRI of an ontology.

A `.namespaces` file has one prefix and its namespace on each line:

```text
# our own
acme https://data.acme.example/ns/

# published by others: do not touch
!vendor/**
```

`graphfmt namespaces` creates or updates that file from the documents in the
folder: it adds a line for each namespace that no `.namespaces` file has yet,
and keeps the other lines. Where the documents do not agree on a prefix, it says
so and adds nothing. `--prune` removes the lines that no document uses, and
`--check` only tells whether something would change.

The prefix of the document itself wins, because a document can come from
somebody else. With `--override-prefixes` the nearest `.namespaces` file that has
the namespace wins, and graphfmt reports each prefix that it replaces.

A file that matches a line with `!` is not touched or checked. The patterns are
those of `.gitignore`, relative to the folder of the `.namespaces` file.

Two namespaces that are almost equal, such as `http://…` and `https://…`, are
often a mistake. graphfmt warns about them and does not change them; `--check`
fails.

### Comments

Comments are not part of the graph, so nobody who uses the graph sees them.
graphfmt therefore turns a remark directly above a subject with an IRI into a
`skos:editorialNote` of that subject, and one at the top of the file into a note
of its only `owl:Ontology`. **This is the only case in which the canonical form
changes the graph.** Each new note is reported, and `--check` fails if there is
one to make. Notes are published with your graph: remove internal remarks first,
or pass `--keep-comments`.

The comments that the OWL API writes into every file are left out: the banners
of sections, its own name and version, and the IRI of a subject above that
subject. graphfmt reports how many, and `--keep-comments` keeps them.

Every other comment stays, with what it belongs to: code, headings, licences,
labels of one or two words, and all comments on a property, value or prefix.

- A comment on lines of its own belongs to what follows it: a subject, a property,
  a value or a prefix. It moves with that.
- A comment at the end of a line belongs to what that line says.
- Comments before the first directive stay at the top, and comments with nothing
  after them stay at the end of their block.

The text never changes, apart from its indentation. `--remove-comments` leaves
the comments out. XML processing instructions have no place in the canonical
form: a file that has them is refused, unless you pass that option.

### Conversion

`graphfmt shop.rdf --output shop.ttl` writes the same graph in the other syntax,
and leaves the input as it is. The names tell the syntaxes; `--to` does for
standard output. With `--check`, exit code 1 says that the output is out of date.

Comments go along. XML allows no `--` in a comment, so such a comment is left
out, with a warning. A property whose IRI cannot be the name of an XML element
is an error, and nothing is written.

## The layout of `--fibo`

`--fibo` writes RDF/XML as the EDM Council's
[rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) 2.0 does with the
options that the Financial Industry Business Ontology
([FIBO](https://github.com/edmcouncil/fibo)) uses in its commit hook:
`--use-dtd-subset --inline-blank-nodes --infer-base-iri
--omit-xmlns-namespace`. The rules of that layout are the work of the authors
of rdf-toolkit, and graphfmt follows them with thanks.

FIBO has 296 RDF/XML files, and the hook formats 291 of them. graphfmt gives
290 of those 291 back byte for byte, also after their statements were put in a
random order. For the other five it writes what rdf-toolkit writes.

The one file that differs, `SecuritiesIdentificationIndividuals.rdf`, has two
restrictions that rdf-toolkit cannot tell apart, so it keeps the order it
finds. graphfmt always writes them in the same order, and rdf-toolkit leaves
the result as it is.

### Three changes to literals

As rdf-toolkit does, `--fibo` removes white space at the ends of a literal,
turns carriage returns into line feeds, and puts the region of a language tag
in upper case (`en-us` becomes `en-US`). Each literal that changes is reported
on standard error.

### Comments

As rdf-toolkit does, `--fibo` leaves out comments and XML processing
instructions. graphfmt says so on standard error, with their number.

### What is refused

rdf-toolkit leaves out or changes a statement in some cases. graphfmt stops
with an error instead, and leaves the file as it was. The most common one is a
blank node that two statements refer to: nested in one place, it would be lost
in the other. The error names the node and the statements.

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Every file was formatted, or was formatted already |
| 1 | `--check` found files that would change (`.namespaces` too), or namespaces that are almost equal |
| 2 | The command line is not valid |
| 3 | A file is not valid; the message has the line and column |
| 4 | The graph cannot be written in this layout, or something would be lost |
| 5 | A file could not be read or written |
| 6 | A limit on memory or nesting was reached |

All files are processed even if one fails. The code is that of the first
failure; 1 is returned only if nothing failed.

A file is replaced only when its new content is complete. A failure leaves it
as it was.

## Large files

The statements are sorted in up to 256 MiB of memory, and on disk beyond that.
One top-level subject with everything nested in it has to fit in 64 MiB, and
the namespaces of the terms in 16 MiB.

## Licence

MIT. [NOTICE.md](NOTICE.md) has the licence of rdf-toolkit.
