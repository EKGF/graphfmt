# graphfmt

A formatter and converter for graph files. It works on any RDF: data, vocabularies,
SHACL shapes and ontologies. It writes one document for one graph, whatever the order
of the statements in the file, so that a small change is a small diff, whichever tool
saved it. Notation3 files, with their rules, get one layout too, but keep your order.
JSON-LD files keep their context and shape.
The package installs the `graphfmt` command.

```sh
uv tool install graphfmt
graphfmt data.ttl                      # rewrite the file in place
graphfmt --check data.ttl              # exit with code 1 if it would change
graphfmt shop.rdf --output shop.ttl    # RDF/XML to Turtle, or back
graphfmt shop.html --output shop.ttl   # the RDFa of a web page to Turtle
graphfmt --fibo ontology.rdf           # RDF/XML in the layout of FIBO
```

Or run it once in an isolated environment:

```sh
uvx graphfmt data.ttl
```

Or install in an activated Python virtual environment:

```sh
python -m pip install graphfmt
```

`--fibo` writes RDF/XML in the layout that the EDM Council's
[rdf-toolkit](https://github.com/edmcouncil/rdf-toolkit) 2.0 gives the Financial
Industry Business Ontology (FIBO). Without `--fibo`, graphfmt writes
Turtle, TriG and RDF/XML in its own canonical form.

The wheel contains the native executable, so it needs no Python dependencies
and downloads nothing when it runs. Wheels are built for Linux (glibc 2.28+) and
Windows on x86-64 and ARM64, and for macOS 11+ on Apple silicon.

See <https://ekgf.org/graphfmt/> for the documentation.
