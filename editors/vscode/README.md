# graphfmt for VS Code

Before:

```turtle
@prefix schema: <http://schema.org/> .
@prefix ex: <http://example.com/shop#> .
ex:teapot schema:price 40 ; a schema:Product ; schema:name "Teapot"@en .
```

After _Format Document_:

```turtle
PREFIX ex: <http://example.com/shop#>
PREFIX schema: <http://schema.org/>

ex:teapot a schema:Product ;
    schema:name "Teapot"@en ;
    schema:price 40 ;
.
```

The same graph always gives the same file. So a small change in a graph is a small change in the
file, and is easy to review. Only [Notation3](https://ekgf.org/graphfmt/notation3/) files keep the
order that you wrote, and [JSON-LD](https://ekgf.org/graphfmt/json-ld/) files keep their shape.

graphfmt is a formatter and converter for graph files: data, vocabularies, SHACL shapes and
ontologies. It reads and writes Turtle (`.ttl`), TriG (`.trig`), N-Triples (`.nt`), N-Quads
(`.nq`) and RDF/XML (`.rdf`, `.owl`), formats ontologies in OWL functional syntax (`.ofn`, `.owl`), OWL/XML (`.owx`, `.owl`),
OWL Manchester syntax (`.omn`, `.owl`) and OWL/JSON (`.owj`, `.owjl`),
JSON-LD (`.jsonld`) and Notation3 (`.n3`) with its rules, reads the RDFa of web pages, and marks
errors in the syntax while you type.
There is nothing else to install.

## Use it

Open a file and run **Format Document** from the Command Palette, or press `Shift+Alt+F`
(`Shift+Option+F` on a Mac, `Ctrl+Shift+I` on Linux).

> **Remarks become part of your graph.** A comment above a subject becomes a
> `skos:editorialNote` of that subject, and is published with your graph. To keep comments as they
> are, set `graphfmt.comments` to `keep`. [More about comments](https://ekgf.org/graphfmt/comments/)

In Notation3 files and in the OWL syntaxes that have comments, all comments stay comments.
More about [Notation3](https://ekgf.org/graphfmt/notation3/),
[OWL functional syntax](https://ekgf.org/graphfmt/owl-functional/),
[OWL/XML](https://ekgf.org/graphfmt/owl-xml/),
[OWL Manchester syntax](https://ekgf.org/graphfmt/owl-manchester/) and
[OWL/JSON](https://ekgf.org/graphfmt/owl-json/)

## Convert to another format

Run **graphfmt: Convert to…** from the Command Palette, or from the menu of a file in the Explorer,
and pick a format. The result opens as a new document. It is not saved until you save it, and your
file stays as it is.

This works for Turtle, TriG, N-Triples, N-Quads, RDF/XML, JSON-LD and web pages with RDFa.
If something in your file cannot be written in the other format, graphfmt says what, and makes no
document. JSON-LD has no comments: graphfmt tells you how many it left out.

## Format when you save

graphfmt does not switch this on for you. For Turtle, add these lines to your `settings.json`:

```json
"[turtle]": {
  "editor.formatOnSave": true, "editor.defaultFormatter": "EKGF.graphfmt"
}
```

For the other formats, add the same lines for `"[trig]"`, `"[ntriples]"`, `"[nquads]"`, `"[n3]"`,
`"[jsonld]"`, `"[owl-functional]"`, `"[owl-manchester]"` or `"[owl-json]"`. For RDF/XML, add them for `"[xml]"`, the language that VS Code gives to `.rdf`,
`.owl` and `.owx` files, also when an `.owl` file is in OWL functional or Manchester syntax. graphfmt never touches other XML files.
If you have another formatter for those, leave out `editor.defaultFormatter`; VS Code then asks
which one to use.

The lines for `"[jsonld]"` change nothing for `package.json` and your other JSON files.

## JSON-LD is a language of its own

VS Code itself takes `.jsonld` files for JSON. With this extension their language is JSON-LD. They
keep the colours of JSON, and you can still fold them. graphfmt marks errors in the syntax, and a
name that is twice in one object. But what VS Code does only for JSON is gone for these files: the
outline, the checks with a JSON schema, and your settings for `"[json]"`.

If the status bar shows another language than JSON-LD for these files, another extension or a
setting of yours chose it. Add this line to your `settings.json`:

```json
"files.associations": { "*.jsonld": "jsonld" }
```

## Settings

| Setting                     | Values                    |                                                                                                                                                        |
| --------------------------- | ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `graphfmt.layout`           | `canonical`, `fibo`       | [The canonical layout](https://ekgf.org/graphfmt/canonical-layout/), or for RDF/XML files [the layout of FIBO](https://ekgf.org/graphfmt/fibo-layout/) |
| `graphfmt.comments`         | `notes`, `keep`, `remove` | [What happens to comments](https://ekgf.org/graphfmt/comments/)                                                                                        |
| `graphfmt.overridePrefixes` | `false`, `true`           | Use the prefixes of the [`.namespaces` files](https://ekgf.org/graphfmt/namespaces/) also where a file declares others                                 |
| `graphfmt.relativeIris`     | `auto`, `owl-api`, `w3c`  | How to read [relative IRIs in OWL/XML](https://ekgf.org/graphfmt/owl-xml/#relative-iris)                                                               |
| `graphfmt.path`             | empty                     | The full path of your own graphfmt, in place of the one in this extension                                                                              |

`fibo` works only for RDF/XML, and only with the defaults of the other settings, except
`graphfmt.path`.

The version of the extension is the version of the graphfmt in it. If your team also checks files
[in CI or with pre-commit](https://ekgf.org/graphfmt/automation/), use the same version there.

## Good to know

- **Other extensions.** graphfmt works beside the extensions that colour Turtle or complete terms.
  It has no colours of its own; JSON-LD and OWL/JSON have those of JSON.
- **Line ends.** graphfmt ends lines with LF on every system, so the extension changes a file with
  CRLF. If Git brings CRLF back on Windows (`core.autocrlf`), add
  `*.ttl text eol=lf` to your `.gitattributes`, and the same for `*.n3`, `*.ofn`, `*.owx`, `*.omn`, `*.owj`, `*.owjl`, `*.rdf` and `*.owl`.
- **Byte order mark.** `graphfmt --check` refuses a file that starts with one. VS Code writes it back
  at every save, and an extension cannot stop that. If the status bar says _UTF-8 with BOM_, click
  it and choose _Save with Encoding_, then _UTF-8_. Once is enough.
- **Restricted Mode.** Formatting works there too. A workspace can never choose the program that
  graphfmt runs.
- **Privacy.** The extension uses no network and collects nothing.
- **Systems.** Windows and Linux (glibc 2.28 or newer) on x64 and ARM64, and macOS on Apple
  silicon. There is no package for other systems.

If something goes wrong, open _Output_ and choose _graphfmt_. Then
[tell us](https://github.com/EKGF/graphfmt/issues).
