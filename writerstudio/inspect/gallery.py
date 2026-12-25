"""Re-use the workbench test's own fake engine and UI driver. Feed it real files."""
from pathlib import Path
import sys
import subprocess
import os
from tempfile import TemporaryDirectory

source=Path(__file__).resolve().parent
app=Path(sys.argv[1]).resolve()/'app'
output=Path(sys.argv[2]).resolve()
output.mkdir(parents=True,exist_ok=True)
test=app/'test'/'writerstudio_dialog_test.dart'
helpers=test.read_text().split('void main() {',1)[0]
helpers=helpers.replace("'support/writerstudio_sample.dart'",repr((app/'test/support/writerstudio_sample.dart').as_uri()))
with TemporaryDirectory() as tmp:
    sample=Path(tmp)/'inspection_test.dart'
    sample.write_text(helpers+(source/'gallery.dart').read_text())
    subprocess.run(['flutter','test','--no-pub','--reporter','expanded',str(sample)],cwd=app,
                   env={**os.environ,'GALLERY':str(output),
                        'A5_SAMPLE':os.environ.get('A5_SAMPLE',str(source.parent/'a5')),
                        'ORIGINS':os.environ.get('ORIGINS',str(source.parent/'origins'))},check=True)
