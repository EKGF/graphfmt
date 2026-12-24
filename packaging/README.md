# Distribution

**Nothing has been released yet, and nothing can be until the owner opens the
release gate.** This file says what a release does, what keeps it from
happening, and what has to be done once before the first one.

## The release gate

The gate is the `publish` key in `Cargo.toml`. Only `publish = ["crates-io"]`
opens it. With `publish = false`, any other value or no such line it is closed,
and then:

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

Once the gate is open, every push to `main` that passes CI becomes the next
patch release. A push that changes only documentation does not run CI, and so
is not released. The [shared EKGF workflow](https://github.com/EKGF/.github/blob/main/.github/workflows/release.yml)
raises the version in `Cargo.toml` and `Cargo.lock`, dates the "Unreleased"
section of `CHANGELOG.md`, tags the commit and starts `ci.yml` on the tag.
That run publishes:

- the ZIPs, their checksums and the Homebrew formula to GitHub Releases;
- the wheels and the source distribution to PyPI;
- six packages to npm, `@ekgf/graphfmt` last;
- the crate to crates.io.

## Before the first release

Do these steps once, in this order. Steps 3 to 5 need an owner of EKGF's PyPI,
npm and crates.io accounts. Steps 4 and 5 publish version 0.0.0 for everyone to
see, because npm and crates.io accept a trusted publisher only for a package
that exists. The first automatic release is then 0.0.1.

- [ ] **1. Decide** that graphfmt can be released, and that the name is final.
  On 24 December 2026 nobody had used `graphfmt` on PyPI or crates.io, or
  `@ekgf/graphfmt` on npm. No name is reserved.

- [ ] **2. GitHub environments.** In the repository settings, create the
  environments `pypi`, `npm` and `crates-io`. For each, allow deployments only
  from the branch `main` and from tags `v*`, as EKGF/triplify does. An
  administrator can also run:

  ```sh
  for name in pypi npm crates-io; do
    printf '%s' '{"deployment_branch_policy":{"protected_branches":false,"custom_branch_policies":true}}' |
      gh api -X PUT "repos/EKGF/graphfmt/environments/$name" --input - || break
    policies="repos/EKGF/graphfmt/environments/$name/deployment-branch-policies"
    gh api "$policies" -f name=main -f type=branch || break
    gh api "$policies" -f name='v*' -f type=tag || break
  done
  ```

  Add required reviewers to an environment if a person has to approve each
  publication.

- [ ] **3. PyPI.** Under *Your account → Publishing*, or under the publishing
  settings of the EKGF organization, add a pending publisher for GitHub:

  | Field | Value |
  | --- | --- |
  | PyPI project name | `graphfmt` |
  | Owner | `EKGF` |
  | Repository name | `graphfmt` |
  | Workflow name | `ci.yml` |
  | Environment name | `pypi` |

  The first release creates the project. Until then the name is not reserved.

- [ ] **4. npm.** Use npm 11.15 or newer and an account that may publish in the
  `@ekgf` scope, with two-factor authentication. Publish the packages that CI
  built and tested, `@ekgf/graphfmt` last. Take the number of the latest
  successful CI run on `main`:

  ```sh
  npm login
  gh run download <run> --repo EKGF/graphfmt --pattern 'npm-*' --dir npm-first
  for file in npm-first/npm-*-*-*/*.tgz npm-first/npm-main/*.tgz; do
    npm publish --access public "$file" || break
  done
  ```

  Then give each of the six packages its trusted publisher:

  ```sh
  for name in graphfmt-linux-x64 graphfmt-linux-arm64 graphfmt-darwin-arm64 \
    graphfmt-win32-x64 graphfmt-win32-arm64 graphfmt; do
    npm trust github "@ekgf/$name" --repo EKGF/graphfmt --file ci.yml \
      --env npm --allow-publish --yes || break
    sleep 2
  done
  ```

  On the website this is *Settings → Trusted publisher* of each package, with
  *npm publish* as an allowed action.

- [ ] **5. crates.io.** Create an API token with the scope `publish-new`, for
  the crate `graphfmt` only, that expires after a day. In a fresh clone of
  `main`, change `publish = false` to `publish = ["crates-io"]` without
  committing, then:

  ```sh
  cargo login
  cargo publish --locked --allow-dirty
  cargo logout
  ```

  Revoke the token. In the settings of the crate, under *Trusted Publishing*,
  add GitHub with owner `EKGF`, repository `graphfmt`, workflow `ci.yml` and
  environment `crates-io`. Give the EKGF team ownership of the crate.

- [ ] **6. Homebrew.** Add the line `graphfmt` to `tools.txt` in
  [EKGF/homebrew-tap](https://github.com/EKGF/homebrew-tap), and a row to the
  table in its README. The tap copies `graphfmt.rb` from the latest release
  every hour, and skips a tool that has no release.

- [ ] **7. Open the gate.** Merge a pull request that changes `publish = false`
  to `publish = ["crates-io"]` in `Cargo.toml`. In the same pull request, change
  the texts that say graphfmt has not been released: `README.md`, this file, and
  `index.md`, `install.md`, `automation.md`, `library.md`, `planned.md` and
  `contributing.md` in `docs/site/`. **That merge makes the
  first release**, and from then on every merge that runs CI makes one.

- [ ] **8. Check the release**, version 0.0.1: the run of `ci.yml` on the tag
  `v0.0.1` is green, and these work on a computer without a checkout:

  ```sh
  uvx graphfmt --version
  npx --yes @ekgf/graphfmt --version
  cargo binstall graphfmt
  brew install ekgf/tap/graphfmt
  ```

If one channel fails, correct its settings and use *Re-run failed jobs* on that
run. PyPI skips files that it has already. npm and crates.io refuse a version
that they have already, so a job that published a part of it does not succeed
again: merge the next change, which publishes the next version everywhere.
