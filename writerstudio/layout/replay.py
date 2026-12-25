"""Repeat the two layouts using Panache's real dialog and its test workspace."""
import argparse
import os
from pathlib import Path
import subprocess
from tempfile import TemporaryDirectory

parser = argparse.ArgumentParser()
parser.add_argument("repository", type=Path)
parser.add_argument("output_directory", type=Path)
args = parser.parse_args()
source = Path(__file__).resolve().parent
app = args.repository.resolve() / "app"
out = args.output_directory.resolve()
out.mkdir(parents=True, exist_ok=True)
workspace = (app / "test/writerstudio_dialog_test.dart").read_text(encoding="utf-8")
setup = workspace.split("void main() {", 1)[0]
setup = setup.replace("'support/writerstudio_sample.dart'",
                      repr((app / "test/support/writerstudio_sample.dart").as_uri()))
# Fit two parent constraints in the same frame without changing the dialog.
setup = setup.replace("builder: (_) => WriterStudioDialog(", "builder: (_) => _MeasureTwice(")
assert setup.count("_MeasureTwice(") == 1
with TemporaryDirectory() as directory:
    test = Path(directory) / "dialog_same_frame_test.dart"
    preview = "import 'package:handwriting_app/widgets/writerstudio_preview.dart';\n"
    test.write_text(preview + setup + (source / "gallery.dart").read_text(encoding="utf-8"),
                    encoding="utf-8")
    env = dict(os.environ, LAYOUT_OUTPUT=str(out), LAYOUT_DATA=str(source / "fixtures"))
    subprocess.run(["flutter", "test", "--no-pub", "-r", "expanded", str(test)],
                   cwd=app, env=env, check=True)
