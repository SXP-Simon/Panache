"""Check the shared Flutter font files before shipping a desktop or server bundle."""
import filecmp
from pathlib import Path
import sys
from urllib.parse import unquote


def verify_fonts(source, assets):
    directory = assets / 'packages/handwriting_assets/font_assets'
    extensions = {'.ttf', '.otf', '.ttc'}
    expected = {f.name: f for f in source.iterdir() if f.is_file() and f.suffix.lower() in extensions}
    if not expected:
        raise ValueError(f'No source fonts found in {source}')
    for file in directory.iterdir():
        if file.suffix.lower() not in extensions:
            continue
        original = expected.pop(unquote(file.name, errors='strict'), None)
        if not original or file.is_symlink() or not file.is_file() or not filecmp.cmp(original, file, shallow=False):
            raise ValueError(f'Unexpected or outdated Flutter font: {file}')
    if expected:
        raise ValueError(f'Missing Flutter fonts in {directory}: {", ".join(sorted(expected))}')


if __name__ == '__main__':
    verify_fonts(Path(__file__).resolve().parents[1] / 'assets/font_assets', Path(sys.argv[1]))
