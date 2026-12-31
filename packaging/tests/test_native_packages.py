"""Native artifacts must carry the wheel's exact executable on every channel."""
import hashlib
import importlib.util
import json
import subprocess
import tempfile
import unittest
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class NativePackagesTests(unittest.TestCase):
    def test_every_target_preserves_binary_and_pins_npm_version(self):
        spec = importlib.util.spec_from_file_location('native_packages', ROOT / 'packaging/native_packages.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            for item in module.PLATFORMS:
                with self.subTest(target=item['target']):
                    exe = root / ('graphfmt.exe' if item['os'] == 'win32' else 'graphfmt')
                    exe.write_bytes(b'native fixture\x00\xff')
                    exe.chmod(0o755)
                    output = root / item['target']
                    module.build(exe, item['target'], output)
                    archive = output / f"graphfmt-{item['target']}.zip"
                    with zipfile.ZipFile(archive) as zipped:
                        self.assertEqual(zipped.read(exe.name), exe.read_bytes())
                        for notice in ('LICENSE', 'NOTICE.md', 'THIRD-PARTY-LICENSES.txt'):
                            self.assertEqual(zipped.read(notice), (ROOT / notice).read_bytes())
                    expected = hashlib.sha256(archive.read_bytes()).hexdigest()
                    self.assertEqual(Path(str(archive) + '.sha256').read_text(), f'{expected}  {archive.name}\n')
                    package = output / 'npm' / f"graphfmt-{item['key']}"
                    metadata = json.loads((package / 'package.json').read_text())
                    self.assertEqual(metadata['name'], f"@ekgf/graphfmt-{item['key']}")
                    self.assertEqual(metadata['version'], module.version())
                    for notice in module.NOTICES:
                        self.assertIn(notice, metadata['files'])
                        self.assertEqual((package / notice).read_bytes(), (ROOT / notice).read_bytes())
                    self.assertEqual((package / 'bin' / exe.name).read_bytes(), exe.read_bytes())
            main = root / 'main'
            module.build_main(main)
            manifest = json.loads((main / 'npm/graphfmt/package.json').read_text())
            self.assertEqual(set(manifest['optionalDependencies'].values()), {module.version()})
            self.assertEqual(len(manifest['optionalDependencies']), len(module.PLATFORMS))
            subprocess.run(['npm', 'pack', '--ignore-scripts', '--pack-destination', str(main)], cwd=main / 'npm/graphfmt', check=True, capture_output=True)

    def test_unknown_target_fails_before_creating_output(self):
        spec = importlib.util.spec_from_file_location('native_packages', ROOT / 'packaging/native_packages.py')
        module = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(module)
        with tempfile.TemporaryDirectory() as directory:
            output = Path(directory) / 'output'
            with self.assertRaises(ValueError):
                module.build(Path('missing'), 'unsupported', output)
            self.assertFalse(output.exists())


if __name__ == '__main__':
    unittest.main()
