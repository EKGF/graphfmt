"""Every channel is on the install page, with uv first."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PAGE = ROOT / 'docs/site/install.md'


class InstallDocsTests(unittest.TestCase):
    def test_every_channel_is_there_and_uv_is_first(self):
        text = PAGE.read_text(encoding='utf-8')
        headings = ['## Install with uv', '## Install with pip\n', '## Install with pipx',
                    '## Install with npm', '## Install with Homebrew',
                    '## Download the executable', '## Install with Cargo',
                    '## Supported platforms', '## Check the installation']
        positions = [text.index(heading) for heading in headings]
        self.assertEqual(positions, sorted(positions))
        for command in ('uvx graphfmt ', 'uv tool install graphfmt',
                        'python -m pip install graphfmt', 'pipx install graphfmt',
                        'npx @ekgf/graphfmt ', 'npm install --save-dev @ekgf/graphfmt',
                        'brew install ekgf/tap/graphfmt', 'cargo binstall graphfmt',
                        'cargo install graphfmt --locked'):
            self.assertIn(command, text)

    def test_every_platform_has_its_zip(self):
        import sys
        sys.path.insert(0, str(ROOT / 'packaging'))
        from native_packages import PLATFORMS
        text = PAGE.read_text(encoding='utf-8')
        for item in PLATFORMS:
            self.assertIn(f"`graphfmt-{item['target']}.zip`", text)


if __name__ == '__main__':
    unittest.main()
