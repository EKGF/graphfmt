"""Format a small file with an installed graphfmt and compare every byte."""
import argparse
import subprocess
import tempfile
from pathlib import Path

from native_packages import ROOT, version

SOURCE = ROOT / 'tests/fixtures/in/restrictions.rdf'
FORMATTED = ROOT / 'tests/fixtures/out/restrictions.rdf'


def smoke(command, directory):
    """`command` is the start of a command line, such as ['graphfmt']."""
    def run(*arguments):
        return subprocess.run([*command, *arguments], cwd=directory,
                              capture_output=True, check=False)

    def expect(what, actual, expected):
        if actual != expected:
            raise ValueError(f'{command}: {what}: expected {expected!r}, got {actual!r}')

    expect('version', run('--version').stdout.decode().strip(), f'graphfmt {version()}')
    file = Path(directory) / 'an ontology.rdf'
    file.write_bytes(SOURCE.read_bytes())
    checked = run('--fibo', '--check', file.name)
    expect('--check before', (checked.returncode, checked.stdout.decode().strip()),
           (1, file.name))
    expect('unchanged by --check', file.read_bytes(), SOURCE.read_bytes())
    formatted = run('--fibo', file.name)
    expect('formatting', (formatted.returncode, formatted.stderr), (0, b''))
    expect('the formatted file', file.read_bytes(), FORMATTED.read_bytes())
    expect('--check after', run('--fibo', '--check', file.name).returncode, 0)
    print(f'{command}: formats {SOURCE.name} as expected')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='+')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='graphfmt smoke ') as folder:
        smoke(args.command, folder)
