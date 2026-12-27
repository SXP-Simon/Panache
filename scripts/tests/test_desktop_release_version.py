"""Release overrides must reach both the Flutter command and bundled backend."""

import importlib.util
import os
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile
import tarfile


SOURCE = Path(__file__).resolve().parents[1] / "build-flutter-desktop.py"
SPEC = importlib.util.spec_from_file_location("desktop_build", SOURCE)
MODULE = importlib.util.module_from_spec(SPEC)
with patch.object(sys, 'path', [str(SOURCE.parent), *sys.path]):
    SPEC.loader.exec_module(MODULE)


def mcp_files(root, windows=False):
    files = {
        'target/release/panache-mcp' + ('.exe' if windows else ''): 'mcp',
        'app/web/prepare-text-worker.js': 'worker',
        'crates/panache-mcp/licenses/quickjs-MIT.txt': 'license',
    }
    for name, data in files.items():
        path = root / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(data)


def font_files(root, assets):
    for path in (root / 'assets/font_assets/云.ttf',
                 assets / 'packages/handwriting_assets/font_assets/%E4%BA%91.ttf'):
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(b'original font')


class DesktopReleaseVersionTest(unittest.TestCase):
    def test_linux_archive_keeps_permissions_markers_and_independent_helper(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            files = {
                'VERSION': '1.0.0\n', 'LICENSE': 'license',
                'crates/handwriting-core/NOTICE': 'notice',
                'crates/handwriting-core/licenses/license.txt': 'license',
                'assets/licenses/font.txt': 'font license',
                'target/release/handwriting-server': 'backend',
                'app/build/linux/x64/release/bundle/handwriting_app': 'app',
            }
            for name, value in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(value)
            mcp_files(root)
            font_files(root, root / 'app/build/linux/x64/release/bundle/data/flutter_assets')
            def fake_run(*arguments, **_kwargs):
                if 'compile' in arguments:
                    helper = root / 'target/panache-updater'
                    helper.write_text('helper')
                    helper.chmod(0o755)
            with patch.object(MODULE, 'ROOT', root), \
                 patch.object(MODULE.platform, 'system', return_value='Linux'), \
                 patch.object(MODULE.platform, 'machine', return_value='x86_64'), \
                 patch.object(MODULE, 'run', side_effect=fake_run), \
                 patch.dict(os.environ, {}, clear=True), \
                 patch('sys.argv', [str(SOURCE), '--version', '2.3.4', '--build-number', '12']):
                MODULE.main()
            with tarfile.open(root / 'target/desktop-package/linux/Panache-2.3.4-x86_64.tar.gz') as archive:
                marker = json.load(archive.extractfile('Panache/panache-install.json'))
                self.assertEqual(marker['platform'], 'linux-x64')
                self.assertEqual(marker['build_number'], 12)
                self.assertEqual(archive.extractfile('Panache/backend/panache-mcp').read(), b'mcp')
                self.assertEqual(archive.extractfile('Panache/backend/prepare-text-worker.js').read(), b'worker')
                self.assertEqual([name for name in archive.getnames() if name.endswith('.ttf')], [
                    'Panache/data/flutter_assets/packages/handwriting_assets/font_assets/%E4%BA%91.ttf',
                ])
                if os.name != 'nt':
                    self.assertEqual(archive.getmember('Panache/backend/panache-updater').mode & 0o111, 0o111)

    def test_override_is_used_by_archive_backend_and_flutter_without_source_mutation(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            files = {
                "VERSION": "1.34.0\n",
                "LICENSE": "project license",
                "crates/handwriting-core/NOTICE": "notice",
                "crates/handwriting-core/licenses/license.txt": "core license",
                "assets/licenses/font-license.txt": "font license",
                "target/release/handwriting-server.exe": "backend",
                "app/build/windows/x64/runner/Release/handwriting_app.exe": "app",
                "app/build/windows/x64/runner/Release/backend/stale.dat": "old backend",
            }
            for name, value in files.items():
                path = root / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(value, encoding="utf-8")
            mcp_files(root, windows=True)
            font_files(root, root / 'app/build/windows/x64/runner/Release/data/flutter_assets')
            sdk_bin = root / "Flutter SDK/bin"
            sdk_bin.mkdir(parents=True)
            flutter = str(sdk_bin / "flutter.bat")
            dart = sdk_bin / "dart.bat"
            dart.touch()
            commands = []

            def fake_run(*arguments, **_kwargs):
                self.assertEqual(os.environ["HANDWRITING_BUILD_VERSION"], "2.3.4")
                commands.append(arguments)
                if 'compile' in arguments:
                    (root / 'target/panache-updater.exe').write_text('independent updater')

            with patch.object(MODULE, "ROOT", root), \
                 patch.object(MODULE.platform, "system", return_value="Windows"), \
                 patch.object(MODULE.platform, "machine", return_value="AMD64"), \
                 patch.object(MODULE.shutil, "which", side_effect={"flutter": flutter}.get), \
                 patch.object(MODULE, "run", side_effect=fake_run), \
                 patch.object(MODULE, "brand_launcher") as brand, \
                 patch.dict(os.environ, {}, clear=True), \
                 patch("sys.argv", [str(SOURCE), "--version", "2.3.4", "--build-number", "2003004"]):
                MODULE.main()
            self.assertEqual((root / "VERSION").read_text(), "1.34.0\n")
            self.assertIn((sys.executable, str(root / "scripts/build-text-worker.py"), "--flutter", flutter), commands)
            self.assertIn((flutter, "pub", "get"), commands)
            self.assertIn((flutter, "build", "windows", "--release", "--build-name=2.3.4",
                           "--build-number=2003004"), commands)
            pub_get_tools = [Path(command[0]).resolve() for command in commands if command[1:] == ("pub", "get")]
            self.assertIn(dart.resolve(), pub_get_tools)
            archive = root / "target/desktop-package/windows/Panache-2.3.4-AMD64.zip"
            with zipfile.ZipFile(archive) as package:
                runtime = 'Panache/versions/2.3.4-2003004'
                self.assertNotIn(f"{runtime}/backend/stale.dat", package.namelist())
                self.assertEqual([name for name in package.namelist() if name.endswith('.ttf')], [
                    f'{runtime}/data/flutter_assets/packages/handwriting_assets/font_assets/%E4%BA%91.ttf',
                ])
                self.assertEqual(package.read(f"{runtime}/backend/VERSION"), b"2.3.4\n")
                self.assertIn("Panache/handwriting_app.exe", package.namelist())
                self.assertEqual(package.read('Panache/handwriting_app.exe'), b'independent updater')
                self.assertIn(f"{runtime}/backend/licenses/font-license.txt", package.namelist())
                self.assertIn(f"{runtime}/backend/panache-updater.exe", package.namelist())
                self.assertEqual(package.read(f"{runtime}/backend/panache-mcp.exe"), b'mcp')
                self.assertEqual(package.read(f"{runtime}/backend/prepare-text-worker.js"), b'worker')
                self.assertTrue(json.loads(package.read('Panache/panache-install.json'))['mcp_launcher'])
                active = json.loads(package.read('Panache/active.json'))
                self.assertEqual(active['runtime'], 'versions/2.3.4-2003004')
                self.assertEqual(package.read('Panache/active.json'), package.read('Panache/last-good.json'))
                self.assertEqual(json.loads(package.read(f'{runtime}/panache-install.json'))['platform'], 'windows-x64')
            brand.assert_called_once()
            self.assertTrue(any(command[-1] == '--self-check' and str(command[0]).endswith('handwriting_app.exe') for command in commands))

    def test_macos_selects_panache_app_even_if_a_stale_legacy_bundle_exists(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            products = root / "app/build/macos/Build/Products/Release"
            for name in ["HandwritingWeb", "Panache"]:
                binary = products / f"{name}.app/Contents/MacOS/{name}"
                binary.parent.mkdir(parents=True)
                binary.write_text(name)
            mcp_files(root)
            (root / 'target/panache-updater').write_text('updater')
            (products / 'Panache.app/Contents/Resources/backend').mkdir(parents=True)
            font_files(root, products / 'Panache.app/Contents/Frameworks/App.framework/Resources/flutter_assets')

            def fake_run(*args, **kwargs):
                if args[0] == 'ditto':
                    Path(args[-1]).touch()

            with patch.object(MODULE, "ROOT", root), \
                 patch.object(MODULE.platform, "system", return_value="Darwin"), \
                 patch.object(MODULE.platform, "machine", return_value="arm64"), \
                 patch.object(MODULE.subprocess, "check_output", return_value="arm64\n") as lipo, \
                 patch.object(MODULE, "run", side_effect=fake_run) as run, \
                 patch("sys.argv", [str(SOURCE), "--version", "2.3.4-preview.2"]):
                MODULE.main()
            output = root / "target/desktop-package/macos"
            self.assertTrue((output / "Panache.app/Contents/MacOS/Panache").is_file())
            self.assertEqual((output / "Panache.app/Contents/Resources/backend/panache-mcp").read_text(), "mcp")
            self.assertFalse((output / "HandwritingWeb.app").exists())
            self.assertIn(str(output / "Panache-2.3.4-preview.2-arm64.zip"), run.call_args.args)
            build = next(c for c in run.call_args_list if c.args[1:3] == ('build', 'macos'))
            self.assertIn('--build-name=2.3.4', build.args)
            self.assertIn('--dart-define=PANACHE_APP_VERSION=2.3.4-preview.2', build.args)
            self.assertEqual(build.kwargs['env']['FLUTTER_MACOS_ARM64_ONLY'], 'true')
            self.assertEqual(
                [Path(c.args[0][-1]).name for c in lipo.call_args_list],
                ['Panache', 'App', 'FlutterMacOS'],
            )

    def test_macos_rejects_universal_framework_before_signing(self):
        with patch.object(MODULE.subprocess, 'check_output', side_effect=['arm64', 'x86_64 arm64']), \
             patch.object(MODULE, 'run') as run:
            with self.assertRaisesRegex(ValueError, 'App.framework'):
                MODULE.archive_bundle(Path('Panache.app'), Path('out'), 'macos', '1.2.3')
            run.assert_not_called()

    def test_packaging_rejects_missing_or_stale_flutter_fonts(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            assets = root / 'web/assets'
            font_files(root, assets)
            font = assets / 'packages/handwriting_assets/font_assets/%E4%BA%91.ttf'
            font.write_bytes(b'different font')
            with self.assertRaisesRegex(ValueError, 'outdated'):
                MODULE.verify_fonts(root / 'assets/font_assets', assets)
            font.unlink()
            with self.assertRaisesRegex(ValueError, 'Missing'):
                MODULE.verify_fonts(root / 'assets/font_assets', assets)

    def test_invalid_release_inputs_fail_before_running_builds(self):
        for arguments in [["--version", "../../wrong"], ["--version", "1.2.3", "--build-number", "0"],
                          ["--version", "1.2.3", "--build-number", "2100000001"]]:
            with self.subTest(arguments=arguments), patch.object(MODULE, "run") as run, \
                 patch("sys.argv", [str(SOURCE), *arguments]):
                with self.assertRaises(SystemExit):
                    MODULE.main()
                run.assert_not_called()


if __name__ == "__main__":
    unittest.main()
