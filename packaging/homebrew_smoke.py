"""Install the ZIP of this machine with Homebrew, from the formula of a release.

The formula comes from homebrew_formula.py, as it does for a release. Only the
address differs, and the checksums of the ZIPs for other platforms, which
Homebrew does not download here.
"""
import argparse
import os
import shutil
import subprocess
import tempfile
from pathlib import Path

import homebrew_formula
from native_packages import ROOT, THIRD_PARTY, version
from smoke_format import smoke as smoke_format

TAP = 'ekgf/graphfmt-smoke'
FORMULA = f'{TAP}/graphfmt'
ENVIRONMENT = {
    'HOMEBREW_NO_AUTO_UPDATE': '1',
    'HOMEBREW_NO_INSTALL_CLEANUP': '1',
    'HOMEBREW_NO_ANALYTICS': '1',
    'HOMEBREW_NO_ENV_HINTS': '1',
}


def brew(*arguments):
    subprocess.run(['brew', *arguments], env=os.environ | ENVIRONMENT, check=True)


def brew_path(option):
    return Path(subprocess.check_output(['brew', option], text=True).strip())


def candidate_formula(output, target, root):
    """Copy the ZIP to a local release below `root`, and return its formula."""
    checksums = dict.fromkeys(homebrew_formula.TARGETS, '0' * 64)
    checksums[target] = homebrew_formula.checksum(output, target)
    # Homebrew reads the version from the address, by a rule for GitHub releases.
    # Without the host it reads "64-unknown-linux-gnu" on Linux x86_64.
    release = root / f'github.com/EKGF/graphfmt/releases/download/v{version()}'
    release.mkdir(parents=True)
    shutil.copy2(output / f'graphfmt-{target}.zip', release)
    return homebrew_formula.render(checksums, release.as_uri())


def smoke(output, target):
    with tempfile.TemporaryDirectory(prefix='graphfmt-homebrew-smoke-') as directory:
        root = Path(directory).resolve()
        formula = candidate_formula(output, target, root)
        user, name = TAP.split('/')
        tap = brew_path('--repository') / 'Library/Taps' / user / f'homebrew-{name}'
        # Fails when the tap exists: this must never replace somebody's tap.
        (tap / 'Formula').mkdir(parents=True)
        try:
            (tap / 'Formula/graphfmt.rb').write_text(formula, encoding='utf-8')
            brew('trust', TAP)
            brew('style', FORMULA)
            brew('install', FORMULA)
            try:
                brew('test', FORMULA)
                smoke_format([str(brew_path('--prefix') / 'bin/graphfmt')], root)
                licences = brew_path('--prefix') / 'opt/graphfmt' / THIRD_PARTY
                if licences.read_bytes() != (ROOT / THIRD_PARTY).read_bytes():
                    raise ValueError(f'{licences} is not the file of this build')
            finally:
                brew('uninstall', FORMULA)
        finally:
            shutil.rmtree(tap)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--target', choices=homebrew_formula.TARGETS, required=True)
    args = parser.parse_args()
    smoke(args.output.resolve(), args.target)
