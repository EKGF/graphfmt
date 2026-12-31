"""Install the ZIP and npm tarballs offline and format a file with each."""
import argparse
import hashlib
import json
import subprocess
import tempfile
import zipfile
from pathlib import Path

from native_packages import PLATFORMS, npm_command, version
from smoke_format import smoke as smoke_format


def check_checksum(archive):
    """The file beside a ZIP has the bytes that `shasum -c` can read, on every system."""
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    recorded = Path(f'{archive}.sha256').read_bytes()
    if recorded != f'{digest}  {archive.name}\n'.encode():
        raise ValueError(f'{archive.name}: the checksum file has {recorded!r}')


def smoke(output, target, main):
    item = next(item for item in PLATFORMS if item['target'] == target)
    exe = 'graphfmt.exe' if item['os'] == 'win32' else 'graphfmt'
    npm = npm_command()
    check_checksum(output / f'graphfmt-{target}.zip')
    with tempfile.TemporaryDirectory(prefix='graphfmt native smoke ') as directory:
        root = Path(directory)
        with zipfile.ZipFile(output / f'graphfmt-{target}.zip') as archive:
            binary = root / exe
            binary.write_bytes(archive.read(exe))
            binary.chmod(0o755)
        smoke_format([str(binary)], root)
        (root / 'package.json').write_text(json.dumps({
            'private': True, 'scripts': {'graphfmt': 'graphfmt'},
        }))
        subprocess.run(npm + ['install', '--offline', '--ignore-scripts', '--no-audit',
                        '--no-fund', '--package-lock=false',
                        str(output / f"ekgf-graphfmt-{item['key']}-{version()}.tgz"),
                        str(main / f'ekgf-graphfmt-{version()}.tgz')], cwd=root, check=True)
        smoke_format(npm + ['run', '--silent', 'graphfmt', '--'], root)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--target', choices=[item['target'] for item in PLATFORMS], required=True)
    parser.add_argument('--main', type=Path, required=True)
    args = parser.parse_args()
    smoke(args.output.resolve(), args.target, args.main.resolve())
