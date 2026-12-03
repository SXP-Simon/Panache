"""Build the bilingual project site. Run with --out pointing to an output directory."""
import argparse
import datetime
import hashlib
import json
import posixpath
import re
import shutil
from pathlib import Path

import markdown
from jinja2 import Environment, FileSystemLoader, StrictUndefined, select_autoescape
from markupsafe import Markup
from PIL import Image
from markdown.extensions.toc import slugify_unicode

SITE = Path(__file__).resolve().parent
ROOT = SITE.parent
REPO = "https://github.com/SXP-Simon/Panache"
PRESETS = ("iris", "celadon", "coral")
GUIDES = ("guide/getting-started", "guide/parameters", "guide/layout-markers",
          "guide/tex-packages", "guide/photo-paper", "guide/chinese-letter",
          "guide/preview-export", "guide/ai-client", "guide/faq", "desktop",
          "self-hosting/docker", "self-hosting/fonts-and-limits", "development",
          "architecture", "flutter-release", "changelog")
JOURNAL = ("journal", "journal/photo-homework", "journal/ink-on-paper",
           "journal/iris-and-ink", "journal/paper-studies")
FIGURES = ("panache-tex-library-38e655cee64f.webp", "panache-tex-editor-5526a6179c84.webp",
           "panache-tex-playground-7b04fb9a7eb5.webp")


def prepare_gallery(assets):
    names = {}
    for mode in ("light", "dark"):
        board, = (ROOT / "docs/assets/images").glob(f"panache-themes-{mode}-*.webp")
        with Image.open(board) as image:
            if image.size != (1332, 2772):
                raise ValueError(f"Unexpected theme board layout: {board}")
            for index, preset in enumerate(PRESETS):
                top = 99 + index * 924
                shot = image.crop((26, top, 1306, top + 800))
                name = f"{board.stem}-{preset}.webp"
                shot.save(assets / name, quality=91, method=4)
                names[f"{preset}-{mode}"] = name
    return names


def prepare_assets(assets):
    shutil.copytree(SITE / "static", assets, dirs_exist_ok=True)
    (assets / "support").mkdir(exist_ok=True)
    shutil.copyfile(ROOT / "app/assets/support/wechat-tip.jpg", assets / "support/wechat-tip.jpg")
    shutil.copyfile(ROOT / "app/assets/branding/panache.png", assets / "app-icon.png")
    revisions = {name: hashlib.sha256((assets / name).read_bytes()).hexdigest()[:12]
                 for name in ("atelier.css", "appearance.js", "studio.js", "tour.js", "app-icon.png")}
    shutil.copyfile(ROOT / "app/assets/fonts/PlayfairDisplay.ttf", assets / "PlayfairDisplay.ttf")
    shutil.copyfile(ROOT / "assets/licenses/PlayfairDisplay-OFL.txt", assets / "PlayfairDisplay-OFL.txt")
    gallery = prepare_gallery(assets)
    for name in ("panache-custom-background.webp", "panache-poem-banner.png",
                 "panache-showcase.webp", *FIGURES):
        shutil.copyfile(ROOT / "docs/assets/images" / name, assets / name)
    shutil.copytree(ROOT / "assets/examples", assets / "examples", dirs_exist_ok=True)
    return revisions, gallery


def load_articles(lang, assets):
    folder = SITE / "content" / lang
    articles = {p.relative_to(folder).with_suffix("").as_posix(): p.read_text(encoding="utf8")
                for p in folder.rglob("*.md")}
    titles = {key: value.splitlines()[0].removeprefix("# ") for key, value in articles.items()}
    if set(titles) != {*GUIDES, *JOURNAL}:
        raise ValueError(f"Incomplete navigation in {lang}")
    search_index = [{"route": key, "title": titles[key],
                     "text": " ".join(value.splitlines()[1:])}
                    for key, value in articles.items()]
    (assets / f"search-{lang}.json").write_text(
        json.dumps(search_index, ensure_ascii=False), encoding="utf8")
    titles["search"] = "Search" if lang == "en" else "搜索"
    return articles, titles


def render_language(out, templates, lang, revisions, gallery):
    articles, titles = load_articles(lang, out / "assets")
    for key in ("", "search", *articles):
        parts = ([lang] if lang == "en" else []) + ([key] if key else [])
        route = "/".join(parts)
        def link(target):
            return posixpath.relpath(target or ".", route or ".") + "/"
        def local(target):
            return link(("/".join((lang, target)).rstrip("/") if lang == "en" else target))
        def asset(filename):
            url = posixpath.relpath("assets/" + filename, route or ".")
            return url + "?v=" + revisions[filename] if filename in revisions else url
        content = ""
        if key in articles:
            source = "\n".join(articles[key].splitlines()[1:])
            source = re.sub(r"\]\(site:([\w/-]+)\)", lambda m: "](" + local(m[1]) + ")", source)
            source = re.sub(r"\]\(asset:([\w./-]+)\)", lambda m: "](" + asset(m[1]) + ")", source)
            content = markdown.markdown(source, extensions=["fenced_code", "tables", "toc"],
                                        extension_configs={"toc": {"slugify": slugify_unicode}})
        target = out / route / "index.html"
        target.parent.mkdir(parents=True, exist_ok=True)
        html = templates.get_template("page.html").render(
            key=key, lang=lang, en=lang == "en", titles=titles, guides=GUIDES,
            content=Markup(content), gallery=gallery, asset=asset, local=local,
            other=link(key if lang == "en" else "en/" + key), repo=REPO,
            year=datetime.date.today().year,
        )
        target.write_text(html, encoding="utf8")


def build(out):
    assets = out / "assets"
    revisions, gallery = prepare_assets(assets)
    templates = Environment(loader=FileSystemLoader(SITE / "templates"),
                            undefined=StrictUndefined, autoescape=select_autoescape())
    for lang in ("zh", "en"):
        render_language(out, templates, lang, revisions, gallery)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", type=Path, required=True)
    build(parser.parse_args().out)
