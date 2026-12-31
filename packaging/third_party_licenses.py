"""Write the licences of everything that is compiled into the executable.

They come from the crates themselves, as Cargo.lock names them, and from the
Rust toolchain, for its standard library. One file has those of all platforms.
The page of Rust also names libraries without a text, such as fortanix-sgx-abi
(MPL-2.0). The standard library has those only on SGX, WASI and VEXos, or not at
all, and graphfmt is not built for these.
This fails if a licence is not in ALLOWED, or if a crate does not have the text
of a licence that it needs.
"""
import argparse
import html
import json
import re
import subprocess
from pathlib import Path

from native_packages import PLATFORMS, ROOT, THIRD_PARTY

# Each licence that graphfmt may use, and words that only its text has. A new one
# is a decision of the owner of graphfmt.
ALLOWED = {
    'MIT': 'the above copyright notice and this permission notice shall be included',
    'MIT-0': 'permission is hereby granted, free of charge',
    'Apache-2.0': 'apache license version 2.0, january 2004',
    'BSD-2-Clause': 'redistributions in binary form must reproduce the above copyright',
    'BSD-3-Clause': 'neither the name of',
    'Unicode-3.0': 'unicode license v3',
    'Zlib': 'altered source versions must be plainly marked as such',
}
TEXT_NAME = re.compile(r'(?i)(un)?licen[cs]e|copying|copyright|notice')
# Files in these folders of a crate are not compiled.
NOT_COMPILED = {'tests', 'test', 'benches', 'examples', 'fuzz', 'doc', 'docs'}
RUST = 'Rust standard library'


def plain(text):
    """The words of a text, without its layout."""
    return ' '.join(re.sub(r'[^\S ]|[*#>`]', ' ', text).split()).lower()


def missing(expression, texts):
    """What of an SPDX expression is not allowed or has no text; empty if all is well.

    Of a choice between licences, one that is allowed and has its text is enough.
    """
    tokens = re.findall(r'[()]|[^\s()/]+|/', expression)
    known = plain(' '.join(texts))

    def one():
        token = tokens.pop(0)
        if token == '(':
            found = either()
            if not tokens or tokens.pop(0) != ')':
                raise ValueError(f'Not an SPDX expression: {expression}')
            return found
        if tokens[:1] == ['WITH']:
            token = ' '.join([token, tokens.pop(0), tokens.pop(0)])
        if token not in ALLOWED:
            return [f'{token} is not allowed']
        return [] if ALLOWED[token] in known else [f'the text of {token} is missing']

    def every():
        found = one()
        while tokens[:1] == ['AND']:
            tokens.pop(0)
            found = found + one()
        return found

    def either():
        choices = [every()]
        # Old crates write a slash for OR.
        while tokens[:1] in (['OR'], ['/']):
            tokens.pop(0)
            choices.append(every())
        return [] if [] in choices else sum(choices, [])

    found = either()
    if tokens:
        raise ValueError(f'Not an SPDX expression: {expression}')
    return found


def compiled(metadata):
    """The packages that the executable needs, without graphfmt itself.

    Not those that only build scripts or tests need.
    """
    nodes = {node['id']: node for node in metadata['resolve']['nodes']}
    root = metadata['resolve']['root']
    found, todo = set(), [root]
    while todo:
        package = todo.pop()
        if package not in found:
            found.add(package)
            todo += [dep['pkg'] for dep in nodes[package]['deps']
                     if any(kind['kind'] is None for kind in dep['dep_kinds'])]
    return [package for package in metadata['packages'] if package['id'] in found - {root}]


def crates():
    """Every compiled crate, on any platform, by name and version."""
    found = {}
    for item in PLATFORMS:
        metadata = json.loads(subprocess.check_output(
            ['cargo', 'metadata', '--locked', '--format-version', '1',
             '--filter-platform', item['target']], cwd=ROOT))
        found |= {f"{it['name']} {it['version']}": it for it in compiled(metadata)}
    return found


def texts_of(package):
    folder = Path(package['manifest_path']).parent
    files = [file for file in sorted(folder.rglob('*'))
             if TEXT_NAME.match(file.name) and file.suffix not in ('.rs', '.html', '.json')
             and not NOT_COMPILED & set(file.relative_to(folder).parts[:-1]) and file.is_file()]
    if package['license_file']:
        files.append(folder / package['license_file'])
    return [file.read_text(encoding='utf-8') for file in files]


def rust_texts(page):
    """The texts in the page that Rust has for its standard library, by crate.

    The page comes with the compiler, and also has what the library itself needs.
    """
    own, *parts = re.split(r'<h3>[^<]*?([\w-]+-\d[^<]*)</h3>', page)
    if len(parts) < 2 or 'In-tree files' not in own:
        raise ValueError('The page about the licences of Rust has another form now')
    summary = html.unescape(re.sub(r'<[^>]+>', '', own[own.index('In-tree files'):]))
    found = {RUST: [re.sub(r'\n\s*\n+', '\n\n', summary)]}
    for name, part in zip(parts[::2], parts[1::2]):
        found[f'{RUST}: {name}'] = [
            html.unescape(text) for text in re.findall(r'(?s)<pre>(.*?)</pre>', part)]
    return found


def rust():
    root = Path(subprocess.check_output(['rustc', '--print', 'sysroot'], cwd=ROOT, text=True).strip())
    folder = root / 'share/doc/rust'
    found = rust_texts((folder / 'COPYRIGHT-library.html').read_text(encoding='utf-8'))
    # The texts of the licences that the page names for Rust's own files.
    for name in ('MIT', 'Apache-2.0', 'LLVM-exception', 'Unicode-3.0', 'BSD-2-Clause'):
        found[RUST].append((folder / f'licenses/{name}.txt').read_text(encoding='utf-8'))
    return found


def render(by_name):
    """One document with every different text once, below the names that it is for."""
    names = {}
    for name, texts in by_name.items():
        for text in dict.fromkeys(texts):
            tidy = '\n'.join(line.rstrip() for line in text.strip('\n').splitlines()).strip('\n')
            names.setdefault(tidy, []).append(name)
    parts = ['The executable of graphfmt contains the software below. These are its licences.\n'
             'The licence of graphfmt itself is in the file LICENSE.']
    for text, users in names.items():
        parts.append(f"{'=' * 80}\n" + '\n'.join(dict.fromkeys(users)) + f"\n{'-' * 80}\n\n{text}")
    return '\n\n'.join(parts) + '\n'


def generate():
    by_name, problems = {}, []
    for name, package in sorted(crates().items()):
        by_name[name] = texts_of(package)
        found = missing(package['license'] or 'no licence', by_name[name])
        problems += [f'{name} ({package["license"]}): {problem}' for problem in found]
    if problems:
        raise SystemExit('\n'.join(problems))
    return render(by_name | rust())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, default=ROOT / THIRD_PARTY)
    args = parser.parse_args()
    args.output.write_text(generate(), encoding='utf-8')
    print(f'{args.output}: {args.output.stat().st_size} bytes')
