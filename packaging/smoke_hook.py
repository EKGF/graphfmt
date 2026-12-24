"""Run the pre-commit hooks of this commit on a file in a new repository."""
import subprocess
import tempfile
from pathlib import Path

from smoke_format import FORMATTED, ROOT, SOURCE

HOOK = 'graphfmt-fibo'


def smoke():
    with tempfile.TemporaryDirectory(prefix='graphfmt hook smoke ') as directory:
        root = Path(directory)
        file = root / 'ontology.rdf'
        file.write_bytes(SOURCE.read_bytes())
        other = root / 'notes.txt'
        other.write_text('not RDF\n')
        subprocess.run(['git', 'init', '-q'], cwd=root, check=True)
        subprocess.run(['git', 'add', '.'], cwd=root, check=True)
        revision = subprocess.check_output(['git', 'rev-parse', 'HEAD'], cwd=ROOT,
                                           text=True).strip()
        command = ['pre-commit', 'try-repo', str(ROOT), HOOK, '--ref', revision,
                   '--all-files', '--verbose']
        # A hook that changes a file fails, so that the change can be reviewed.
        first = subprocess.run(command, cwd=root, check=False)
        if first.returncode != 1 or file.read_bytes() != FORMATTED.read_bytes():
            raise ValueError(f'the hook did not format the file (exit code {first.returncode})')
        if other.read_text() != 'not RDF\n':
            raise ValueError('the hook changed a file that is not RDF')
        subprocess.run(['git', 'add', '.'], cwd=root, check=True)
        subprocess.run(command, cwd=root, check=True)


if __name__ == '__main__':
    smoke()
