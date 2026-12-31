---
title: "Install"
description: "Install graphfmt with uv, pip, pipx, npm, Homebrew or Cargo, download the executable, or install the extension for VS Code."
permalink: /install/
nav_order: 2
grapharch:
  subject: urn:graphfmt:website:page:install
---

# Install

```sh
uv tool install graphfmt
graphfmt shop.ttl
```

This installs graphfmt with [uv](https://docs.astral.sh/uv/getting-started/installation/)
and formats a file. Any other way on this page gives you the same command.

## Install with uv

To run graphfmt once, without installing it:

```sh
uvx graphfmt shop.ttl
```

To install it, and to upgrade it later:

```sh
uv tool install graphfmt
uv tool upgrade graphfmt
```

If your terminal cannot find the command, run `uv tool update-shell` and open a new
terminal.

## Install with pip

In an activated Python virtual environment:

```sh
python -m pip install graphfmt
```

Upgrade with `python -m pip install --upgrade graphfmt`.

## Install with pipx

```sh
pipx install graphfmt
```

Upgrade with `pipx upgrade graphfmt`.

## Install with npm

To run graphfmt once, without installing it:

```sh
npx @ekgf/graphfmt shop.ttl
```

To add it to a Node.js project:

```sh
npm install --save-dev @ekgf/graphfmt
npx graphfmt shop.ttl
```

For a global installation, use `npm install --global @ekgf/graphfmt`. The package needs
Node.js 20 or newer. Keep optional dependencies enabled: one of them has the executable
for your system.

## Install with Homebrew

On macOS (Apple silicon) or Linux:

```sh
brew install ekgf/tap/graphfmt
```

Upgrade with `brew upgrade graphfmt`. A new version reaches Homebrew some hours after the
other channels.

## Download the executable

1. Download the ZIP for your system from
   [GitHub Releases](https://github.com/EKGF/graphfmt/releases/latest). The
   [table below](#supported-platforms) has the names.
2. Compare its SHA-256 checksum with the `.sha256` file beside it.
3. Extract it, and put `graphfmt` (`graphfmt.exe` on Windows) in a directory on your
   `PATH`.

## Install with Cargo

With [cargo-binstall](https://github.com/cargo-bins/cargo-binstall), download the
executable:

```sh
cargo binstall graphfmt
```

Or compile it, which needs [Rust](https://rustup.rs) 1.99.1 or newer and takes a few
minutes:

```sh
cargo install graphfmt --locked
```

On Windows for ARM64, set the environment variable `RUSTFLAGS` to
`-C target-feature=+aes,+crt-static` first, as for the executables above. Without it,
large files take more time.

## Install in VS Code

The extension has graphfmt inside. [Download it and install it from the
file](editors.md#vs-code). It does not add the `graphfmt` command to your terminal.

## Supported platforms

| System | CPU | ZIP | Requirement |
| --- | --- | --- | --- |
| Linux | x64 | `graphfmt-x86_64-unknown-linux-gnu.zip` | glibc 2.28 or newer |
| Linux | ARM64 | `graphfmt-aarch64-unknown-linux-gnu.zip` | glibc 2.28 or newer |
| macOS | Apple silicon | `graphfmt-aarch64-apple-darwin.zip` | macOS 11 or newer |
| Windows | x64 | `graphfmt-x86_64-pc-windows-msvc.zip` | |
| Windows | ARM64 | `graphfmt-aarch64-pc-windows-msvc.zip` | a processor with the AES instructions |

The packages for Python, npm and cargo-binstall support the same systems. The Python
package needs Python 3.10 or newer. On another system, such as a Mac with an Intel
processor or Alpine Linux, compile graphfmt with `cargo install`.

## Check the installation

```sh
graphfmt --version
```

## Use the same version everywhere

A new version can format a file differently. If you work together, let everyone and your
[CI](automation.md) use the same version:

| With | Command |
| --- | --- |
| uv | `uvx graphfmt@0.0.3 --check shop.ttl` |
| pip | `python -m pip install graphfmt==0.0.3` |
| pipx | `pipx install graphfmt==0.0.3` |
| npm | `npm install --save-dev --save-exact @ekgf/graphfmt@0.0.3` |
| cargo-binstall | `cargo binstall graphfmt --version 0.0.3` |
| Cargo | `cargo install graphfmt --version 0.0.3 --locked` |

Next: [Usage](usage.md).
