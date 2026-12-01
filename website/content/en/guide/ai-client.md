# Connect an AI client

The Windows, macOS and Linux desktop apps include a local MCP server. Connect an AI client that supports MCP to draft, review the rendered pages, revise and export through conversation. Everything runs on your computer with the same fonts and rendering engine as the workbench.

## Connect

1. Install or extract the whole desktop package. On macOS, first move Panache.app to where you plan to keep it. On Linux, keep the executable permissions.
2. Open **App settings → Connect AI client** and choose **Copy MCP configuration (JSON)**.
3. In an AI client that supports **local stdio servers**, open its MCP settings and add a server named `panache`. If the client uses `mcpServers` JSON, merge the copied entry and keep your other servers. If it uses a form or another format, enter the copied `command` and `args`.
4. Reload the client's MCP settings and ask it to call Panache to list the installed handwriting fonts. The connection works if it returns the font names on your computer.

Once connected, the AI client can start Panache on its own, even with the workbench closed. Copy the configuration again after moving the installation or upgrading from an older version.

**Don't see Connect AI client?** It is not available in the web or mobile app. On a desktop, make sure you extracted the whole package, not just the executable.

## Try asking

> Write my notes and the process diagram on this photo of my stationery. Show me the first page, then export the whole draft as a PDF.

For the photo, give the client a file path accessible on the computer running Panache. For text alone, paste the passage and say whether you want a printable page, writing on your worksheet, or transparent ink for a poster.

## What it can do

- **Revise as you watch**: show the first page, then take "make it bigger" or "use this one". Each change creates a new version, and exports render the version you pick.
- **Write on photos**: mark guide lines or where a line starts and ends, and the writing follows the perspective. New ink can match the local paper tone and focus without changing the original photo.
- **Review the result**: compare the paper, the finished page and the guides, or zoom into an area across two versions. On ruled paper, each line is checked for ink touching the rules. The export receipt checks that the exported pixels match the reviewed page.
- **Make precise edits**: move or adjust individual characters by number, tune stroke settings for a group, or replace a single line of text.
- **Learn from past homework**: after delivery, record what worked as an experience. It takes effect only after a positive case and an edge case pass on other drafts, then can be found by the assignment's own wording.
- **Run multi-round experiments (experimental)**: set the environment variable `PANACHE_MCP_RSI=1` before starting the MCP server to record candidates, preview evidence and choices in one task, then validate an improved policy on new drafts.

A client that passes images to its model can inspect the finished page directly. In a text-only client, ask for the measurements and open the exported PDF to judge the appearance.

## If it won't connect

- The desktop app reports that the built-in handwriting engine cannot run as soon as it opens: this is a startup problem in the app, unrelated to the AI client configuration. Note the Panache and system versions and [report it](https://github.com/SXP-Simon/Panache/issues).
- The AI client receives no font names: check the client's MCP startup log. If a file is missing, copy the configuration again from the current installation. If a system library version does not match, report the full error; editing the configuration will not fix it.
- The client accepts only server URLs: use a client that can start a local stdio program.

See [MCP tools and configuration](https://github.com/SXP-Simon/Panache/blob/main/crates/panache-mcp/README.md) for every tool, argument and setting.
