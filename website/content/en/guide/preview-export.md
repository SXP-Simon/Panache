# Preview, refine and export

Use first-page preview while choosing the font. Live preview refreshes after edits. Enable all-page preview before exporting and check margins and line endings. After zooming in, choose Fit page to see the full sheet.

In **Fine edit**, tap a character or use **Box select** or **Lasso** for a group. Move it, change its opacity or **Local ink**, or drag its **Corner perspective**. On a photo of ruled paper, turn on **Snap to lines** so moved writing lands on the nearest rule. Phones can use **Full-screen edit**.

Save the current image to share a single page. Export a PDF for a multi-page document, or an image ZIP for a PNG of each page.

### Pen plotter (experimental)

Choose **Pen plotter** beside PDF and ZIP or in the phone's export menu. Enter the full sheet width and the measured width of a pen stroke in millimetres. Check small letters and intersections in the preview.

**Save .wsproj** creates a WriterStudio project with one or more pages. **Save page .svg** exports the page on screen at 1:1 scale for insertion into an existing drawing. Panache exports paths only. [Check the setup and calibration steps](https://github.com/SXP-Simon/Panache/blob/main/docs/writerstudio.en.md) before using a machine.

### PNG finish

With a photo as paper, **PNG finish** under **Export settings** adds a **Uniform** blur or a **Two-point gradient** from sharp at **Start A** to soft at **End B** to previews, single PNGs and image ZIPs, imitating a phone camera's depth of field. PDFs are unaffected. Set it to **Off** before fine editing. See [Write on paper you photograph](site:guide/photo-paper).

### Transparent PNG

Under **Export settings**, turn on **Transparent PNG (ink only)** and refresh the preview. Save the current page as a transparent PNG or export all pages in an image ZIP. PDF exports retain the paper.

### Paper camera information

When a photograph supplies the background, each PNG, including each page in a ZIP, retains available EXIF values for the manufacturer, camera and lens models, ISO, focal length, aperture and exposure time. PDF exports list the same details in the document subject. Location, capture time, serial numbers and thumbnails are excluded.

Under **Export settings → Paper camera**, enter any missing manufacturer, model, lens model or ISO. Use printable ASCII for the names and 1–65535 for ISO. Values in the photograph take precedence. The EXIF description and PDF subject identify fields supplied by the user. With neither source nor manual values, the export has no camera record.

During mobile resizing, JPEG, PNG and WebP supply their EXIF block separately from the pixels. For other containers larger than 64 MiB, the app checks the first 16 MiB for camera information.

In MCP, inspect the `camera` group with `describe_controls`, then send the desired fields through `tune_handwriting`, for example `changes={"camera_model":"Pixel 8","camera_iso":200}`. Set a field to `null` to clear it. Camera-only changes preserve glyph adjustments.
