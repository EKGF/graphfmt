"""Nothing can release or publish while the gate in Cargo.toml is closed."""
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / '.github/workflows'
sys.path.insert(0, str(ROOT / 'packaging'))
import release_gate

OPEN = "needs.release-gate.outputs.open == 'true'"


def jobs(workflow):
    """The text of each job, by name."""
    text = workflow.read_text().split('\njobs:\n', 1)[1]
    parts = re.split(r'(?m)^  ([\w-]+):\n', text)
    return dict(zip(parts[1::2], parts[2::2]))


class ReleaseGateTests(unittest.TestCase):
    def state(self, line):
        with tempfile.TemporaryDirectory() as directory:
            manifest = Path(directory) / 'Cargo.toml'
            manifest.write_text(f'[package]\nname = "graphfmt"\n{line}\n')
            return release_gate.is_open(manifest)

    def test_only_an_explicit_registry_opens_the_gate(self):
        self.assertTrue(self.state('publish = ["crates-io"]'))
        for line in ('publish = false', '', 'publish = true', 'publish = []',
                     '# publish = ["crates-io"]', 'publish = ["other"]'):
            self.assertFalse(self.state(line), line)

    def test_every_job_that_can_write_or_publish_needs_the_gate(self):
        guarded = set()
        for workflow in sorted(WORKFLOWS.glob('*.yml')):
            head = workflow.read_text().split('\njobs:\n', 1)[0]
            self.assertNotRegex(head, r'(?m)^  [\w-]+: write|write-all', workflow.name)
            self.assertRegex(head, r'(?m)^permissions:', workflow.name)
            for name, job in jobs(workflow).items():
                pages = 'uses: actions/deploy-pages@' in job
                if pages:
                    # Deploys the website; it can write nothing else.
                    self.assertEqual(set(re.findall(r'([\w-]+): write', job)),
                                     {'pages', 'id-token'})
                    self.assertIn('name: github-pages', job)
                    continue
                if not re.search(r': write|write-all|secrets\.|(?m:^    environment:)', job):
                    self.assertNotRegex(job, r'publish_npm|cargo publish|gh release|pypi-publish'
                                              r'|vsce publish|ovsx publish')
                    continue
                guarded.add(name)
                condition = re.search(r'(?m)^    if: (.*)$', job).group(1)
                self.assertTrue(condition == OPEN or condition.endswith(f' && {OPEN}'), name)
                self.assertNotIn('||', condition, name)
                self.assertRegex(job, r'(?m)^    needs: (release-gate$|\[release-gate,)', name)
                if workflow.name == 'ci.yml':
                    self.assertIn('needs: [release-gate, test, fibo, packaging, ', job, name)
        self.assertEqual(guarded, {'release', 'github-release', 'publish-pypi',
                                   'publish-npm', 'publish-crates', 'github-release-vscode',
                                   'publish-vs-marketplace', 'publish-open-vsx'})

    def test_cargo_enforces_the_same_key(self):
        if release_gate.is_open():
            self.skipTest('the gate is open')
        result = subprocess.run(['cargo', 'publish', '--dry-run', '--allow-dirty'], cwd=ROOT,
                                capture_output=True, text=True, check=False)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn('cannot be published', result.stderr)


if __name__ == '__main__':
    unittest.main()
