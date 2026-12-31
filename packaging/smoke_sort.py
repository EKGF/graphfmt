"""Format a document that graphfmt sorts on disk, with an installed graphfmt."""
import argparse
import os
import random
import subprocess
import tempfile
from pathlib import Path

SUBJECTS = 60_000


def document(seed):
    """The same statements for every seed, in another order."""
    subjects = list(range(SUBJECTS))
    random.Random(seed).shuffle(subjects)
    lines = ['@prefix x: <http://e.x/> .']
    lines += [f'x:c{n} x:label "number {n}" ; x:below x:c{n // 2} ; x:part [ x:size {n} ] .'
              for n in subjects]
    return '\n'.join(lines) + '\n'


def bytes_in(folder):
    """The size of all files in `folder`. Files can disappear meanwhile."""
    size = 0
    for path in folder.rglob('*'):
        try:
            if path.is_file():
                size += path.stat().st_size
        except OSError:
            pass
    return size


def format_on_disk(command, file, scratch):
    """Format `file` in place, and return the most bytes seen in `scratch`."""
    # Unix has the first name, Windows the other two.
    environment = os.environ | dict.fromkeys(('TMPDIR', 'TMP', 'TEMP'), str(scratch))
    process = subprocess.Popen([*command, str(file)], env=environment)
    most = 0
    while True:
        most = max(most, bytes_in(scratch))
        try:
            code = process.wait(timeout=0.01)
        except subprocess.TimeoutExpired:
            continue
        if code != 0:
            raise ValueError(f'{command}: exit code {code} for {file.name}')
        return most


def smoke(command, directory):
    """`command` is the start of a command line, such as ['graphfmt']."""
    results = []
    for seed in (1, 2):
        file = Path(directory) / f'order {seed}.ttl'
        file.write_text(document(seed), encoding='utf-8', newline='\n')
        scratch = Path(directory) / f'scratch {seed}'
        scratch.mkdir()
        most = format_on_disk(command, file, scratch)
        if most == 0:
            raise ValueError(f'{command}: {file.name} was not sorted on disk')
        results.append(file.read_bytes())
        print(f'{command}: sorted {file.name} on disk, with {most} bytes there')
    if results[0] != results[1]:
        raise ValueError(f'{command}: the order of the statements changed the result')
    if results[0].count(b'x:label') != SUBJECTS:
        raise ValueError(f'{command}: statements are missing from the result')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('command', nargs='+')
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix='graphfmt smoke ') as folder:
        smoke(args.command, folder)
