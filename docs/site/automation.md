---
title: "CI and pre-commit"
description: "How to format RDF files automatically when you commit, and check them in each pull request."
permalink: /automation/
nav_order: 10
grapharch:
  subject: urn:graphfmt:website:page:automation
---

# CI and pre-commit

```sh
git ls-files -z '*.ttl' '*.rdf' | xargs -0 graphfmt --check
```

This lists the files in a repository that are not formatted, and fails if there are any.
Formatting helps most when nobody has to remember it. Two places can do it for you:

- a **commit hook** formats the files on your computer each time you commit;
- a **CI check** makes sure that each pull request is formatted, also when someone
  has no hook.

## Before you start

Look for remarks in comments that are not meant for others: graphfmt [makes them part of
the graph](comments.md). Then format all files once, in a commit with no other changes. Its diff is large; the
ones after it are small.

```sh
git ls-files -z '*.ttl' '*.rdf' | xargs -0 graphfmt
git commit --all --message "Format the RDF files"
```

For RDF/XML in [the FIBO layout](fibo-layout.md), use `graphfmt --fibo` and only the
`.rdf` files.

If graphfmt reports an error for a file, solve that first. See
[comments](canonical-layout.md#comments) for Turtle, and
[what `--fibo` refuses](fibo-layout.md#what-is-refused).

To keep that commit out of `git blame`, add its number to a file named
`.git-blame-ignore-revs`. GitHub uses that file by itself.

## With pre-commit

[pre-commit](https://pre-commit.com) runs checks each time you commit. Install it. For
RDF/XML files in the FIBO layout, add this to a file named `.pre-commit-config.yaml` at the top of your repository:

```yaml
repos:
  - repo: https://github.com/EKGF/graphfmt
    rev: <commit>
    hooks:
      - id: graphfmt-fibo
```

In place of `<commit>`, put the full number of the
[latest commit of graphfmt](https://github.com/EKGF/graphfmt/commits/main/).

Then run this once in each clone:

```sh
pre-commit install
```

When you commit a file that is not formatted, the hook formats it and stops the
commit. Look at the change, add the file again, and commit again.

The hook formats files that end in `.rdf` or `.owl`. If your `.owl` files are not
RDF/XML, add `files: \.rdf$` below the `id`.

The first time, pre-commit compiles graphfmt. That needs [Rust](install.md) and takes a
few minutes. If you have installed graphfmt already, this uses it instead, and compiles
nothing:

```yaml
repos:
  - repo: local
    hooks:
      - id: graphfmt
        name: graphfmt --fibo
        entry: graphfmt --fibo
        language: system
        files: \.(rdf|owl)$
```

For [the canonical layout](canonical-layout.md), use this second form, with
`entry: graphfmt` and `files: \.(ttl|rdf)$`.

## With a Git hook of your own

Without pre-commit, save this as `.git/hooks/pre-commit`, and make it executable with
`chmod +x .git/hooks/pre-commit`. It refuses a commit with files that are not
formatted:

```sh
#!/bin/sh
git diff --cached --name-only --diff-filter=ACMR -z -- '*.rdf' |
  xargs -0 sh -c '[ "$#" -eq 0 ] || exec graphfmt --fibo --check "$@"' sh || {
  echo "Format these files with graphfmt --fibo, and add them again." >&2
  exit 1
}
```

It checks the files as they are on disk, which can differ from what you added.

## In GitHub Actions

Save this as `.github/workflows/graphfmt.yml`. It checks Turtle and RDF/XML files:

```yaml
name: RDF format
on:
  pull_request:
jobs:
  graphfmt:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v7
      - run: rustup update stable
      - run: cargo +stable install --locked --git https://github.com/EKGF/graphfmt
      - run: git ls-files -z '*.ttl' '*.rdf' | xargs -0 graphfmt --check
```

For RDF/XML in the FIBO layout, end with
`git ls-files -z '*.rdf' | xargs -0 graphfmt --fibo --check` instead.

The check fails if a file is not formatted, and its log lists those files. Until
graphfmt is released, the workflow compiles it, which takes a few minutes. Add
`--rev` and a commit number to the `cargo install` line to always use the same
version.

Other CI systems work the same way: install graphfmt, and run it with `--check`. It
ends with [exit code](exit-codes.md) 1 if a file would change.
