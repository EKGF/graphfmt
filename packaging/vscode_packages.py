"""Package the VS Code extension for each platform, with the executable of its ZIP inside.

Build the extension first: `pnpm install && pnpm build` in editors/vscode.
"""
import argparse
import hashlib
import json
import shutil
import subprocess
import tempfile
import zipfile
from pathlib import Path

from native_packages import NOTICES, PLATFORMS, ROOT, version

EXTENSION = ROOT / 'editors/vscode'
MANIFEST = json.loads((EXTENSION / 'package.json').read_text())
# These come from the repository and from the ZIP.
ELSEWHERE = {'CHANGELOG.md', *NOTICES}
# The files that the manifest names, and what the build makes for `dist/`.
FILES = [name for name in MANIFEST['files']
         if not name.endswith('/') and name not in ELSEWHERE]
FILES += ['dist/extension.cjs', 'dist/THIRD-PARTY-NOTICES.md']


def package_name(item):
    # The keys of the platforms are the names that VS Code has for them.
    return f"graphfmt-vscode-{item['key']}.vsix"


def checked(archive):
    """The ZIP, if its bytes are those that its checksum names."""
    with archive.open('rb') as stream:
        digest = hashlib.file_digest(stream, 'sha256').hexdigest()
    if Path(f'{archive}.sha256').read_text().split() != [digest, archive.name]:
        raise ValueError(f'Wrong checksum: {archive}')
    return archive


def stage(archive, item, folder):
    """Everything that belongs in the package, and nothing else."""
    for name in FILES:
        target = folder / name
        target.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(EXTENSION / name, target)
    shutil.copyfile(ROOT / 'CHANGELOG.md', folder / 'CHANGELOG.md')
    executable = 'graphfmt.exe' if item['os'] == 'win32' else 'graphfmt'
    (folder / 'server').mkdir()
    with zipfile.ZipFile(archive) as zipped:
        for notice in NOTICES:
            (folder / notice).write_bytes(zipped.read(notice))
        program = folder / 'server' / executable
        program.write_bytes(zipped.read(executable))
        program.chmod(0o755)
    manifest = json.loads((EXTENSION / 'package.json').read_text())
    manifest['version'] = version()
    for key in ('scripts', 'devDependencies', 'packageManager'):
        del manifest[key]
    (folder / 'package.json').write_text(json.dumps(manifest, indent=2) + '\n')


def build(assets, output, platforms):
    output.mkdir(parents=True, exist_ok=False)
    vsce = EXTENSION / 'node_modules/@vscode/vsce/vsce'
    for item in platforms:
        archive = checked(assets / f"graphfmt-{item['target']}.zip")
        with tempfile.TemporaryDirectory(prefix='graphfmt vscode ') as directory:
            folder = Path(directory)
            stage(archive, item, folder)
            subprocess.run(['node', str(vsce), 'package', '--no-dependencies',
                            '--target', item['key'],
                            '--out', str(output.resolve() / package_name(item))],
                           cwd=folder, check=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assets', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--without', choices=[item['key'] for item in PLATFORMS],
                        help='leave out this platform, for a test without its ZIP')
    args = parser.parse_args()
    build(args.assets, args.output, [item for item in PLATFORMS if item['key'] != args.without])
