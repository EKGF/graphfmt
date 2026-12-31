# Distribution

**Nothing is released at the moment: the release gate is closed.** This file says
how to open it, what a release does, and what was set up once.

## The release gate

The gate is the `publish` key in `Cargo.toml`. Only `publish = ["crates-io"]`
opens it: **from then on, every merge that runs CI is released, on all channels.**
It is closed now, with `publish = false`. Any other value or no such line closes
it too, and then:

- `.github/workflows/release.yml` skips its `release` job, so a merge creates
  no version commit, no tag and no release;
- `.github/workflows/ci.yml` skips `publish-pypi`, `github-release`,
  `publish-npm` and `publish-crates`, also for a `v*` tag that someone pushes
  by hand;
- `packaging/publish_npm.py` refuses to run;
- Cargo itself refuses `cargo publish`.

`packaging/tests/test_release_gate.py` fails if a job that can write to the
repository or publish does not need the gate. The workflows use trusted
publishing: the repository has no registry token.

## What is built

One wheel is built for each platform, on a runner of that platform:

| Target | npm package |
| --- | --- |
| `x86_64-unknown-linux-gnu` | `@ekgf/graphfmt-linux-x64` |
| `aarch64-unknown-linux-gnu` | `@ekgf/graphfmt-linux-arm64` |
| `aarch64-apple-darwin` | `@ekgf/graphfmt-darwin-arm64` |
| `x86_64-pc-windows-msvc` | `@ekgf/graphfmt-win32-x64` |
| `aarch64-pc-windows-msvc` | `@ekgf/graphfmt-win32-arm64` |

`packaging/native_packages.py` puts the executable of the wheel, unchanged, in
a ZIP with a SHA-256 checksum beside it, and in an npm package. The npm package
`@ekgf/graphfmt` starts the one for the user's platform. Versions come from
`Cargo.toml`, so a release needs no edit of an npm manifest.
`cargo binstall` downloads the same ZIPs. It fails if one is missing, and does
not compile instead.

`packaging/vscode_packages.py` puts the same executable in the extension for VS
Code (`editors/vscode`), one `.vsix` file for each platform. The extension has the
version of graphfmt.

`packaging/third_party_licenses.py` writes `THIRD-PARTY-LICENSES.txt`, with the
licences of every library that `Cargo.lock` puts in the executable on one of these
platforms, and of the standard library of Rust. It takes the texts from the crates
and the Rust toolchain. The file is in the wheels, the ZIPs, the npm packages with
an executable, the Homebrew installation and the extension for VS Code. CI fails if
a library has a licence that is not in the list `ALLOWED` of that script, or if the
text is missing. **A new licence in that list is a decision of the owner.** Whoever
compiles graphfmt from the source does not get the file.

`.cargo/config.toml` has the compiler flags for Windows. The executable for ARM64
needs a processor with the AES instructions. We know of none without them on
Microsoft's lists for Windows 11.

Pull requests build all of this. On each of the five platforms, CI installs the
wheel, the ZIP and the npm packages, formats a file with each and compares every
byte of the result. With the wheel it also formats a file that is large enough
to be sorted on disk (`packaging/smoke_sort.py`). On macOS and both Linux
platforms, the same machine also installs the ZIP with Homebrew, from the
formula of a release (`packaging/homebrew_smoke.py`). CI also compiles the
packaged crate, runs the pre-commit hook, and formats files in VS Code with the
extension for Linux.

GitHub has few macOS machines. A pull request asks for them only after the Linux
tests have passed, in the jobs `test-macos` and `wheel-macos`, and does not package
the extension for macOS. On `main` and for a release, macOS is in the jobs `test`
and `wheels`, which the publishing jobs need.

Run the quick checks locally with:

```sh
python3 packaging/third_party_licenses.py   # the tests need this file
python3 -m unittest discover -s packaging/tests -v
node --test npm/tests/launcher.test.cjs
```

## What a release does

While the gate is open, every push to `main` that passes CI becomes the next patch release. A push that
changes only documentation does not run CI, and so is not released. The [shared EKGF workflow](https://github.com/EKGF/.github/blob/main/.github/workflows/release.yml)
raises the version in `Cargo.toml` and `Cargo.lock`, dates the "Unreleased"
section of `CHANGELOG.md`, tags the commit and starts `ci.yml` on the tag.
That run publishes:

- the ZIPs, their checksums and the Homebrew formula to GitHub Releases;
- the wheels and the source distribution to PyPI;
- six packages to npm, `@ekgf/graphfmt` last;
- the `.vsix` files to GitHub Releases, and to the Visual Studio Marketplace and
  Open VSX once [they are set up](#publishing-the-vs-code-extension);
- the crate to crates.io.

The Homebrew tap copies the formula from the latest GitHub release. Its workflow
is scheduled for every hour, but GitHub often starts it hours later. To update
the tap at once, run:

```sh
gh workflow run sync.yml --repo EKGF/homebrew-tap
```

A release is made only if its commit is still the latest one on `main` when CI has
passed. Otherwise it is skipped, and the next push that runs CI releases all
changes together. **So do not merge anything while a release is on its way**, not
even documentation: that does not run CI, and then nothing is released until the
next change to the code.

### If one channel fails

Correct its settings and use *Re-run failed jobs* on the run of `ci.yml` for the
tag. PyPI skips files that it has already. npm and crates.io refuse a version
that they have already, so a job that published a part of it does not succeed
again: merge the next change, which publishes the next version everywhere.

GitHub cancels a job that waits too long for a macOS runner. *Re-run failed jobs*
is the answer to that too, on `main` as well as on the tag.

## What was set up once

npm and crates.io accept a trusted publisher only for a package that exists.
That is why both have a version 0.0.0, published by hand. The first automatic
release is 0.0.1. Nobody has to remove 0.0.0: the newest version is the one that
people get.

- [x] **1. The decision** to release graphfmt under this name.

- [x] **2. GitHub environments** `pypi`, `npm` and `crates-io`, which allow
  deployments only from the branch `main` and from tags `v*`. Add required
  reviewers to an environment if a person has to approve each publication.

- [x] **3. PyPI.** A pending publisher for GitHub: project `graphfmt`, owner
  `EKGF`, repository `graphfmt`, workflow `ci.yml`, environment `pypi`. The first
  release creates the project. Until then the name is not reserved.

- [x] **4. npm.** Version 0.0.0 of the six packages, and for each of them a
  trusted publisher: repository `EKGF/graphfmt`, workflow `ci.yml`, environment
  `npm`, with *npm publish* as an allowed action.

- [x] **5. crates.io.** Version 0.0.0, with a normal `cargo publish` from the
  owner's account, as for the other crates.

- [x] **6. The trusted publisher on crates.io.** In the settings of the crate,
  under *Trusted Publishing*: GitHub, owner `EKGF`, repository `graphfmt`,
  workflow `ci.yml`, environment `crates-io`. **Confirm this before the first
  release**: without it, crates.io is the one channel that fails.

- [x] **7. Homebrew.** The tool `graphfmt` in `.github/workflows/sync.yml` of
  [EKGF/homebrew-tap](https://github.com/EKGF/homebrew-tap), and a row in the
  table of its README. The tap skips a tool that has no release.

- [x] **8. The gate**, opened for 0.0.1 and 0.0.2, and closed again after that.

- [x] **9. A check of the first release**, 0.0.1: the run of `ci.yml` on the tag
  `v0.0.1` is green, and these work on a computer without a checkout:

  ```sh
  uvx graphfmt@0.0.1 --version
  npx --yes @ekgf/graphfmt@0.0.1 --version
  cargo binstall graphfmt --version 0.0.1
  brew install ekgf/tap/graphfmt
  ```

## Publishing the VS Code extension

Until these steps are done, the two jobs that publish the extension are skipped,
and people can install the `.vsix` files of a GitHub release by hand. No step
needs a secret in the repository. **Every step is needed only once.** The two
registries do not depend on each other. If a job fails later, no other channel
is affected.

First, for both, as an administrator of the repository:

```sh
printf '%s' '{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}' |
  gh api -X PUT repos/EKGF/graphfmt/environments/vscode --input -
gh api repos/EKGF/graphfmt/environments/vscode/deployment-branch-policies -f name='v*' -f type=tag
```

### Visual Studio Marketplace

1. Sign in with a Microsoft account on
   [Manage Publishers](https://marketplace.visualstudio.com/manage) and choose
   *Create publisher*. ID: `EKGF`, name: `Enterprise Knowledge Graph Forum`. The
   ID can never be changed. If it is taken, choose another one, and change
   `publisher` in `editors/vscode/package.json`.
2. On the page of the publisher, choose *Trusted Publishing*, then *Create*:

   | Field | Value |
   | --- | --- |
   | Policy name | `graphfmt releases` |
   | Repository owner | `EKGF` |
   | Repository | `graphfmt` |
   | Workflow | `ci.yml` |
   | Environment | `vscode` |

3. Switch the job on. The next release publishes the extension:

   ```sh
   gh variable set VS_MARKETPLACE --body true --repo EKGF/graphfmt
   ```

This needs no Azure DevOps organization and no personal access token.
[Microsoft's instructions](https://code.visualstudio.com/api/working-with-extensions/publishing-extension#publish-with-github-actions-and-trusted-publishing).

### Open VSX

VSCodium, Cursor, Eclipse Theia and other editors install extensions from
[Open VSX](https://open-vsx.org). It accepts a trusted publisher only for an
extension that exists, so the first version is published by hand.

1. Create an [Eclipse account](https://accounts.eclipse.org/user/register), and
   fill in your GitHub user name there.
2. Log in on [open-vsx.org](https://open-vsx.org) with GitHub. Under
   [Settings → Profile](https://open-vsx.org/user-settings/profile), choose *Log
   in with Eclipse*, then *Show Publisher Agreement*, and accept it.
3. Under [Access Tokens](https://open-vsx.org/user-settings/tokens), generate a
   token. In a new folder, publish the packages of the latest release. `EKGF`
   has to be in capitals:

   ```sh
   gh release download --repo EKGF/graphfmt --pattern '*.vsix'
   read -rs OVSX_PAT && export OVSX_PAT   # paste the token, then press Enter
   pnpm dlx ovsx create-namespace EKGF
   pnpm dlx ovsx publish --packagePath *.vsix
   unset OVSX_PAT
   ```

   Delete the token on the same page.
4. [Claim the namespace](https://github.com/EclipseFdn/open-vsx.org/issues/new/choose)
   `EKGF`, in a public issue, and wait until it is granted. Only an owner can do
   the next step.
5. Under [Trusted Publishers](https://open-vsx.org/user-settings/trusted-publishers),
   choose the namespace and the extension, then GitHub Actions: `EKGF`, `graphfmt`,
   `ci.yml`, environment `vscode`.
6. Switch the job on:

   ```sh
   gh variable set OPEN_VSX --body true --repo EKGF/graphfmt
   ```

[The instructions of Open VSX](https://github.com/eclipse-openvsx/openvsx/wiki/Publishing-Extensions),
and those for [trusted publishing](https://github.com/eclipse-openvsx/openvsx/wiki/Trusted-Publishing).
