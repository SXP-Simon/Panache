"""Read a trusted pr-assets snapshot, by SHA-256 to avoid counting copies twice."""
import contextlib
import hashlib
import importlib.util
import io
import sys
from pathlib import Path

spec = importlib.util.spec_from_file_location("ws", Path(sys.argv[1]))
ws = importlib.util.module_from_spec(spec)
spec.loader.exec_module(ws)
root = Path(__file__).resolve().parents[1]
seen = set()
pages = 0
for path in sorted(root.rglob("*.wsproj")):
    digest = hashlib.sha256(path.read_bytes()).hexdigest()
    if digest in seen:
        continue
    seen.add(digest)
    with contextlib.redirect_stdout(io.StringIO()) as log:
        ws.check(path)
    count = len(log.getvalue().splitlines())
    print(count, digest, path.relative_to(root))
    pages += count
print(len(seen), "distinct projects,", pages, "pages verified")
