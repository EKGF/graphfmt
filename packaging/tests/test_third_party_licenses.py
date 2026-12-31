"""Every library in the executable has a licence that fits, and its text goes along."""
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
import smoke_wheel
import third_party_licenses as licenses
from native_packages import NOTICES, THIRD_PARTY

MIT = ('Copyright (c) Somebody. The above copyright notice and this permission\n'
       '  notice shall be included in all copies.')
APACHE = '    Apache License\n  Version 2.0, January 2004\n'


class ThirdPartyLicensesTests(unittest.TestCase):
    def test_one_allowed_licence_of_a_choice_is_enough(self):
        for expression in ('MIT', 'MIT OR GPL-3.0-only', 'Unlicense/MIT', '(MIT OR Zlib)'):
            self.assertEqual(licenses.missing(expression, [MIT]), [], expression)

    def test_a_licence_that_is_not_allowed_is_named(self):
        for expression in ('GPL-3.0-only', 'MIT AND GPL-3.0-only', '(MIT AND GPL-3.0-only) OR MPL-2.0'):
            self.assertIn('GPL-3.0-only is not allowed', licenses.missing(expression, [MIT]))
        self.assertEqual(licenses.missing('Apache-2.0 WITH LLVM-exception', [APACHE]),
                         ['Apache-2.0 WITH LLVM-exception is not allowed'])

    def test_a_missing_text_is_named(self):
        self.assertEqual(licenses.missing('MIT', []), ['the text of MIT is missing'])
        self.assertEqual(licenses.missing('MIT AND Apache-2.0', [MIT]),
                         ['the text of Apache-2.0 is missing'])
        self.assertEqual(licenses.missing('MIT AND Apache-2.0', [MIT, APACHE]), [])

    def test_only_what_is_compiled_counts(self):
        def node(name, *deps):
            return {'id': name, 'deps': [{'pkg': pkg, 'dep_kinds': [{'kind': kind}]}
                                         for pkg, kind in deps]}
        metadata = {
            'packages': [{'id': name} for name in ('graphfmt', 'a', 'b', 'tests', 'build')],
            'resolve': {'root': 'graphfmt', 'nodes': [
                node('graphfmt', ('a', None), ('tests', 'dev')), node('a', ('b', None), ('build', 'build')),
                node('b'), node('tests'), node('build')]}}
        self.assertEqual([it['id'] for it in licenses.compiled(metadata)], ['a', 'b'])

    def test_a_text_that_libraries_share_is_there_once(self):
        document = licenses.render({'a 1.0': [MIT, APACHE], 'b 2.0': [MIT + '\n']})
        self.assertEqual(document.count('Somebody'), 1)
        self.assertIn('a 1.0\nb 2.0\n', document)

    def test_the_page_of_rust_is_read_or_refused(self):
        page = ('<h2>In-tree files</h2><p>Rust</p><h3>\U0001f4e6 a-1.0</h3><pre>one &amp; two</pre>'
                '<h3>\U0001f4e6 b-1.0</h3><pre>three</pre>')
        texts = licenses.rust_texts(page)
        self.assertEqual(texts['Rust standard library: a-1.0'], ['one & two'])
        self.assertEqual(texts['Rust standard library: b-1.0'], ['three'])
        with self.assertRaisesRegex(ValueError, 'another form'):
            licenses.rust_texts('<h2>In-tree files</h2>')

    def test_the_generated_file_has_the_libraries_and_rust(self):
        text = (ROOT / THIRD_PARTY).read_text(encoding='utf-8')
        for name in ('\ntokio ', '\nrdf-turtle-codec ', '\nwinapi', '\nRust standard library\n'):
            self.assertIn(name, text)

    def test_a_wheel_without_the_licences_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            folder = Path(directory)
            with self.assertRaisesRegex(ValueError, 'No wheel'):
                smoke_wheel.check(folder)
            for names in (NOTICES, NOTICES[:-1]):
                with zipfile.ZipFile(folder / 'a.whl', 'w') as wheel:
                    for name in names:
                        wheel.write(ROOT / name, f'a-1.dist-info/licenses/{name}')
                if names == NOTICES:
                    smoke_wheel.check(folder)
                else:
                    with self.assertRaisesRegex(ValueError, f'does not have {THIRD_PARTY}'):
                        smoke_wheel.check(folder)


if __name__ == '__main__':
    unittest.main()
