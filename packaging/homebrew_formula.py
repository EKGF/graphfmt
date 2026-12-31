"""Render the Homebrew formula from the release ZIPs.

EKGF/homebrew-tap copies graphfmt.rb from the latest GitHub release.
"""
import argparse
import hashlib
from pathlib import Path

from native_packages import PLATFORMS

FORMULA = '''class Graphfmt < Formula
  desc "Formatter and converter for graph files: RDF data and ontologies"
  homepage "https://ekgf.org/graphfmt/"
  license "MIT"

  on_macos do
    depends_on arch: :arm64
    on_arm do
      url "{base}/graphfmt-aarch64-apple-darwin.zip"
      sha256 "{darwin_arm}"
    end
  end

  on_linux do
    on_arm do
      url "{base}/graphfmt-aarch64-unknown-linux-gnu.zip"
      sha256 "{linux_arm}"
    end
    on_intel do
      url "{base}/graphfmt-x86_64-unknown-linux-gnu.zip"
      sha256 "{linux_intel}"
    end
  end

  def install
    bin.install "graphfmt"
    prefix.install "THIRD-PARTY-LICENSES.txt"
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/graphfmt --version")
  end
end
'''


TARGETS = [item['target'] for item in PLATFORMS if item['os'] != 'win32']


def checksum(assets, target):
    """The checksum of an archive, which must be the one that its build recorded."""
    archive = assets / f'graphfmt-{target}.zip'
    digest = hashlib.sha256(archive.read_bytes()).hexdigest()
    recorded = Path(f'{archive}.sha256').read_text(encoding='utf-8').split()
    if recorded != [digest, archive.name]:
        raise ValueError(f'{archive.name} is not the archive that was built and tested: '
                         f'expected {recorded}, got {digest}')
    return digest


def render(checksums, base):
    """`checksums` has the checksum of the archive for each of TARGETS."""
    return FORMULA.format(
        base=base.rstrip('/'),
        darwin_arm=checksums['aarch64-apple-darwin'],
        linux_arm=checksums['aarch64-unknown-linux-gnu'],
        linux_intel=checksums['x86_64-unknown-linux-gnu'],
    )


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assets', type=Path, required=True)
    parser.add_argument('--base', required=True, help='the URL of the directory with the ZIPs')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    formula = render({target: checksum(args.assets, target) for target in TARGETS}, args.base)
    args.output.write_text(formula, encoding='utf-8')
