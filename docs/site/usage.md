---
title: "Usage"
description: "How to format RDF/XML files with graphfmt, check them without changing them, and use standard input and output."
permalink: /usage/
nav_order: 4
grapharch:
  subject: urn:graphfmt:website:page:usage
---

# Usage

## Format files

```sh
graphfmt --fibo ontology.rdf
```

graphfmt rewrites the file in place. You can name several files, and use the
wildcards of your shell:

```sh
graphfmt --fibo *.rdf
```

If all goes well, it prints nothing. A file that is formatted already is not
touched, so its modification time stays the same.

`--fibo` selects [the FIBO layout](fibo-layout.md). It is the one layout there is
now, and you have to name it: without `--fibo`, graphfmt stops with an error. The
default layout without an option is [planned](canonical-layout.md).

graphfmt reads RDF/XML, whatever the extension of the file. Files that end in
`.owl` are often RDF/XML, but not always; if one is in another format, graphfmt
says that it is not valid RDF/XML and leaves it alone.

### All files in a directory

graphfmt takes files, not directories. In a Git repository, format all RDF/XML
files with:

```sh
git ls-files -z '*.rdf' | xargs -0 graphfmt --fibo
```

## Check files without changing them

```sh
graphfmt --fibo --check *.rdf
```

This writes nothing. It lists the files that would change, one on each line, and
ends with [exit code](exit-codes.md) 1 if there are any. Use it
[in CI](automation.md).

## Standard input and output

Without files, or with `-`, graphfmt reads from standard input and writes the
result to standard output:

```sh
graphfmt --fibo < in.rdf > out.rdf
```

Do not send the output to the file that you read from: your shell empties it
before graphfmt starts. Use `graphfmt --fibo ontology.rdf` for that.

## What it prints

| Where | What |
| --- | --- |
| Standard output | The files that would change, with `--check`; or the document, when it reads standard input |
| Standard error | [Changes to literals](fibo-layout.md#three-changes-to-literals), and errors |

An error starts with the name of the file, and with the line and column if there
is one:

```text
ontology.rdf:2:3: error: invalid RDF/XML: expected a namespace-qualified name
```

## If something goes wrong

A file is replaced only when its new content is complete. After an error, the file
is as it was. graphfmt goes on with the other files, and reports each file that
failed.

## Large files

Files do not have to fit in memory. graphfmt sorts the statements in up to 256 MiB
of memory, and on disk beyond that, in the directory for temporary files. One
subject, with everything nested in it, has to fit in 64 MiB.

## Options

| Option | Meaning |
| --- | --- |
| `--fibo` | Write the RDF/XML layout that rdf-toolkit 2.0 writes for FIBO |
| `--check` | Write nothing; list the files that would change, and exit with code 1 if there are any |
| `-h`, `--help` | Print help |
| `-V`, `--version` | Print the version |
