#!/usr/bin/env python3
"""构建可自行签名的 Panache iOS 真机 IPA（需要 macOS 和 Xcode）。"""
import argparse
import filecmp
from fnmatch import fnmatchcase
import os
from pathlib import Path
import plistlib
import re
import shutil
import subprocess
import tempfile
import zipfile

from bundled_fonts import verify_fonts

ROOT = Path(__file__).resolve().parents[1]
BUNDLE_ID = 'io.github.sxpsimon.handwriting'
PRIVATE_SYMBOLS = ROOT / 'app/ios/Flutter/PrivateRustSymbols.txt'


def build_app(version, number):
    app = ROOT / 'app'
    # Apple 版本号只接受数字，Dart 更新检查和 Rust 引擎保留预发布后缀。
    subprocess.run(['flutter', 'pub', 'get', '--enforce-lockfile'], cwd=app, check=True)
    subprocess.run([
        'flutter', 'build', 'ios', '--release', '--no-codesign',
        f'--build-name={version.split("-")[0]}', f'--build-number={number}',
        f'--dart-define=PANACHE_APP_VERSION={version}', '--split-debug-info=build/symbols/ios',
    ], cwd=app, env=os.environ | {'FLUTTER_XCODE_HANDWRITING_BUILD_VERSION': version}, check=True)
    return app / 'build/ios/iphoneos/Runner.app'


def verify_assets(bundle, version, number):
    info = plistlib.loads((bundle / 'Info.plist').read_bytes())
    expected = {
        'CFBundleIdentifier': BUNDLE_ID, 'CFBundleDisplayName': 'Panache',
        'CFBundleExecutable': 'Runner', 'CFBundleShortVersionString': version.split('-')[0],
        'CFBundleVersion': number, 'CFBundleSupportedPlatforms': ['iPhoneOS'],
    }
    for key, value in expected.items():
        if info.get(key) != value:
            raise ValueError(f'Unexpected {key}: {info.get(key)!r}, expected {value!r}')
    for key in ('NSPhotoLibraryUsageDescription', 'NSLocalNetworkUsageDescription', 'CFBundleIcons'):
        if not info.get(key):
            raise ValueError(f'Missing {key}')
    assets = bundle / 'Frameworks/App.framework/flutter_assets'
    for path in (bundle / 'Assets.car', assets / 'AssetManifest.bin', assets / 'NOTICES.Z'):
        if not path.is_file() or not path.stat().st_size:
            raise ValueError(f'Missing iOS resource: {path}')
    verify_fonts(ROOT / 'assets/font_assets', assets)
    # Flutter 已将拉丁字体、项目和第三方许可放进共享资源，避免再复制一份。
    for directory in ('latin_fonts', 'licenses'):
        for source in (ROOT / 'assets' / directory).iterdir():
            if source.is_file() and not source.name.startswith('.'):
                target = assets / 'packages/handwriting_assets' / directory / source.name
                if not target.is_file() or not filecmp.cmp(source, target, shallow=False):
                    raise ValueError(f'Missing or outdated Flutter asset: {target}')


def prepare_binaries(bundle):
    frameworks = bundle / 'Frameworks'
    binaries = [bundle / 'Runner', *frameworks.glob('*.dylib')]
    binaries.extend(folder / folder.stem for folder in frameworks.glob('*.framework'))
    clipboard = frameworks / 'super_native_extensions.framework/super_native_extensions'
    expected_exports = {
        bundle / 'Runner': {'_handwriting_bridge_call', '_handwriting_bridge_free'},
        clipboard: {'_super_native_extensions_init_message_channel_context',
                    '_super_native_extensions_stream_write', '_super_native_extensions_stream_close'},
    }
    for name in ('App', 'Flutter', 'super_native_extensions'):
        if frameworks / f'{name}.framework' / name not in binaries:
            raise ValueError(f'Missing iOS framework: {name}')
    for binary in binaries:
        archs = subprocess.check_output(['xcrun', 'lipo', '-archs', binary], text=True)
        if archs.split() != ['arm64']:
            raise ValueError(f'Expected arm64 only in {binary}, found {archs.strip()}')
        # Xcode 和 Flutter 可能留下临时签名，仅修改打包副本。
        if subprocess.run(['codesign', '--display', binary], capture_output=True).returncode == 0:
            subprocess.run(['codesign', '--remove-signature', binary], check=True)
        if binary in expected_exports:
            subprocess.run(['xcrun', 'strip', '-x', binary], check=True)
            symbols = subprocess.check_output(['xcrun', 'nm', '-gUj', binary], text=True)
            exports = set(symbols.splitlines())
            missing = expected_exports[binary].difference(exports)
            if missing:
                raise ValueError(f'Missing Dart FFI exports in {binary}: {sorted(missing)}')
            if binary == bundle / 'Runner':
                for pattern in PRIVATE_SYMBOLS.read_text().splitlines():
                    if any(fnmatchcase(symbol, pattern) for symbol in exports):
                        raise ValueError(f'Unexpected Rust implementation exports: {pattern}')
        # Flutter can emit App.framework/App with mode 0644. Keep all bundle
        # executables runnable when the IPA is extracted by a signing tool.
        binary.chmod(binary.stat().st_mode | 0o111)
    platform = subprocess.check_output(['xcrun', 'vtool', '-show-build', bundle / 'Runner'], text=True)
    if not re.search(r'^\s*platform\s+IOS\s*$', platform, re.MULTILINE):
        raise ValueError('Expected an iOS device executable')
    for signature in bundle.rglob('_CodeSignature'):
        shutil.rmtree(signature)


def package_ipa(source, output, version, number):
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as staging:
        stage = Path(staging)
        bundle = stage / 'Payload/Runner.app'
        shutil.copytree(source, bundle, symlinks=True)
        for path in bundle.rglob('*'):
            if (path.is_symlink() or path.suffix in {'.mobileprovision', '.dSYM', '.symbols', '.a'}
                    or path.name in {'kernel_blob.bin', 'vm_snapshot_data', 'isolate_snapshot_data',
                                     'integration_test.framework'}):
                raise ValueError(f'Unexpected file in release app: {path}')
        verify_assets(bundle, version, number)
        prepare_binaries(bundle)
        archive = stage / 'unsigned.ipa'
        with zipfile.ZipFile(archive, 'w', zipfile.ZIP_DEFLATED, compresslevel=9) as ipa:
            for path in sorted(bundle.rglob('*')):
                if path.is_file() and path.name != '.DS_Store':
                    ipa.write(path, path.relative_to(stage))
        with zipfile.ZipFile(archive) as ipa:
            runner = ipa.getinfo('Payload/Runner.app/Runner')
            if not (runner.external_attr >> 16) & 0o111 or ipa.testzip() is not None:
                raise ValueError('Corrupt IPA or non-executable Runner')
        archive.replace(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--version', required=True)
    parser.add_argument('--build-number', required=True)
    parser.add_argument('--output', required=True, type=Path)
    args = parser.parse_args()
    if not re.fullmatch(r'(?:0|[1-9][0-9]*)(?:\.(?:0|[1-9][0-9]*)){2}(?:-[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?', args.version):
        parser.error('Invalid release version')
    if not re.fullmatch(r'[1-9][0-9]*', args.build_number) or args.output.suffix != '.ipa':
        parser.error('Expected a positive build number and an .ipa output path')
    source = build_app(args.version, args.build_number)
    package_ipa(source, args.output, args.version, args.build_number)
    print(f'Unsigned iOS IPA: {args.output} ({args.output.stat().st_size:,} bytes)')


if __name__ == '__main__':
    main()
