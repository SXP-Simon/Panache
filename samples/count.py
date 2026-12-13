"""Run at the Panache repository root on b0e4f738. Only counts are exported."""
from collections import Counter
from pathlib import Path
import json
import re

files = [Path(p) for p in (
    'README.zh-CN.md', 'docs/math-support.md', 'crates/panache-mcp/README.md',
    'docs/document-import.md',
)]
files += sorted(Path('website/content/zh').rglob('*.md'))
counts = Counter(c for path in files for c in re.findall(r"[\u4e00-\u9fff]", path.read_text(encoding='utf8')))
total = sum(counts.values())
top = sorted(counts.items(), key=lambda item: (-item[1], item[0]))[:300]
summary = dict(revision='b0e4f738', files=[p.as_posix() for p in files],
               scope='U+4E00..U+9FFF, including Markdown source and metadata',
               total=total, distinct=len(counts),
               coverage={k: round(sum(n for c,n in top[:k])/total, 5) for k in (100,200,300)},
               counts=dict(top))
print(total, len(files), len(counts), summary['coverage'], top[:12])
Path(__file__).with_name('frequent.json').write_text(json.dumps(summary,ensure_ascii=False,indent=2),encoding='utf8')
