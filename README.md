# Panache

[简体中文](README.zh-CN.md) · [Türkçe](README.tr.md)
**Turn text, equations, tables, and circuit diagrams into handwritten pages, on built-in paper or on a photo of your own.**

[▶ Watch the demo (72 s, in Chinese)](https://heliannuits.me/Panache/assets/panache-promo-6757a4fb253766.mp4) · [Download Panache](https://github.com/SXP-Simon/Panache/releases/latest) · [Write your first page](https://heliannuits.me/Panache/en/guide/getting-started/) · [Self-host the web app](https://heliannuits.me/Panache/en/self-hosting/docker/) · [简体中文](README.zh-CN.md)

<p>
  <a href="https://trendshift.io/repositories/374625?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374625" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374625/weekly?language=Dart&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374625/weekly?language=Dart" alt="SXP-Simon/Panache | Trendshift" width="250" height="55"/>
    </picture>
  </a>
  <a href="https://trendshift.io/repositories/374625?utm_source=trendshift-badge&amp;utm_medium=badge&amp;utm_campaign=badge-trendshift-374625" target="_blank" rel="noopener noreferrer">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="https://trendshift.io/api/badge/trendshift/repositories/374625/daily?language=Dart&amp;theme=dark"/>
      <img src="https://trendshift.io/api/badge/trendshift/repositories/374625/daily?language=Dart" alt="SXP-Simon/Panache | Trendshift" width="250" height="55"/>
    </picture>
  </a>
</p>

| Light | Dark |
| --- | --- |
| [![The Iris, Celadon and Coral Rose workbenches in light mode](docs/assets/images/panache-themes-light-5f537dba71a4.webp)](docs/assets/images/panache-themes-light-5f537dba71a4.webp) | [![The same three themes and manuscript in dark mode](docs/assets/images/panache-themes-dark-ff76054b9ae5.webp)](docs/assets/images/panache-themes-dark-ff76054b9ae5.webp) |

The Art Nouveau workbench comes in Iris, Celadon, and Coral Rose, each in light and dark. On desktop, choose fonts, layout, paper and ink from the left sidebar while previewing the page on the right. On a phone, open **Settings** for the same groups.

## Downloads and platforms

| Platform | How to get it |
| --- | --- |
| Windows x64, macOS on Apple silicon, Linux x64 | [Download the desktop app](https://github.com/SXP-Simon/Panache/releases/latest). Works offline and includes the local MCP server |
| Arch Linux x86_64 | Install and update the community package [`panache-app`](https://aur.archlinux.org/packages/panache-app) via the AUR. With yay, run `yay -S panache-app`, then launch Panache from the applications menu. |
| Android (arm64-v8a, x86_64) | [Download the `.apk`](https://github.com/SXP-Simon/Panache/releases/latest) for offline use. The `.apk.gz` file is for in-app updates only |
| iPhone or iPad (iOS or iPadOS 15+) | [Download the unsigned IPA](https://github.com/SXP-Simon/Panache/releases/latest) and sign it with your Apple Account. [How to install, renew and update](docs/ios.md) |
| Web | [Self-host with Docker](https://heliannuits.me/Panache/en/self-hosting/docker/) |

## Writing on your own paper

| Unruled paper on a wooden desk | Paper in shadow beside a flower |
| --- | --- |
| [![Handwritten code, basic blocks and a flowchart aligned with a tilted sheet on a wooden desk](assets/examples/angled-sheet-5ad065421e7c.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/922b6c7303c6a1d86271e42929bb316eb9c953bb/screenshots/worksheet-lettering/round-7/worksheet.png) | [![Handwritten assignment and flowchart on a shaded sheet with a flower overlapping the right edge](assets/examples/flower-shadow-a07835481c3a.webp)](https://raw.githubusercontent.com/SXP-Simon/Panache/1aea40070e551868368842392ca349a823d95de0/screenshots/worksheet-lettering/round-8/worksheet.png) |

An AI client used Panache to lay out the same sample STEM assignment on two photos of paper. The writing and flowchart follow the tilted sheet and stay clear of the flower on its edge. Select a page to open the full-resolution PNG. Original photographs · [Kaboompics](https://www.pexels.com/photo/empty-paper-sheet-on-wooden-table-4207708/) · [Andrzej Gdula](https://www.pexels.com/photo/white-printer-paper-on-brown-wooden-table-11485123/)

## What it does

- **Write**: prose, poems, equations, chemical equations, tables, flowcharts, and circuit diagrams. The handwriting engine draws tables, flowcharts, and circuits itself, with strokes as wide as the body text and a slight hand-drawn wobble.
- **On paper**: built-in paper templates, or a photo of your own worksheet or stationery. Writing follows the page's angle and ruled lines. You can also export the ink alone as a transparent image for a poster.
- **From anywhere**: paste text, or import TXT, DOCX, PDF, or RTF. For a PDF, extract the text and repaginate it, rewrite each original page by hand, or fill in a form or scan.
- **Fine-tune**: compare fonts in a live handwriting specimen. After previewing, select handwriting to move or rotate it, adjust the ink, or align it with the lines on the paper.
- **Deliver**: save a single page as PNG, or export the whole document as a PDF or a ZIP of images. Camera and exposure details from the paper photo go into the export; GPS location and capture time do not.
- **[Pen plotter](docs/writerstudio.en.md) (experimental)** lets you preview pen paths, save a page or the whole document as a WriterStudio project, or insert the current page into an existing project as a full-size single-line SVG.
- **Hand it to AI**: the Windows, macOS, and Linux desktop apps include a local MCP server, so an AI client can draft, review the rendered pages, revise, and export.

## Samples

| Process state diagram | Banker's algorithm |
| --- | --- |
| [![Process state diagram with step-by-step notes on a photo of ruled paper, each row sitting on a ruled line](assets/examples/process-states-dcae4fb2a3de.webp)](assets/examples/process-states-dcae4fb2a3de.webp) | [![Banker's algorithm allocation table and safe-sequence working on a photo of ruled paper, table rows aligned with the ruled lines](assets/examples/bankers-algorithm-50dc74821414.webp)](assets/examples/bankers-algorithm-50dc74821414.webp) |

| Flowchart close-up | Circuit close-up |
| --- | --- |
| [![Flowchart close-up: nodes, arrows, and labels follow the paper's perspective](assets/examples/process-states-detail-4d6d2092bf9d.webp)](assets/examples/process-states-detail-4d6d2092bf9d.webp) | [![Circuit close-up: switch, resistor, capacitor, and source between the dotted lines](assets/examples/rc-circuit-detail-cac3dc4f1dee.webp)](assets/examples/rc-circuit-detail-cac3dc4f1dee.webp) |

An AI client wrote all of these samples with Panache on phone photos of homework paper. Each row starts on a ruled line and follows the camera's perspective, and out-of-focus areas of the photo soften the ink too. Tables, flowcharts, and circuits are drawn by the engine. Font: 李国夫手写体 (Li Guofu handwriting). Click for full size.

## Equations and TeX packages

Write equations in LaTeX. Ten built-in packages are enabled by default, covering chemical reaction arrows, boxes and stacking, probability and statistics, linear algebra, calculus and physics, discrete math and logic, engineering units, thermochemistry and electrochemistry, circuits and signal processing, and quantum and tensor notation.

Turn packages on or off, import, or export them in the library. Write your course's own shorthand as a new package in Create & edit, using a form or JSON, with a live equation preview and validation. In the playground, type a snippet to compare the equation preview with real handwriting side by side, then insert it into the editor.

| Library | Create & edit | Playground |
| --- | --- | --- |
| [![Package library: all ten built-in packages enabled, with toggle, import, and export](docs/assets/images/panache-tex-library-38e655cee64f.webp)](docs/assets/images/panache-tex-library-38e655cee64f.webp) | [![Create and edit: a form defining a reaction-arrow command, with live equation preview and validation on the right](docs/assets/images/panache-tex-editor-5526a6179c84.webp)](docs/assets/images/panache-tex-editor-5526a6179c84.webp) | [![Playground: equation preview on the left, real handwriting of a reaction arrow with conditions on the right](docs/assets/images/panache-tex-playground-7b04fb9a7eb5.webp)](docs/assets/images/panache-tex-playground-7b04fb9a7eb5.webp) |

For commutative diagrams, paste a complete `tikzcd` environment into the editor and generate a preview. Use `CD` or `xymatrix` for orthogonal arrows, and `tikzcd` for diagonal or curved arrows. [Examples and limits](docs/math-support.md#交换图)

[TeX package guide](docs/tex-packages.md) · [Supported math](docs/math-support.md)

## Local MCP for AI clients

In the desktop app, open **App settings → Connect AI client** and copy the configuration, then add Panache in the MCP settings of an AI client that supports local stdio servers. Reload the client’s MCP settings and ask it to call Panache to list the installed handwriting fonts. The connection works if the Panache tool returns font names.

**Don’t see Connect AI client?** It is not available in the web or mobile app. On a supported desktop, make sure you installed or extracted the whole desktop package, not just the app executable. See the [desktop setup notes](crates/panache-mcp/README.md) for platform details.

Once connected, try asking:

> Write my notes and the process diagram on this photo of my stationery. Show me the first page, then export the whole draft as a PDF.

For the photo, give the client a file path accessible on the computer running Panache. For text alone, paste the passage and say whether you want a printable page, writing on your worksheet, or transparent ink for a poster.

Once connected, the AI client can:

- **Revise as you watch**: show the first page, then take “make it bigger” or “use this one”. Each change creates a new version, and exports render the version you pick.
- **Write on photos**: mark guide lines or where a line starts and ends, and the writing follows the perspective. New ink can match the local paper tone and focus without changing the original photo.
- **Review the result**: compare the paper, the finished page, and the guides, or zoom into an area across two versions. The export receipt checks that the exported pixels match the reviewed page.
- **Make precise edits**: move or adjust individual characters by number, tune stroke settings for a group, or replace a single line of text.
- **Learn from past homework**: after delivery, record what worked as an experience. It takes effect only after a positive case and an edge case pass on other drafts, then can be found by the assignment’s own wording.
- **Run multi-round experiments (experimental)**: set `PANACHE_MCP_RSI=1` before starting the MCP server to record candidates, preview evidence, and choices in one task, then validate an improved policy on new drafts.

A client that passes images to its model can inspect the finished page and review a selected area. In a text-only client, ask for the measurements and open the exported PDF locally to judge the appearance. [MCP tools and configuration](crates/panache-mcp/README.md)

## Contributing

Report bugs in [GitHub Issues](https://github.com/SXP-Simon/Panache/issues). For local setup, tests, and pull requests, see [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[AGPL-3.0-only](LICENSE)

## Acknowledgments

- Thanks to [14790897/handwriting-web](https://github.com/14790897/handwriting-web) for the original project that inspired Panache.
- Thanks to [AnxForever’s StyleKit](https://github.com/AnxForever/stylekit) for the [Art Nouveau guide](https://www.stylekit.top/zh/styles/art-nouveau) that inspired the workbench’s floral motifs and curves.
- Thanks to [HakimYu](https://github.com/HakimYu) for the Flutter and Rust migration, and to everyone who has [contributed to Panache](https://github.com/SXP-Simon/Panache/graphs/contributors).

Friendship links: [LINUX DO](https://linux.do/)

## Support Simon

If you enjoy Panache, you can buy Simon a coffee. Open WeChat and scan the code below.

<img src="app/assets/support/wechat-tip.jpg" alt="Simon’s WeChat tip code" width="320">
