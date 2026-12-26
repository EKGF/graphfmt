"""The formula names every ZIP that Homebrew can install, with its checksum."""
import hashlib
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

PACKAGING = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(PACKAGING))
import homebrew_formula
import homebrew_smoke
from native_packages import version

TARGETS = ('aarch64-apple-darwin', 'aarch64-unknown-linux-gnu', 'x86_64-unknown-linux-gnu')


def digest(target):
    return hashlib.sha256(target.encode()).hexdigest()


def write_archive(assets, target):
    archive = assets / f'graphfmt-{target}.zip'
    archive.write_bytes(target.encode())
    Path(f'{archive}.sha256').write_text(f'{digest(target)}  {archive.name}\n')


class HomebrewFormulaTests(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)

    def render_release(self):
        output = self.root / 'graphfmt.rb'
        run = subprocess.run(
            [sys.executable, str(PACKAGING / 'homebrew_formula.py'), '--assets', str(self.root),
             '--base', 'https://e.x/v1.2.3/', '--output', str(output)],
            capture_output=True, text=True, check=False)
        return run, output

    def test_each_archive_has_its_own_checksum(self):
        for target in TARGETS:
            write_archive(self.root, target)
        run, output = self.render_release()
        self.assertEqual(run.returncode, 0, run.stderr)
        formula = output.read_text()
        for target in TARGETS:
            self.assertIn(f'url "https://e.x/v1.2.3/graphfmt-{target}.zip"\n      sha256 "{digest(target)}"', formula)
        self.assertIn('#{bin}/graphfmt --version', formula)

    def test_a_release_needs_the_archives_that_were_tested(self):
        for target in TARGETS:
            write_archive(self.root, target)
        (self.root / f'graphfmt-{TARGETS[1]}.zip').write_bytes(b'another build')
        run, output = self.render_release()
        self.assertNotEqual(run.returncode, 0)
        self.assertIn('is not the archive that was built and tested', run.stderr)
        self.assertFalse(output.exists())

    def test_a_build_machine_tests_its_own_archive(self):
        for target in TARGETS:
            with self.subTest(target=target):
                assets, root = self.root / target / 'assets', self.root / target / 'root'
                assets.mkdir(parents=True)
                write_archive(assets, target)
                formula = homebrew_smoke.candidate_formula(assets, target, root)
                release = root / f'github.com/EKGF/graphfmt/releases/download/v{version()}'
                self.assertTrue((release / f'graphfmt-{target}.zip').is_file())
                self.assertIn(f'url "{release.as_uri()}/graphfmt-{target}.zip"\n      sha256 "{digest(target)}"', formula)
                self.assertEqual(formula.count('0' * 64), 2)


if __name__ == '__main__':
    unittest.main()
