"""Say whether this commit may be released: only if Cargo.toml says so.

The gate is the `publish` key of `[package]`. Only `publish = ["crates-io"]`
opens it. `publish = false`, any other value and a missing key keep it closed,
so deleting the line opens nothing.
"""
import argparse
import os
import sys
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def is_open(manifest=ROOT / 'Cargo.toml'):
    package = tomllib.loads(manifest.read_text(encoding='utf-8'))['package']
    return package.get('publish') == ['crates-io']


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--require', action='store_true',
                        help='fail when the gate is closed')
    args = parser.parse_args()
    state = is_open()
    if state:
        print('The release gate is open: Cargo.toml has publish = ["crates-io"]')
    else:
        print('The release gate is closed: nothing may be tagged, released or published. '
              'See packaging/README.md')
    output = os.environ.get('GITHUB_OUTPUT')
    if output:
        with open(output, 'a', encoding='utf-8') as stream:
            stream.write(f"open={'true' if state else 'false'}\n")
    if args.require and not state:
        sys.exit(1)


if __name__ == '__main__':
    main()
