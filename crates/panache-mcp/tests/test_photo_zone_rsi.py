"""Pixel-level controls for the synthetic first-PDF scoring rule."""
import unittest

import numpy as np

from photo_zone_rsi import CASES, passes, score_pixels


class PhotoZoneScoreTest(unittest.TestCase):
    def test_each_expected_row_needs_visible_ink(self):
        form = CASES[0]
        paper = np.full((form.height, form.width, 3), 240, dtype=np.uint8)
        raster = paper.copy()

        def accepted():
            score = score_pixels(form, paper, raster, (0, 0, 10, 10))
            # Layout can report exactly correct baselines even on a blank rendering.
            return passes({**score, "mean_first_glyph_row_error_px": 0})

        self.assertFalse(accepted())
        x = form.left + 20
        bands = []
        for row in range(4):
            y = int(form.top(x, row)) - 12
            bands.append((slice(y, y + 6), slice(x, x + 8)))
        for band in bands:
            raster[band] = 80
        self.assertTrue(accepted())
        for row, band in enumerate(bands):
            with self.subTest(missing_row=row):
                raster[band] = paper[band]
                self.assertFalse(accepted())
                raster[band] = 239
                self.assertFalse(accepted())
                raster[band] = 80


if __name__ == "__main__":
    unittest.main()
