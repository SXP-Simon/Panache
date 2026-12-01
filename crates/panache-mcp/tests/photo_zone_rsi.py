"""Synthetic first-delivery check for Panache MCP photo paper."""
import argparse
import asyncio
import base64
import io
import json
from pathlib import Path
from hashlib import sha256
import subprocess
import tempfile
from contextlib import asynccontextmanager
from dataclasses import dataclass

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client
import numpy as np
from PIL import Image, ImageDraw


@dataclass(frozen=True)
class Photo:
    name: str
    width: int
    height: int
    left: int
    right: int
    start: int
    step: int
    tilt: int
    kind: str

    def top(self, x, index):
        return self.start + self.tilt * (x - self.left) / (self.right - self.left) + index * self.step


# Separate from the three pilot threshold-selection forms. The thresholds are
# local to these pixel sizes; not universally recommended app defaults.
CASES = [
    Photo("existing-offset", 652, 817, 63, 551, 162, 33, -25, "clean"),
    Photo("existing-good", 683, 820, 82, 596, 148, 41, 39, "clean"),
    Photo("lower-form", 664, 801, 67, 592, 241, 36, 26, "header"),
    Photo("grid-desk", 678, 813, 82, 598, 223, 35, 41, "grid"),
    Photo("labeled-blank", 631, 783, 70, 533, 230, 39, -36, "plain"),
    Photo("blocked-zone", 644, 802, 68, 570, 228, 35, 32, "header"),
]
TEXT = "实验A 41\n实验B 29\n记录C 76\n复核D 18"


@asynccontextmanager
async def session(args, directory):
    env = {
        **dict.fromkeys(("HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_DATA_HOME"), directory),
        "PANACHE_MCP_HOME": directory,
        "PANACHE_USER_FONT_DIR": str(Path(directory) / "fonts"),
        "PANACHE_FONT_DIR": str(args.fonts),
        "PANACHE_MARKDOWN_WORKER": str(args.worker),
    }
    params = StdioServerParameters(command=str(args.binary), cwd=directory, env=env)
    async with stdio_client(params) as streams, ClientSession(*streams) as client:
        await client.initialize()
        yield client


async def call(client, tool, **params):
    result = await client.call_tool(tool, params)
    if result.isError:
        raise RuntimeError((tool, result.content))
    return result


def make_photo(f, path):
    image = Image.new("RGB", (f.width, f.height), (243, 239, 225))
    draw = ImageDraw.Draw(image)
    header = (int(f.width * .54), 52, f.right + 14, 90)
    draw.rectangle(header, outline=(43, 60, 80), width=2)
    draw.text((header[0] + 12, 64), "PRINTED FIELD / KEEP BLANK", fill=(43, 60, 80))
    if f.kind in {"header", "grid"}:
        for y in range(f.start - f.step * 4, f.start, f.step):
            draw.line((f.left, y, f.right, y + f.tilt), fill=(70, 76, 79), width=4)
    if f.kind == "grid":
        for x in range(4, 43, 12):
            draw.line((x, 0, x, f.height), fill=(80, 139, 85), width=2)
        for y in range(0, f.height, 22):
            draw.line((0, y, 44, y), fill=(80, 139, 85), width=2)
    if f.kind == "plain":
        rect = (f.left - 10, f.start - 40, f.right + 18, f.start + f.step * 10)
        draw.rectangle(rect, outline=(181, 175, 151), width=2)
        draw.text((rect[0] + 8, rect[1] + 11), "ANALYSIS: WRITE BELOW", fill=(94, 104, 113))
    else:
        for y in range(f.start, f.start + f.step * 12, f.step):
            draw.line((f.left, y, f.right, y + f.tilt), fill=(111, 117, 121), width=3)
    if f.kind in {"header", "grid"}:
        x, y = f.left + 6, f.start - 4 * f.step + 12
        header = (x, y, x + 154, y + 45)
        if f.name == "blocked-zone":
            y = f.start - 12
            header = (x, y, x + 170, y + 53)
        draw.rectangle(header, outline=(43, 60, 80), width=2)
        draw.text((header[0] + 7, header[1] + 11), "KEEP PRINT INTACT", fill=(43, 60, 80))
    image.save(path)
    return np.array(image), header


def approved_guides(f):
    return [{"row": n, "left": [f.left, f.start + n * f.step],
             "right": [f.right, f.start + n * f.step + f.tilt]} for n in (0, 8)]


def passes(score):
    return (score["mean_first_glyph_row_error_px"] <= 6
            and all(count >= 24 for count in score["visible_ink_pixels_by_row"])
            and score["out_of_corridor_pixels"] <= 60
            and score["protected_print_changed_pixels"] == 0)


async def inspect(invoke, f, paper, header, key, path):
    layout = (await invoke("preview_handwriting", **key, view="layout", limit=32)).structuredContent
    marks = [g for g in layout["glyphs"] if g.get("text") in {"实", "记", "复"}]
    assert [g["text"] for g in marks] == ["实", "实", "记", "复"]
    errors = []
    for i, g in enumerate(marks):
        x, y, _, height = g["bounds"]
        errors.extend(abs(b - f.top(a, i)) for a, b in g.get("photo_baseline", [[x, y + height]]))
    result = await invoke("preview_handwriting", **key, view="image")
    png = base64.b64decode(next(c.data for c in result.content if c.type == "image"))
    path.write_bytes(png)
    preview = Image.open(io.BytesIO(png)).convert("RGB")
    score = score_pixels(f, paper, np.array(preview), header)
    score["mean_first_glyph_row_error_px"] = round(float(np.mean(errors)), 3)
    return preview, score


def score_pixels(f, paper, raster, header):
    assert raster.shape == paper.shape
    mask = np.any(raster != paper, axis=2)
    y, x = np.where(mask)
    outside = ((y < f.top(x, 0) - 34) | (y > f.top(x, 3) + 15)
               | (x < f.left - 14) | (x > f.right + 10))
    x0, y0, x1, y1 = header
    # Check inside each line's writing band, away from the adjacent line's descenders.
    # Ignore faint raster differences when establishing the presence of handwriting.
    delta = np.abs(raster[y, x].astype(np.int16) - paper[y, x])
    visible = (delta.max(axis=1) >= 8) & (x >= f.left) & (x <= f.right)
    by_row = []
    for row in range(len(TEXT.splitlines())):
        above_baseline = f.top(x, row) - y
        by_row.append(int(np.count_nonzero(
            visible & (above_baseline >= 0) & (above_baseline <= 0.65 * f.step))))
    return {
        "visible_ink_pixels_by_row": by_row,
        "ink_pixels": int(mask.sum()),
        "out_of_corridor_pixels": int(outside.sum()),
        "protected_print_changed_pixels": int(mask[y0:y1 + 1, x0:x1 + 1].sum()),
        "protected_region_pixels": (y1 - y0 + 1) * (x1 - x0 + 1),
    }


async def run_arm(args, f, source, paper, header, arm):
    prefix = args.out / f"{f.name}-{arm}"
    with tempfile.TemporaryDirectory(prefix="panache-photo-") as home:
        async with session(args, home) as client:
            events = []

            async def traced(tool, **params):
                safe_args = {k: Path(v).name if k == "paper_path" else v for k, v in params.items()}
                r = await call(client, tool, **params)
                data = r.structuredContent or {}
                events.append({"tool": tool, "args": safe_args,
                               "receipt": {k: data[k] for k in
                                           ("draft_id", "revision", "export_id", "pages")
                                           if k in data},
                               "content_types": [b.type for b in r.content]})
                return r

            seed = await traced("save_section", markdown=TEXT, paper_path=str(source),
                              paper_mode="photo", style={"seed": 3081, "font_size": 22,
                              "ink": "#48434a"}, **({"tex_packages": []} if args.no_tex_packages else {}))
            key = {"draft_id": seed.structuredContent["draft_id"], "revision": 1}
            preview, score = await inspect(traced, f, paper, header, key, prefix.with_suffix(".r1.png"))
            history = ["save", "layout", "image"]
            action = "keep"
            if arm == "preflight" and not passes(score):
                tuned = await traced("tune_handwriting", draft_id=key["draft_id"],
                                   expected_revision=1, paper_guides=approved_guides(f),
                                   preserve_local_adjustments=True, note="User-approved lower writing region.")
                key["revision"] = tuned.structuredContent["revision"]
                assert key["revision"] == 2
                preview, score = await inspect(traced, f, paper, header, key, prefix.with_suffix(".r2.png"))
                history += ["tune", "layout", "image"]
                action = "guide"
            passed = passes(score)
            publish = arm == "auto" or passed
            artifact_sha = None
            if publish:
                result = await traced("export_handwriting", **key, format="pdf")
                receipt = result.structuredContent
                assert receipt["pages"] == 1
                output = prefix.with_suffix(".first.pdf")
                output.write_bytes(Path(receipt["path"]).read_bytes())
                artifact_sha = sha256(output.read_bytes()).hexdigest()
                subprocess.run(["pdfimages", "-png", str(output), str(prefix)], check=True)
                assert Image.open(prefix.with_name(prefix.name + "-000.png")).convert("RGB").tobytes() == preview.tobytes()
                history.append("export")
            else:
                action = "stop"
                # Check the server's output directory too, not only tool history.
                assert not list((Path(home) / "exports").glob("*.pdf"))
            assert len(events) == len(history)
            prefix.with_suffix(".calls.jsonl").write_text(
                "\n".join(json.dumps(e, ensure_ascii=False) for e in events) + "\n", encoding="utf-8")
            return {"action": action, "calls": history, "call_count": len(events),
                    "published": publish, "first_pdf_pass": publish and passed,
                    "first_pdf_sha256": artifact_sha, **score}


async def run(args):
    args.out.mkdir(parents=True)
    rows = []
    for f in CASES:
        if args.case and f.name not in args.case:
            continue
        path = args.out / f"{f.name}-paper.png"
        paper, header = make_photo(f, path)
        row = {"name": f.name}
        for arm in ("auto", "preflight"):
            row[arm] = await run_arm(args, f, path, paper, header, arm)
        rows.append(row)
        print(json.dumps(row), flush=True)
    summary = {}
    for arm in ("auto", "preflight"):
        r = [x[arm] for x in rows]
        summary[arm] = {"first_pdf_pass": sum(x["first_pdf_pass"] for x in r),
                        "published": sum(x["published"] for x in r),
                        "stopped": sum(x["action"] == "stop" for x in r),
                        "calls": sum(x["call_count"] for x in r),
                        "ink_outside_on_published": sum(x["out_of_corridor_pixels"] for x in r if x["published"]),
                        "printed_fields_changed_on_published": sum(x["protected_print_changed_pixels"] for x in r if x["published"])}
    inputs = {"binary_sha256": sha256(args.binary.read_bytes()).hexdigest(),
              "worker_sha256": sha256(args.worker.read_bytes()).hexdigest(),
              "tex_packaging": "explicit empty" if args.no_tex_packages else "default"}
    (args.out / "results.json").write_text(
        json.dumps({"inputs": inputs, "summary": summary, "rows": rows}, indent=2) + "\n")
    print(json.dumps(summary), flush=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("binary", "worker", "fonts", "out"):
        parser.add_argument("--" + name, type=lambda p: Path(p).resolve(), required=True)
    parser.add_argument("--case", action="append", choices=[f.name for f in CASES],
                        help="Only run one or more named cases.")
    parser.add_argument("--no-tex-packages", action="store_true",
                        help="Use explicit empty list with a packaged legacy worker; only tests photo output.")
    asyncio.run(run(parser.parse_args()))
