# Distribution

**Every merge that runs CI is released, on all channels.** This file says what a
release does, how to stop releases, and what was set up once.

## The release gate

The gate is the `publish` key in `Cargo.toml`. Only `publish = ["crates-io"]`
opens it, and it is open now. **To stop all releases, merge `publish = false`.**
With that, any other value or no such line the gate is closed, and then:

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

Pull requests build all of this. On each of the five platforms, CI installs the
wheel, the ZIP and the npm packages, formats a file with each and compares
every byte of the result. It also installs the Homebrew formula, compiles the
packaged crate, and runs the pre-commit hook.

Run the quick checks locally with:

```sh
python3 -m unittest discover -s packaging/tests -v
node --test npm/tests/launcher.test.cjs
```

## What a release does

Every push to `main` that passes CI becomes the next patch release. A push that
changes only documentation does not run CI, and so is not released. The [shared EKGF workflow](https://github.com/EKGF/.github/blob/main/.github/workflows/release.yml)
raises the version in `Cargo.toml` and `Cargo.lock`, dates the "Unreleased"
section of `CHANGELOG.md`, tags the commit and starts `ci.yml` on the tag.
That run publishes:

- the ZIPs, their checksums and the Homebrew formula to GitHub Releases;
- the wheels and the source distribution to PyPI;
- six packages to npm, `@ekgf/graphfmt` last;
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

- [ ] **6. The trusted publisher on crates.io.** In the settings of the crate,
  under *Trusted Publishing*: GitHub, owner `EKGF`, repository `graphfmt`,
  workflow `ci.yml`, environment `crates-io`. **Confirm this before the first
  release**: without it, crates.io is the one channel that fails.

- [ ] **7. Homebrew.** The line `graphfmt` in `tools.txt` of
  [EKGF/homebrew-tap](https://github.com/EKGF/homebrew-tap), and a row in the
  table of its README. The tap skips a tool that has no release.

- [x] **8. The gate**, opened with `publish = ["crates-io"]` in `Cargo.toml`.

- [ ] **9. A check of the first release**, 0.0.1: the run of `ci.yml` on the tag
  `v0.0.1` is green, and these work on a computer without a checkout:

  ```sh
  uvx graphfmt@0.0.1 --version
  npx --yes @ekgf/graphfmt@0.0.1 --version
  cargo binstall graphfmt --version 0.0.1
  brew install ekgf/tap/graphfmt
  ```
