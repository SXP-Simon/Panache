"""Make an isolated probe from one Git revision and the evidence bundle."""
import argparse
from io import BytesIO
from pathlib import Path
import shutil
import subprocess
from zipfile import ZipFile

HERE = Path(__file__).resolve().parent

def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("source", type=Path, help="Panache Git checkout")
    parser.add_argument("revision")
    parser.add_argument("destination", type=Path, help="new directory")
    parser.add_argument("--native", action="store_true", help="add native Flutter runners")
    parser.add_argument("--flutter", default="flutter")
    args=parser.parse_args()
    app=args.destination.resolve()
    app.mkdir(parents=True, exist_ok=False)
    if args.native:
        subprocess.run([args.flutter,"create","--no-pub","--platforms=windows,android,ios",
                        "--project-name","handwriting_app",str(app)],check=True)
    archive=subprocess.check_output(["git","-C",str(args.source.resolve()),"archive","--format=zip",args.revision,"app/lib"])
    with ZipFile(BytesIO(archive)) as tree:
        for item in tree.infolist():
            if item.is_dir():
                continue
            target=app/Path(item.filename).relative_to("app")
            target.parent.mkdir(parents=True,exist_ok=True)
            target.write_bytes(tree.read(item))
    shutil.copy(HERE/"pubspec.yaml",app)
    lockfile = "native.lock" if args.native else "pubspec.lock"
    shutil.copy(HERE/lockfile, app/"pubspec.lock")
    (app/"web").mkdir(exist_ok=True)
    for file in ("index.html","gpu.js","flutter_bootstrap.js"):
        shutil.copy(HERE/file,app/"web")
    for file in ("drag_bench.dart","bench_hooks_web.dart","bench_hooks_native.dart"):
        shutil.copy(HERE/file,app/"lib")
    subprocess.run([args.flutter,"pub","get"],check=True,cwd=app)
if __name__=="__main__":
    main()
