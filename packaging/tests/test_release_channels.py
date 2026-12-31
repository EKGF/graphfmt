"""Release channels must publish the same tested native artifacts."""
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


class ReleaseChannelsTests(unittest.TestCase):
    def test_binstall_does_not_silently_compile(self):
        import tomllib
        metadata = tomllib.loads((ROOT / 'Cargo.toml').read_text())['package']['metadata']['binstall']
        self.assertEqual(metadata['disabled-strategies'], ['quick-install', 'compile'])

    def test_npm_requires_native_smoke_and_oidc(self):
        workflow = (ROOT / '.github/workflows/ci.yml').read_text()
        self.assertIn('python packaging/smoke_native.py', workflow)
        self.assertIn('publish-npm:', workflow)
        publish = workflow.split('  publish-npm:', 1)[1].split('\n  publish-crates:', 1)[0]
        self.assertIn('needs: [release-gate, test, fibo, packaging, wheels, npm-main]', publish)
        self.assertIn('environment: npm', publish)
        self.assertIn('id-token: write', publish)
        self.assertIn('python packaging/publish_npm.py', publish)
        self.assertIn('assets/*.sha256', workflow)

    def test_a_release_needs_the_homebrew_test_of_each_build_machine(self):
        workflow = (ROOT / '.github/workflows/ci.yml').read_text()
        wheels = workflow.split('\n  wheels:', 1)[1].split('\n  sources:', 1)[0]
        condition = "if: ${{ !contains(matrix.target, 'windows') }}\n"
        self.assertIn(condition + '        run: python packaging/homebrew_smoke.py', wheels)
        self.assertNotIn('continue-on-error', wheels)
        release = workflow.split('\n  github-release:', 1)[1].split('\n  publish-npm:', 1)[0]
        self.assertIn('needs: [release-gate, test, fibo, packaging, wheels]', release)

    def test_no_release_needs_a_job_that_only_pull_requests_run(self):
        workflow = (ROOT / '.github/workflows/ci.yml').read_text()
        jobs = workflow.split('\njobs:\n', 1)[1]
        for name, target in (('test-macos', 'macos-latest'), ('wheel-macos', 'aarch64-apple-darwin')):
            job = jobs.split(f'  {name}:\n', 1)[1].split('\n\n', 1)[0]
            self.assertIn("    if: github.event_name == 'pull_request'\n", job)
            self.assertNotRegex(jobs, rf'needs: .*{name}')
            # What a release needs has macOS, except in a pull request.
            self.assertIn(f"{{{{ github.event_name == 'pull_request' && '{target}' || 'none' }}}}", jobs)
        self.assertEqual(jobs.count("|| 'none' }}"), 2)

    def test_readme_recommends_uv_before_pip(self):
        text = (ROOT / 'README.md').read_text()
        self.assertLess(text.index('uv tool install graphfmt'), text.index('python -m pip install'))

    def test_wheels_use_the_toolchain_of_the_repository(self):
        import tomllib
        channel = tomllib.loads((ROOT / 'rust-toolchain.toml').read_text())['toolchain']['channel']
        workflow = (ROOT / '.github/workflows/ci.yml').read_text()
        self.assertIn(f'rust-toolchain: {channel}', workflow)
        self.assertIn(f'toolchain: {channel}', workflow)

    def test_nothing_replaces_the_flags_for_windows(self):
        import tomllib
        targets = tomllib.loads((ROOT / '.cargo/config.toml').read_text())['target']
        self.assertEqual(targets['cfg(all(windows, target_env = "msvc"))']['rustflags'],
                         ['-C', 'target-feature=+crt-static'])
        self.assertEqual(targets['aarch64-pc-windows-msvc']['rustflags'],
                         ['-C', 'target-feature=+aes'])
        # Cargo ignores those when the environment has RUSTFLAGS, even an empty one.
        for workflow in (ROOT / '.github/workflows').glob('*.yml'):
            self.assertNotIn('RUSTFLAGS', workflow.read_text(), workflow.name)


if __name__ == '__main__':
    unittest.main()
