"""The VS Code packages carry the released executables, and no channel waits for them."""
import hashlib
import json
import re
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'packaging'))
import vscode_packages
from native_packages import NOTICES, PLATFORMS, version

WORKFLOW = (ROOT / '.github/workflows/ci.yml').read_text()


def job(name):
    return re.split(r'(?m)^  [\w-]+:\n', WORKFLOW.split(f'\n  {name}:\n', 1)[1])[0]


class VscodePackagesTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.folder = Path(directory.name)

    def archive(self, item):
        executable = 'graphfmt.exe' if item['os'] == 'win32' else 'graphfmt'
        path = self.folder / f"graphfmt-{item['target']}.zip"
        with zipfile.ZipFile(path, 'w') as zipped:
            for name in (executable, *NOTICES):
                zipped.writestr(name, f"{name} {item['key']}")
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        Path(f'{path}.sha256').write_text(f'{digest}  {path.name}\n')
        return path, executable

    def test_each_package_has_the_program_and_notices_of_its_zip(self):
        extension = self.folder / 'extension'
        (extension / 'dist').mkdir(parents=True)
        for name in vscode_packages.FILES:
            (extension / name).write_text(name)
        manifest = (ROOT / 'editors/vscode/package.json').read_text()
        (extension / 'package.json').write_text(manifest)
        for item in PLATFORMS:
            archive, executable = self.archive(item)
            stage = self.folder / item['key']
            stage.mkdir()
            with mock.patch.object(vscode_packages, 'EXTENSION', extension):
                vscode_packages.stage(vscode_packages.checked(archive), item, stage)
            program = stage / 'server' / executable
            self.assertEqual(program.read_text(), f"{executable} {item['key']}")
            self.assertTrue(sys.platform == 'win32' or program.stat().st_mode & 0o111)
            for notice in NOTICES:
                self.assertEqual((stage / notice).read_text(), f"{notice} {item['key']}")
            staged = json.loads((stage / 'package.json').read_text())
            self.assertEqual(staged['version'], version())
            self.assertNotIn('devDependencies', staged)
            # The package has what its manifest names, and what VS Code opens.
            opened = re.findall(r'"\./([^"]+)"', json.dumps(staged))
            self.assertIn('owl-json.tmLanguage.json', opened)
            self.assertLessEqual(set(NOTICES), set(staged['files']))
            for name in staged['files'] + opened:
                self.assertTrue((stage / name).exists(), name)

    def test_a_zip_with_another_checksum_is_refused(self):
        archive, _ = self.archive(PLATFORMS[0])
        archive.write_bytes(archive.read_bytes() + b'x')
        with self.assertRaisesRegex(ValueError, 'Wrong checksum'):
            vscode_packages.checked(archive)

    def test_no_other_channel_waits_for_the_extension(self):
        for name in ('publish-pypi', 'github-release', 'publish-npm', 'publish-crates'):
            self.assertNotIn('vs', re.search(r'needs: (.*)', job(name)).group(1), name)

    def test_a_registry_is_skipped_until_its_variable_is_set(self):
        for name, variable in (('publish-vs-marketplace', 'VS_MARKETPLACE'),
                               ('publish-open-vsx', 'OPEN_VSX')):
            self.assertIn(f"&& vars.{variable} == 'true' &&", job(name))
            self.assertNotIn('secrets.', job(name))
            instructions = (ROOT / 'packaging/README.md').read_text()
            self.assertIn(f'gh variable set {variable} --body true', instructions)


if __name__ == '__main__':
    unittest.main()
