"""Render the Homebrew formula from the release ZIPs.

EKGF/homebrew-tap copies graphfmt.rb from the latest GitHub release.
"""
import argparse
import hashlib
from pathlib import Path

FORMULA = '''class Graphfmt < Formula
  desc "Formatter for graph files: RDF data, vocabularies and ontologies"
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
  end

  test do
    assert_match version.to_s, shell_output("#{{bin}}/graphfmt --version")
  end
end
'''


def render(assets, base):
    def digest(target):
        return hashlib.sha256((assets / f'graphfmt-{target}.zip').read_bytes()).hexdigest()

    return FORMULA.format(
        base=base.rstrip('/'),
        darwin_arm=digest('aarch64-apple-darwin'),
        linux_arm=digest('aarch64-unknown-linux-gnu'),
        linux_intel=digest('x86_64-unknown-linux-gnu'),
    )


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--assets', type=Path, required=True)
    parser.add_argument('--base', required=True, help='the URL of the directory with the ZIPs')
    parser.add_argument('--output', type=Path, required=True)
    args = parser.parse_args()
    args.output.write_text(render(args.assets, args.base), encoding='utf-8')
