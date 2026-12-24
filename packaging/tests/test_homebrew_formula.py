"""The formula names every ZIP that Homebrew can install, with its checksum."""
import hashlib
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import homebrew_formula


class HomebrewFormulaTests(unittest.TestCase):
    def test_each_archive_has_its_own_checksum(self):
        with tempfile.TemporaryDirectory() as directory:
            assets = Path(directory)
            targets = ('aarch64-apple-darwin', 'aarch64-unknown-linux-gnu', 'x86_64-unknown-linux-gnu')
            for target in targets:
                (assets / f'graphfmt-{target}.zip').write_bytes(target.encode())
            formula = homebrew_formula.render(assets, 'https://e.x/v1.2.3/')
            for target in targets:
                digest = hashlib.sha256(target.encode()).hexdigest()
                self.assertIn(f'url "https://e.x/v1.2.3/graphfmt-{target}.zip"\n      sha256 "{digest}"', formula)
            self.assertIn('#{bin}/graphfmt --version', formula)


if __name__ == '__main__':
    unittest.main()
