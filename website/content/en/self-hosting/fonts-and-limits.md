# Fonts and server resources

The standalone service shares bundled fonts with the web client in `web/assets/packages/handwriting_assets/font_assets/`. An existing `font_assets/` directory beside the executable still takes precedence. Development builds use `assets/font_assets/`. Override the font and writable data directories with `HANDWRITING_FONT_DIR` and `HANDWRITING_DATA_DIR`.

Image decoding and document imports consume memory. The service budgets input size, pixels and DOCX decompression. Set container resource and concurrency limits for public deployments. Check the [font licence records](https://github.com/SXP-Simon/Panache/blob/main/assets/licenses/FONT-LICENSES.md) before redistributing fonts.
