---
title: "Editors"
description: "How to format Turtle, TriG, N-Triples, N-Quads, RDF/XML and OWL files with graphfmt while you edit them, in VS Code, Neovim, Helix, Emacs and other editors that know language servers."
permalink: /editors/
nav_order: 12
grapharch:
  subject: urn:graphfmt:website:page:editors
---

# Editors

You write this and save it:

```turtle
@prefix ex: <http://example.com/shop#> .
ex:teapot ex:price 40; a ex:Product.
```

Your editor makes this of it:

```turtle
PREFIX ex: <http://example.com/shop#>

ex:teapot a ex:Product ;
    ex:price 40 ;
.
```

These are the same bytes that `graphfmt shop.ttl` writes, so a file that you formatted in
your editor passes `graphfmt --check` [in CI](automation.md). The editor also shows where a
file is not valid while you type.

For [VS Code](#vs-code) there is an extension, with graphfmt inside. Every other editor
starts `graphfmt lsp`, a *language server*. For those, [install graphfmt](install.md) first,
and see that `graphfmt --version` works in your terminal.

### RDF/XML files that are not in UTF-8

If the first line of an RDF/XML file names another encoding, such as `ISO-8859-1`,
graphfmt does not format it in your editor, and says why. It always writes UTF-8, but it cannot
see in which encoding your editor saves the file. If that stays ISO-8859-1, characters such
as "é" break. Run the command once, and open the file again:

```sh
graphfmt ontology.rdf
```

The file is in UTF-8 from then on, and your editor can format it.

A file in UTF-16 does not have to name its encoding. graphfmt does not format that in your
editor either, because the new first line names UTF-8. Save the file as UTF-8 first.

Errors show in every encoding, and [converting](convert.md) works too, because it makes a
new document.

## VS Code

The extension has graphfmt inside, so there is nothing else to install.

1. Download the file for your computer from the
   [latest release](https://github.com/EKGF/graphfmt/releases/latest):

   | System | CPU | File |
   | --- | --- | --- |
   | Windows | x64 | `graphfmt-vscode-win32-x64.vsix` |
   | Windows | ARM64 | `graphfmt-vscode-win32-arm64.vsix` |
   | macOS | Apple silicon | `graphfmt-vscode-darwin-arm64.vsix` |
   | Linux | x64 | `graphfmt-vscode-linux-x64.vsix` |
   | Linux | ARM64 | `graphfmt-vscode-linux-arm64.vsix` |

2. In VS Code, open the Command Palette, run *Extensions: Install from VSIX…*, and choose
   that file.
3. Open a graph file, and run *Format Document*.

VS Code does not update an extension that you installed from a file. For a new version, do
the same again.

The extension also [converts files](convert.md), with the command *graphfmt: Convert to…*.
[Its own page](https://github.com/EKGF/graphfmt/tree/main/editors/vscode#readme) tells how
to format when you save, and has the settings.

## Neovim

With Neovim 0.11 or later, add this to your `init.lua`:

```lua
vim.filetype.add({
  extension = {
    ttl = 'turtle', trig = 'trig', nt = 'ntriples', nq = 'nquads', n3 = 'n3',
    rdf = 'xml', owl = 'xml', ofn = 'ofn', owx = 'xml', omn = 'omn',
    owj = 'owl-json', owjl = 'owl-json',
  },
})

vim.lsp.config('graphfmt', {
  cmd = { 'graphfmt', 'lsp' },
  filetypes = {
    'turtle', 'trig', 'ntriples', 'nquads', 'n3', 'jsonld', 'xml', 'ofn', 'omn',
    'owl-json',
  },
  root_markers = { '.git' },
})
vim.lsp.enable('graphfmt')

-- Format when you save.
vim.api.nvim_create_autocmd('BufWritePre', {
  pattern = {
    '*.ttl', '*.trig', '*.nt', '*.nq', '*.n3', '*.jsonld', '*.rdf', '*.owl', '*.ofn',
    '*.owx', '*.omn', '*.owj', '*.owjl',
  },
  callback = function()
    vim.lsp.buf.format({ name = 'graphfmt' })
  end,
})
```

The first line is needed because Neovim does not know `.owl`, `.ofn`, `.owx`, `.omn`, `.owj` and `.owjl`, and takes some `.ttl` files
for something else.

## Helix

Add this to `languages.toml` in the configuration directory of Helix:

```toml
[language-server.graphfmt]
command = "graphfmt"
args = ["lsp"]

[[language]]
name = "turtle"
scope = "source.turtle"
file-types = ["ttl"]
comment-token = "#"
language-servers = ["graphfmt"]
auto-format = true

[[language]]
name = "rdf-xml"
language-id = "xml"
scope = "text.xml.rdf"
grammar = "xml"
file-types = ["rdf", "owl", "owx"]
block-comment-tokens = { start = "<!--", end = "-->" }
language-servers = ["graphfmt"]
auto-format = true

[[language]]
name = "owl-functional"
scope = "source.owl-functional"
file-types = ["ofn"]
comment-token = "#"
language-servers = ["graphfmt"]
auto-format = true

[[language]]
name = "owl-manchester"
scope = "source.owl-manchester"
file-types = ["omn"]
comment-token = "#"
language-servers = ["graphfmt"]
auto-format = true

[[language]]
name = "owl-json"
scope = "source.json.owl-json"
grammar = "json"
file-types = ["owj", "owjl"]
language-servers = ["graphfmt"]
auto-format = true
```

`auto-format` formats when you save. Without it, use `:format`.

## Emacs

Eglot comes with Emacs 29 and later. For Turtle you also need a package with a mode for
it, such as `ttl-mode`. We wrote this from the manual of Eglot, and have not run it yet:

```lisp
(add-to-list 'auto-mode-alist '("\\.\\(rdf\\|owl\\)\\'" . nxml-mode))

(with-eval-after-load 'eglot
  (add-to-list 'eglot-server-programs
               '(((ttl-mode :language-id "turtle") nxml-mode)
                 . ("graphfmt" "lsp"))))
```

Open a file, start the server with `M-x eglot`, and format with `M-x eglot-format-buffer`.

## Zed and JetBrains

We have not run these yet either.

- **Zed** needs an extension for each language server, and graphfmt has none. But it can
  format with a command. Install the extension *Turtle*, and add this to your settings:

  ```json
  {
    "languages": {
      "Turtle": {
        "formatter": {
          "external": {
            "command": "graphfmt",
            "arguments": ["--syntax", "turtle"]
          }
        },
        "format_on_save": "on"
      }
    }
  }
  ```

- **JetBrains** IDEs need the plugin
  [LSP4IJ](https://plugins.jetbrains.com/plugin/23257-lsp4ij). Add a new language server
  there with the command `graphfmt lsp`, and the file name patterns `*.ttl`, `*.rdf`,
  `*.owl`, `*.ofn`, `*.owx`, `*.omn`, `*.owj` and `*.owjl`.

## Other editors

Any editor with support for the Language Server Protocol will do. The command is
`graphfmt lsp`, without other arguments. It speaks on standard input and output.

## Convert in an editor

This is for people who write extensions for editors. The protocol has no request to convert
a document, so `graphfmt lsp` has two of its own. It has them if its capabilities have
`graphfmtConvert: true` under `experimental`.

| Request | Parameters | Answer |
| --- | --- | --- |
| `graphfmt/targets` | `uri`, `languageId` | A list of formats. Each has a `syntax`, a `name` to show, and `languages`: the identifiers that editors use, the best one first |
| `graphfmt/convert` | `uri`, `languageId`, `text`, the `syntax` to write, and `base` if it is needed | The new `text`, and `remarks` with a `type` and a `message`, as in `window/logMessage` |

- The document does not have to be open. graphfmt writes no file: show the new text to the
  user.
- The new text is in the canonical layout, also if the setting `layout` is `"fibo"`.
- If the document cannot be converted, the answer is an error that says why. The server does
  not show it. If the error has `needsBase: true` in its `data`, ask for the address of the
  document on the web, and send it as `base`.

## Settings

| Setting | Values | The same as |
| --- | --- | --- |
| `layout` | `"canonical"` (default), `"fibo"` | `--fibo` |
| `comments` | `"notes"` (default), `"keep"`, `"remove"` | `--keep-comments`, `--remove-comments` |
| `overridePrefixes` | `false` (default), `true` | `--override-prefixes` |
| `relativeIris` | `"auto"` (default), `"owl-api"`, `"w3c"` | [`--relative-iris`](owl-xml.md#relative-iris) |

Use the same choices as in CI. As with the command, `"fibo"` cannot be combined with the
others, and is only for RDF/XML.

An editor sends them as the section `graphfmt` of its settings. In Neovim, add this to
`vim.lsp.config`:

```lua
settings = { graphfmt = { comments = 'keep' } },
```

In Helix:

```toml
[language-server.graphfmt]
command = "graphfmt"
args = ["lsp"]
config = { comments = "keep" }
```

## Good to know

- **A remark above a subject becomes a note when you save**, as [with the
  command](comments.md). Finish the remark first, or set `comments` to `"keep"`.
- **A file that is not valid is not changed.** The editor shows why. The same goes for all
  else that the command refuses.
- **A comment that can look different from what it says** is marked while you type, because
  of an [invisible character](canonical-layout.md#invisible-characters) in it. With more than
  one, the first one is marked. There is no mark if your settings remove the comments.
- **Which files.** `.ttl` files are Turtle, `.trig` files are TriG, `.nt` files are
  N-Triples, `.nq` files are N-Quads, `.n3` files are Notation3, `.jsonld` files are JSON-LD,
  `.ofn` files are OWL functional syntax, `.owx` files are OWL/XML, `.omn` files are OWL Manchester syntax, `.owj` and `.owjl` files are OWL/JSON, and `.rdf` files are RDF/XML. For `.owl` files, [the content tells](usage.md#owl-files), as for the
  command. A document with another name, or without one, is
  formatted if your editor says that its language is `turtle`, `trig`, `ntriples`, `nquads`,
  `n3`, `jsonld`, `owl-functional`, `ofn`, `owl-xml`, `owx`, `owl-manchester`, `omn`, `owl-json`, `owj` or `owjl`. `.xml` and `.json` files are left alone, because most of them have no
  graph. Use the command for those that do. Web pages are never changed.
- **[`.namespaces` files](namespaces.md) count**, as they are on disk. A document that you
  never saved has none.
- **Notes and warnings** that the command prints are in the log of your editor, so that
  saving does not interrupt you.
- **Line ends.** graphfmt writes `LF`. Some other editors keep the `CRLF` of a file whatever a
  formatter says, and `graphfmt --check` then fails. Change the line ends once: in Neovim
  with `:set fileformat=unix`, in Helix with `:line-ending lf`.
- **Large documents.** All open documents together can have 64 MiB of text. Use the command
  for larger ones.
