# graphfmt

A formatter and converter for graph files: RDF data, vocabularies, SHACL shapes and
ontologies. It writes one document for one graph, so that a small change is a small diff.

It formats Turtle, TriG, N-Triples, N-Quads and RDF/XML, and ontologies in OWL functional
syntax, OWL/XML, OWL Manchester syntax and OWL/JSON. Notation3 files, with their rules,
get one layout too, but keep your order. JSON-LD files keep their context and shape. It
converts Turtle, TriG, N-Triples, N-Quads, RDF/XML and JSON-LD to each other, and reads
the RDFa of web pages.

```sh
npm install --save-dev @ekgf/graphfmt
npx graphfmt data.ttl                     # rewrite the file in place
npx graphfmt --check data.ttl             # exit with code 1 if it would change
npx graphfmt shop.rdf --output shop.ttl   # RDF/XML to Turtle, or back
npx graphfmt shop.html --output shop.ttl  # the RDFa of a web page to Turtle
npx graphfmt shop.omn                     # OWL Manchester syntax
npx graphfmt --fibo ontology.rdf          # RDF/XML in the layout of FIBO
```

Or run it once with `npx @ekgf/graphfmt data.ttl`.

`--fibo` writes RDF/XML in the layout that the EDM Council's
[rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) 2.0 gives the Financial
Industry Business Ontology (FIBO). Without `--fibo`, graphfmt uses its
own canonical form.

The package requires Node.js 20 or newer. Keep optional dependencies enabled:
they provide the native executable for your operating system, in exactly the
same version. No install script downloads an executable or compiles one.

Supported platforms: Linux with glibc 2.28+ and Windows on x64 and ARM64,
and macOS 11+ on Apple silicon. On other platforms, or when the native package
is missing or has another version, the command stops with an error.

See <https://ekgf.org/graphfmt/> for the documentation.
