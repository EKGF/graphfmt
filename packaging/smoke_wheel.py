"""Check that each wheel has every licence. maturin does not fail when one is missing."""
import argparse
import zipfile
from pathlib import Path

from native_packages import NOTICES, ROOT


def check(folder):
    wheels = sorted(folder.glob('*.whl'))
    if not wheels:
        raise ValueError(f'No wheel in {folder}')
    for wheel in wheels:
        with zipfile.ZipFile(wheel) as zipped:
            for notice in NOTICES:
                names = [name for name in zipped.namelist()
                         if name.endswith(f'.dist-info/licenses/{notice}')]
                if [zipped.read(name) for name in names] != [(ROOT / notice).read_bytes()]:
                    raise ValueError(f'{wheel.name} does not have {notice}')
        print(f'{wheel.name}: has {", ".join(NOTICES)}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folder', type=Path)
    check(parser.parse_args().folder)
