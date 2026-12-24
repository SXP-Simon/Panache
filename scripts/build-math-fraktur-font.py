#!/usr/bin/env python3
# Copyright (c) 2026 Simon and Handwriting Web contributors.
"""Build the internal Mathematical Fraktur fallback from KaTeX Fraktur (SIL OFL 1.1).

Requires fonttools. Supply flutter_math_fork's lib/katex_fonts/fonts/
KaTeX_Fraktur-Regular.ttf as --source. Normal application builds use the
checked-in output and do not need Python or fonttools.
"""

import argparse
import string
from pathlib import Path

from fontTools import subset
from fontTools.ttLib import TTFont
from fontTools.ttLib.tables._c_m_a_p import CmapSubtable

CAPITALS = (
    "\U0001d504\U0001d505\u212d\U0001d507\U0001d508\U0001d509\U0001d50a\u210c\u2111"
    "\U0001d50d\U0001d50e\U0001d50f\U0001d510\U0001d511\U0001d512\U0001d513\U0001d514"
    "\u211c\U0001d516\U0001d517\U0001d518\U0001d519\U0001d51a\U0001d51b\U0001d51c\u2128"
)
LOWERCASE = "".join(chr(0x1D51E + index) for index in range(26))


def build(source: Path, output: Path) -> None:
    """Remap all 52 Fraktur letters without retaining ASCII mappings."""
    font = TTFont(source, recalcTimestamp=False)
    try:
        original = font.getBestCmap()
        required = string.ascii_uppercase + string.ascii_lowercase
        if original is None or any(ord(ch) not in original for ch in required):
            msg = "Expected a complete KaTeX Fraktur A-Z and a-z font"
            raise ValueError(msg)
        mapping = {
            ord(char): original[ord("A") + index]
            for index, char in enumerate(CAPITALS)
        }
        mapping.update(
            {
                ord(char): original[ord("a") + index]
                for index, char in enumerate(LOWERCASE)
            }
        )
        table = CmapSubtable.newSubtable(12)
        table.platformID, table.platEncID, table.language = 3, 10, 0
        table.cmap = mapping
        font["cmap"].tables = [table]
        names = {
            1: "Panache Math Fraktur",
            2: "Regular",
            3: "PanacheMathFraktur-Regular",
            4: "Panache Math Fraktur",
            6: "PanacheMathFraktur-Regular",
        }
        for record in font["name"].names:
            if record.nameID in names:
                record.string = names[record.nameID].encode(record.getEncoding())
        options = subset.Options()
        options.recalc_timestamp = False
        options.name_IDs = [0, 1, 2, 3, 4, 5, 6, 13, 14]
        subsetter = subset.Subsetter(options=options)
        subsetter.populate(unicodes=mapping)
        subsetter.subset(font)
        output.parent.mkdir(parents=True, exist_ok=True)
        font.save(str(output))
    finally:
        font.close()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", type=Path, required=True)
    parser.add_argument(
        "--output",
        type=Path,
        default=Path(__file__).resolve().parents[1]
        / "crates/handwriting-core/assets/PanacheMathFraktur.ttf",
    )
    arguments = parser.parse_args()
    build(arguments.source, arguments.output)
