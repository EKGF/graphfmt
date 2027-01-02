# Changelog

## Unreleased
- **Faster in the editor with many very long names.** For a Turtle file with 16 namespaces of almost a
  megabyte each, the language server took almost 4 seconds. Now it takes 0.2 seconds.
- **Two limits when you convert JSON-LD.** `graphfmt shop.jsonld --output shop.ttl` now also counts the names
  that are directly in an object at the top of the file, such as `"price"`, towards the 16 MiB for one
  node. In our test, an object with 200,000 different names was still converted, and one with 250,000 was not.
  And a term of a context can be defined through at most 256 others. A file with more stays as it is, with
  exit code 6. Formatting JSON-LD has neither limit.

## 0.0.3 (2026-12-31)
- **Notation3 files, with their rules.** `graphfmt rules.n3` puts a rule such as
  `{ ?p a :Bargain } => { ?p :isPopular true } .` in one layout. The order of the
  statements and all comments stay as you wrote them. `--check` and the language server
  know the format too. Files can have the triple terms, annotations and base directions of
  RDF 1.2, such as `:cup :price 6 {| :since 2026 |} .` See
  [Notation3](https://ekgf.org/graphfmt/notation3/).
- **Nothing in RDF/XML goes missing without a word.** A triple term or a base direction in a file
  without `rdf:version="1.2"` has no meaning in RDF/XML, and graphfmt dropped it. Now this is an error
  with exit code 4, which says what to add. Attributes that have no place in the graph, such as `xml:lang`
  on a value with a datatype, are still left out, with a warning that says how many. See
  [The canonical layout](https://ekgf.org/graphfmt/canonical-layout/#what-rdfxml-has-no-meaning-for).
- **TriG.** graphfmt formats `.trig` files, on the command line and in editors: Turtle
  with a block for each named graph. `--output` converts TriG to Turtle or RDF/XML and
  back. A file with named graphs has no place in those two, so that is an error with exit
  code 4, and no graph is ever dropped. See
  [The canonical layout](https://ekgf.org/graphfmt/canonical-layout/#trig).
- **N-Triples and N-Quads.** graphfmt formats `.nt` and `.nq` files, and converts them to
  every other format and back. Every line has the canonical form that RDF 1.2 defines, and
  the lines are sorted. See
  [The canonical layout](https://ekgf.org/graphfmt/canonical-layout/#n-triples-and-n-quads).
- `graphfmt namespaces` reads `.trig`, `.nt` and `.nq` files too.
- **Labels of blank nodes that are nearly the same** no longer depend on the order in the
  file. If shared blank nodes said the same, and only their comments or what refers to them
  differed, each run could swap their labels or comments, and `--check` kept failing. For
  such nodes the numbers behind the labels, `-2` and up, can change once.
- **Invisible characters are written as codes.** Text copied from a web page can have a
  zero-width space, or a character that shows a line in another order than it is written. In
  RDF/XML it is now `Standing&#x200B;desk`, and in Turtle and TriG `Standing\u200Bdesk`, in
  strings and in IRIs. Notation3 has these codes too. The value stays the same. In
  strings of Turtle and TriG, control characters, line separators and the byte order mark were
  written that way already. See
  [The canonical layout](https://ekgf.org/graphfmt/canonical-layout/#invisible-characters).
- **A warning for comments that can look different from what they say**, because a character
  such as U+202E changes the direction of the text. The comment stays as it is. In editors,
  it is marked while you type.
- **JSON-LD files, in the shape that you gave them.** `graphfmt shop.jsonld` keeps your
  context, names, values and nesting. It sorts the members of objects, and the nodes in the
  `@graph` of the document. A character that nobody sees, such as a zero-width space, becomes a
  code such as `\u200B`. `.json` files work too; one without a keyword such as `@context` is
  refused and stays as it is, unless you add `--syntax json-ld`. The language
  server formats `.jsonld` files too. In VS Code their language is now JSON-LD instead of JSON,
  so that settings for them change no other JSON file.
  graphfmt never fetches a context, but a line such as
  `@context https://example.com/shop/v1 contexts/shop-v1.jsonld` in `.namespaces` names your copy
  of one. See
  [JSON-LD](https://ekgf.org/graphfmt/json-ld/).
- **Convert JSON-LD.** `graphfmt shop.jsonld --output shop.ttl` writes its graph as Turtle, or in
  every other format. A name that the context does not know is an error,
  so that no data goes away silently. Contexts come from the file, or from your local copies. See
  [JSON-LD](https://ekgf.org/graphfmt/json-ld/#convert-json-ld).
- **Make JSON-LD.** `graphfmt shop.ttl --output shop.jsonld` writes Turtle and every other format as
  JSON-LD, and *Convert to…* in VS Code offers it too. The context has the prefixes that the file
  uses. JSON has no comments, so graphfmt warns how many it left out. See
  [JSON-LD](https://ekgf.org/graphfmt/json-ld/#make-json-ld).
- A conversion that replaces its own source is refused if the new format cannot have some of
  the comments, such as one with `--` in RDF/XML.
- **Ontologies in OWL functional syntax.** `graphfmt shop.ofn` puts everything about one class or
  property together, and all axioms in one order, so that the same ontology is always the same file.
  Comments stay with their axiom. An axiom that is there twice is written once, and graphfmt tells
  you where. The prefixes come from the file, from `.namespaces` files or from the well-known
  vocabularies, as in Turtle. Imports are never opened. Rules (SWRL) are refused for now. The
  language server formats these files too, and VS Code knows `.ofn`. See
  [OWL functional syntax](https://ekgf.org/graphfmt/owl-functional/).
- **Ontologies in OWL/XML.** `graphfmt shop.owx` puts them in the same order as OWL functional
  syntax, with comments, prefixes and repetitions handled in the same way. An axiom is on one line if
  it fits. Relative IRIs become full ones. If programs disagree about what such an IRI means, a file
  that Protégé, ROBOT or another program with the OWL API wrote is read as they do, with a note. Any
  other file stays as it is, unless you choose with `--relative-iris owl-api` or `--relative-iris w3c`.
  Rules (SWRL) are refused for now. The language server and VS Code know `.owx` too. See
  [OWL/XML](https://ekgf.org/graphfmt/owl-xml/).
- **Ontologies in OWL Manchester syntax.** `graphfmt shop.omn` gives each class, property and
  individual one frame, in the same order as OWL functional syntax, with each statement on a line of
  its own. A property that has no frame in the file is an error, because it can be an object or a data
  property. If other names have no frame, graphfmt warns that some versions of Protégé do not open the
  file. Two forms of Protégé that the standard does not have are formatted, with a note: a frame such
  as `Class: ex:Pot and ex:Red`, and annotations before a name. A key with more than one property gets
  commas, as in `HasKey: ex:street, ex:number`, because the versions of the OWL API that we tried do not
  open it with the spaces of the standard. Rules (SWRL) and frames for inverse properties are refused
  for now. The language server and VS Code know `.omn` too. See
  [OWL Manchester syntax](https://ekgf.org/graphfmt/owl-manchester/).
- **Ontologies in OWL/JSON.** `graphfmt shop.owj` puts them in the same order as OWL functional
  syntax. A file keeps its form: one object, or a line for each axiom, as in `shop.owjl`. The locations
  of imports stay in your order. OWL/JSON is a draft, and not one of the five OWL 2 syntaxes of the
  W3C. Axioms in named graphs are refused for now. The language server and VS Code know `.owj` and
  `.owjl` too. See [OWL/JSON](https://ekgf.org/graphfmt/owl-json/).
- **`.owl` files in every format that graphfmt knows for them.** `graphfmt shop.owl` looks at how the
  file starts, and takes it for RDF/XML, OWL/XML, OWL functional syntax, OWL Manchester syntax or
  Turtle. The file keeps its format. RDF/XML in a file that ends in `.owx` is formatted as RDF/XML, with a note.
  See [which syntax](https://ekgf.org/graphfmt/usage/#owl-files).
- **Get the graph of a web page.** `graphfmt shop.html --output shop.ttl` writes the RDFa of
  an HTML or XHTML page as Turtle, or in every other format. The page stays as it is. `--base` tells the
  address of the page, which many pages need. graphfmt warns if the page has JSON-LD, which
  it does not read, or no RDFa. Pages in windows-1252 and other encodings keep every
  character, and a byte that is wrong in the encoding is an error with its place. See
  [Convert a file](https://ekgf.org/graphfmt/convert/#get-the-graph-of-a-web-page).
- **Relative IRIs in files without a base.** `--base` also tells the address of a Turtle,
  TriG or RDF/XML file. Relative IRIs become full ones with it. Without a base they stay an error,
  and the error now says what to do. See
  [Usage](https://ekgf.org/graphfmt/usage/#relative-iris).
- **IRIs with `.` and `..` as segments.** Two results were wrong, and changed the graph.
  With a base such as `http://example.org/a/b/..`, `<c>` is now
  `<http://example.org/a/b/c>` and `<#c>` is `<http://example.org/a/b/..#c>`, as RFC 3986
  says. And a full IRI such as `http://example.org/a/./b` in RDF/XML now stays as it is,
  as it did in Turtle.
- **Turtle files that start with a byte order mark**, as some editors on Windows write
  them, are formatted, and lose the mark. graphfmt refused them, and only read the mark
  in RDF/XML.
- **RDF/XML in other encodings.** Files in ISO-8859-1, windows-1252, UTF-16 and other
  encodings are formatted and converted, and are in UTF-8 afterwards. See
  [Usage](https://ekgf.org/graphfmt/usage/#files-in-another-encoding). An editor does not
  format them, because it could save the new text in the old encoding; it says so, and
  names the command that helps.
- Reified triples and annotations in Turtle can be nested more than 32 levels deep.
- **Long strings and many comments.** Turtle and TriG files with a string of a megabyte or
  more, and then very many comments, are formatted much faster.
- **An extension for VS Code** formats Turtle, TriG, N-Triples, N-Quads, RDF/XML,
  JSON-LD and Notation3 files and marks errors while you type. graphfmt is inside, and it has an
  icon: a semicolon made of two connected nodes. See
  [Editors](https://ekgf.org/graphfmt/editors/).
- **Convert in VS Code.** *graphfmt: Convert to…* shows a graph file or
  the RDFa of a web page in another format, as a new document. Other editors can do the
  same with two requests of `graphfmt lsp`. See
  [Editors](https://ekgf.org/graphfmt/editors/#convert-in-an-editor).
- **Exit code 6 for more limits.** If a file reaches one of these, `graphfmt shop.rdf` now ends with 6 and
  no longer with 3, because the file can be valid. In RDF/XML: an XML literal of more than 16 MiB, triple
  terms that nest too deep, and an XML declaration of more than 1,024 bytes. The last one is the same in
  OWL/XML and XHTML. In XHTML also entities that refer to one another in too long a chain.
- **A limit for namespaces in Turtle and TriG.** All prefixes and their namespaces together can have
  16 MiB, as in RDF/XML. A file with more stays as it is, with exit code 6.
- **The checksum files of the ZIPs for Windows work with `shasum -c`.** They had the line
  ending of Windows, so `shasum` on macOS and Linux did not find the ZIP.

## 0.0.2 (2026-12-26)
- **Format in your editor.** `graphfmt lsp` is a language server, for Neovim, Helix and
  every other editor that knows them. Formatting gives the same bytes as the command, and
  errors show while you type. See [Editors](https://ekgf.org/graphfmt/editors/).
- The crate has a feature `lsp`, on by default, with the language server. Programs that
  only use the library can turn it off with `default-features = false`.

## 0.0.1 (2026-12-26)
The first release. graphfmt formats graph files: RDF data, vocabularies, SHACL
shapes and ontologies. The same statements always give the same file, so a small
change is a small diff.

### Features

- **Turtle and RDF/XML in one canonical layout.** `graphfmt shop.ttl` rewrites a
  file in place. The order of the statements in the file and the labels of its
  blank nodes make no difference.
- **`--check`** writes nothing, lists the files that would change, and exits with
  code 1 if there are any. Use it in CI.
- **`--output`** converts a file from Turtle to RDF/XML or back.
- **`--fibo`** writes RDF/XML in the layout that rdf-toolkit 2.0 gives the
  Financial Industry Business Ontology (FIBO), with thanks to its authors. 290 of
  the 291 files that FIBO's commit hook formats come out the same, byte for byte.
- **`.namespaces` files** say which prefix belongs to which namespace, and which
  files to leave alone. `graphfmt namespaces` creates or updates one from the
  documents in a folder, and `--override-prefixes` uses its prefixes in every
  file.
- **Nothing is dropped silently.** What a layout cannot write is an error that
  names the statement, and the file stays as it was.
- **Files larger than memory.** The statements are sorted on disk if there are
  many.
- **A Rust library**, with the same behaviour as the command.
- **A [pre-commit](https://pre-commit.com) hook**, `graphfmt-fibo`.

### Before you format your first file

- **A remark above a subject becomes part of the graph**, as a
  `skos:editorialNote`, and is published with it. Remove remarks that are not
  meant for others, or pass `--keep-comments`. Other comments stay with what they
  belong to, except those that the OWL API generated. `--remove-comments` leaves
  out all comments, and so does `--fibo`.
- **`--fibo` changes some literals**, as rdf-toolkit does: white space at the ends
  goes, carriage returns become line feeds, and `en-us` becomes `en-US`.
- graphfmt reports each new note, and each literal that it changes.

### Installation

With uv, pip, pipx, npm, Homebrew or Cargo, or as a ZIP with a checksum, for Linux
and Windows on x64 and ARM64 and for macOS on Apple silicon. See
[Install](https://ekgf.org/graphfmt/install/).
