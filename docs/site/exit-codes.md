---
title: "Exit codes"
description: "The exit codes of graphfmt, what each one means and what to do about it."
permalink: /exit-codes/
nav_order: 13
grapharch:
  subject: urn:graphfmt:website:page:exit-codes
---

# Exit codes

```sh
graphfmt --check shop.ttl || echo "please run graphfmt"
```

When a command ends, it gives its caller a number: the *exit code*. Scripts and CI
use it to decide what to do next. 0 means that all is well.

| Code | Meaning | What you can do |
| --- | --- | --- |
| 0 | Every file was formatted, or was formatted already | Nothing |
| 1 | `--check` found files that would change (a `.namespaces` file too, and also if only a comment would [become a note](comments.md)), or namespaces that are [almost the same](namespaces.md#namespaces-that-are-almost-the-same) | Run the same command without `--check`, and read the warnings |
| 2 | The command line is not valid | Read the message; `graphfmt --help` lists the options |
| 3 | A file is not valid. It can be a `.namespaces` file | Go to the line and column in the message |
| 4 | The graph cannot be written in this layout, or something would be lost | See [comments](canonical-layout.md#comments), [RDF/XML](canonical-layout.md#what-rdfxml-has-no-meaning-for), [Notation3](notation3.md#nothing-is-lost), [JSON-LD](json-ld.md#what-is-not-converted), [OWL functional syntax](owl-functional.md#what-is-refused), [OWL/XML](owl-xml.md#what-is-refused), [OWL Manchester syntax](owl-manchester.md#what-is-refused), [OWL/JSON](owl-json.md#what-is-refused), [what `--fibo` refuses](fibo-layout.md#what-is-refused) and [Namespaces](namespaces.md) |
| 5 | A file could not be read or written | Check that the file exists, and that you may change it |
| 6 | A limit on memory or nesting was reached | See [large files](usage.md#large-files) |

## Several files

graphfmt processes all files, even if one fails. The exit code is that of the first
failure. It is 1 only if nothing failed.

With `xargs`, as on the [CI page](automation.md), any code from 1 to 125 becomes 123
on Linux, and 1 on macOS. It still means that something needs your attention, and
the messages say what.

`graphfmt lsp`, which [an editor](editors.md) starts, ends with 0 after the editor told it
to stop, with 1 if the editor just went away, and with 5 if they do not understand each
other.
