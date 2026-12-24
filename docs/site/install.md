---
title: "Install"
description: "How to install graphfmt: from source today, and with uv, pip, pipx, Homebrew, Cargo or npm from the first release on."
permalink: /install/
nav_order: 2
grapharch:
  subject: urn:graphfmt:website:page:install
---

# Install

graphfmt is a command that you run in a terminal. **It has not been released
yet**, so today there is one way to install it: build it from source.

## Install from source

You need [Git](https://git-scm.com/downloads) and Rust.

1. Install Rust with the installer on [rustup.rs](https://rustup.rs). On Windows
   it also offers to install the Visual Studio build tools that Rust needs. If you
   have Rust already, run `rustup update`: graphfmt needs version 1.99.1 or newer.
2. Open a new terminal and run:

   ```sh
   cargo install --locked --git https://github.com/EKGF/graphfmt
   ```

This downloads and compiles graphfmt, which takes a few minutes. Run the same
command again to get the latest version.

## Check the installation

```sh
graphfmt --version
```

If your terminal cannot find the command, add Cargo's directory to your `PATH`:
`~/.cargo/bin`, or `%USERPROFILE%\.cargo\bin` on Windows. Then open a new terminal.

## Planned: ready-made packages

From the first release on, you will be able to install graphfmt without compiling
it, with [uv](https://docs.astral.sh/uv/), pip, pipx, Homebrew, Cargo or npm, or by
downloading a ZIP. There will be packages for Linux and Windows, on x86-64 and
ARM64, and for macOS on Apple silicon.

None of these packages exists yet. If you find a package with this name before
this page says that there is one, it is not ours.

## Uninstall

```sh
cargo uninstall graphfmt
```
