"""Every text that presents graphfmt names every format that it knows."""
import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
FORMATS = ['Turtle', 'TriG', 'N-Triples', 'N-Quads', 'RDF/XML', 'JSON-LD', 'Notation3',
           'RDFa', 'OWL functional syntax', 'OWL/XML', 'OWL Manchester syntax', 'OWL/JSON']


def words(path, start=None, end=None):
    """The text of a file, or of a part of it, without its line breaks."""
    text = (ROOT / path).read_text(encoding='utf-8')
    text = text[text.index(start):] if start else text
    text = text[:text.index(end)] if end else text
    return ' '.join(text.replace('///', ' ').split())


class FormatNamesTests(unittest.TestCase):
    def test_this_list_has_every_format_of_the_code(self):
        folder = ROOT / 'src/formats'
        code = ''.join(path.read_text() for path in sorted(folder.rglob('format.rs')))
        for name in FORMATS:
            if name != 'RDFa':
                self.assertIn(f'"{name}"', code)
        named = {line.split('"')[1] for line in code.splitlines()
                 if line.strip().startswith('name:') and '"' in line}
        # Web pages are named by their RDFa.
        self.assertEqual(named - {'HTML', 'XHTML'}, set(FORMATS) - {'RDFa'})

    def test_every_text_names_every_format(self):
        manifest = json.loads((ROOT / 'editors/vscode/package.json').read_text())
        texts = {
            'README.md': words('README.md', end='## Install'),
            'npm': words('npm/README.md'),
            'PyPI': words('packaging/PYPI_README.md'),
            'VS Code': manifest['description'],
            'README of VS Code': words('editors/vscode/README.md', end='## Use it'),
            'graphfmt --help': words('src/tool/arguments.rs', '/// A formatter', '#[derive'),
            'website': words('docs/site/index.md'),
        }
        for place, text in texts.items():
            for name in FORMATS:
                with self.subTest(place=place, format=name):
                    self.assertIn(name.lower(), text.lower())


if __name__ == '__main__':
    unittest.main()
