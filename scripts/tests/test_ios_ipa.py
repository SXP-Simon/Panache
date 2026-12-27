"""Exercise iOS release packaging without requiring Xcode on the test host."""
import importlib.util
from pathlib import Path
import plistlib
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

SOURCE = Path(__file__).resolve().parents[1] / 'build-ios-ipa.py'
SPEC = importlib.util.spec_from_file_location('build_ios_ipa', SOURCE)
IPA = importlib.util.module_from_spec(SPEC)
with patch.object(sys, 'path', [str(SOURCE.parent), *sys.path]):
    SPEC.loader.exec_module(IPA)


class IosReleaseTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        root = Path(directory.name)
        self.bundle = root / 'Runner.app'
        self.output = root / 'dist/Panache-ios-unsigned.ipa'
        self.version = '1.30.2-preview.2'
        self.number = '1030001'
        self.start_patch(patch.object(IPA, 'ROOT', root))
        self.run_tool = self.start_patch(patch.object(IPA.subprocess, 'run'))
        self.start_patch(patch.object(IPA.subprocess, 'check_output', side_effect=self.xcode))
        self.exports = ['_handwriting_bridge_call', '_handwriting_bridge_free']
        self.platform = 'IOS'
        self.assets = self.bundle / 'Frameworks/App.framework/flutter_assets'
        files = {
            self.bundle / 'Info.plist': plistlib.dumps({
                'CFBundleIdentifier': IPA.BUNDLE_ID, 'CFBundleDisplayName': 'Panache',
                'CFBundleExecutable': 'Runner', 'CFBundleShortVersionString': '1.30.2',
                'CFBundleVersion': self.number, 'CFBundleSupportedPlatforms': ['iPhoneOS'],
                'CFBundleIcons': {'CFBundlePrimaryIcon': {}},
                'NSPhotoLibraryUsageDescription': 'photos', 'NSLocalNetworkUsageDescription': 'local',
            }),
            self.bundle / '_CodeSignature/CodeResources': b'adhoc',
            self.bundle / 'Runner': b'arm64',
            self.bundle / 'Assets.car': b'icons',
            self.assets / 'AssetManifest.bin': b'manifest',
            self.assets / 'NOTICES.Z': b'notices',
        }
        for name in ('App', 'Flutter', 'super_native_extensions'):
            files[self.bundle / 'Frameworks' / f'{name}.framework' / name] = b'arm64'
        for asset in ('font_assets/云.ttf', 'latin_fonts/Kalam.ttf', 'licenses/handright-NOTICE.txt'):
            files[root / 'assets' / asset] = b'shared'
            files[self.assets / 'packages/handwriting_assets' / asset] = b'shared'
        for path, data in files.items():
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        (self.bundle / 'Runner').chmod(0o755)

    def start_patch(self, mock):
        self.addCleanup(mock.stop)
        return mock.start()

    def xcode(self, args, **kwargs):
        if args[1] == 'lipo':
            return 'arm64\n'
        if args[1] == 'vtool':
            return f'    platform {self.platform}\n'
        self.assertEqual(args[1:3], ['nm', '-gUj'])
        if args[-1].name == 'Runner':
            return '\n'.join(self.exports)
        return ('_super_native_extensions_init_message_channel_context\n'
                '_super_native_extensions_stream_write\n_super_native_extensions_stream_close\n')

    def package(self):
        IPA.package_ipa(self.bundle, self.output, self.version, self.number)

    def test_build_preserves_prerelease_in_dart_and_rust(self):
        for version in ('1.30.2', self.version):
            IPA.build_app(version, self.number)
            call = self.run_tool.call_args
            self.assertIn('--build-name=1.30.2', call.args[0])
            self.assertIn('--build-number=' + self.number, call.args[0])
            self.assertIn('--dart-define=PANACHE_APP_VERSION=' + version, call.args[0])
            self.assertIn('--no-codesign', call.args[0])
            self.assertNotIn('--no-pub', call.args[0])
            self.assertEqual(call.kwargs['env']['FLUTTER_XCODE_HANDWRITING_BUILD_VERSION'], version)

    @unittest.skipIf(sys.platform == 'win32', 'IPA needs Unix executable permissions')
    def test_compressed_unsigned_payload_preserves_source(self):
        self.package()
        with zipfile.ZipFile(self.output) as ipa:
            self.assertTrue(all(p.startswith('Payload/Runner.app/') for p in ipa.namelist()))
            self.assertFalse(any('_CodeSignature' in p for p in ipa.namelist()))
            self.assertTrue(all(f.compress_type == zipfile.ZIP_DEFLATED for f in ipa.infolist()))
            for name in ('Runner', 'Frameworks/App.framework/App', 'Frameworks/Flutter.framework/Flutter'):
                self.assertTrue((ipa.getinfo(f'Payload/Runner.app/{name}').external_attr >> 16) & 0o111)
        self.assertFalse((self.bundle / 'Frameworks/App.framework/App').stat().st_mode & 0o111)
        self.assertTrue((self.bundle / '_CodeSignature/CodeResources').exists())

    @unittest.skipIf(sys.platform == 'win32', 'IPA needs Unix executable permissions')
    def test_rejects_rust_internals_but_allows_plugin_exports(self):
        self.exports.append('_OBJC_CLASS_$_Plugin')
        self.package()
        for symbol in ('__ZN15some_rust_crate17h21cb23e960feea32E', '__RNvCs1Y7DaGC1cwg_7___rustc10rust_panic'):
            self.exports.append(symbol)
            with self.assertRaisesRegex(ValueError, 'Rust implementation exports'):
                self.package()
            self.exports.pop()

    def test_rejects_profile_debug_files_and_stale_fonts(self):
        for path in ('embedded.mobileprovision', 'kernel_blob.bin', 'debug.symbols'):
            (self.bundle / path).touch()
            with self.assertRaisesRegex(ValueError, 'Unexpected file'):
                self.package()
            (self.bundle / path).unlink()
        (self.assets / 'packages/handwriting_assets/font_assets/云.ttf').write_bytes(b'changed')
        with self.assertRaisesRegex(ValueError, 'outdated Flutter font'):
            self.package()

    def test_rejects_simulator_and_missing_ffi_without_replacing_existing_archive(self):
        self.output.parent.mkdir()
        self.output.write_bytes(b'last-good')
        self.platform = 'IOSSIMULATOR'
        with self.assertRaisesRegex(ValueError, 'iOS device'):
            self.package()
        self.platform = 'IOS'
        self.exports.pop()
        with self.assertRaisesRegex(ValueError, '_handwriting_bridge_free'):
            self.package()
        self.assertEqual(self.output.read_bytes(), b'last-good')
