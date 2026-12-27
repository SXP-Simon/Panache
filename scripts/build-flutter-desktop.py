#!/usr/bin/env python3
"""2026-10-12：在当前平台构建含 Rust sidecar 的独立 Flutter 桌面包。"""
import argparse
import json
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys

from bundled_fonts import verify_fonts
from windows_launcher import brand_launcher

# 保留调用者选用的 ASCII junction，避免 Windows 原生构建工具重新落回中文路径。
ROOT = Path(__file__).absolute().parent.parent


def run(*args, cwd=ROOT, **options):
    subprocess.run(args, cwd=cwd, check=True, **options)


def write_json(path, value):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2) + '\n', encoding='utf-8')


def bundle_updater(bundle, backend, target, version, build, flutter):
    machine = platform.machine().lower()
    architecture = 'arm64' if machine in ('arm64', 'aarch64') else 'x64'
    suffix = f'{target}-{architecture}'
    if suffix not in {'windows-x64', 'linux-x64', 'macos-arm64'}:
        raise ValueError(f'Unsupported updater platform: {suffix}')
    dart = Path(flutter).resolve().parent / ('dart.bat' if target == 'windows' else 'dart')
    if not dart.is_file():
        dart = shutil.which('dart') or 'dart'
    helper = ROOT / 'target' / ('panache-updater.exe' if target == 'windows' else 'panache-updater')
    helper.parent.mkdir(parents=True, exist_ok=True)
    run(str(dart), 'pub', 'get', cwd=ROOT / 'app/updater')
    run(str(dart), 'compile', 'exe', 'bin/panache_updater.dart', '-o', str(helper), cwd=ROOT / 'app/updater')
    run(str(helper), '--self-check', capture_output=True, timeout=30)
    shutil.copy2(helper, backend / helper.name)
    marker = {
        'schema': 1, 'product': 'Panache', 'platform': suffix,
        'version': version, 'build_number': build,
        'layout': 'windows-versioned' if target == 'windows' else 'bundle',
        'executable': 'Contents/MacOS/Panache' if target == 'macos' else 'handwriting_app.exe' if target == 'windows' else 'handwriting_app',
    }
    marker_path = Path('Contents/Resources/panache-install.json') if target == 'macos' else Path('panache-install.json')
    write_json(bundle / marker_path, marker)
    if target == 'windows':
        install_windows_launcher(bundle, helper, version, build, marker)
    elif target == 'macos':
        run('codesign', '--force', '--sign', '-', str(backend / helper.name))


def install_windows_launcher(bundle, helper, version, build, marker):
    runtime_id = f'{version}-{build}'
    runtime = bundle.parent / f'.runtime-{runtime_id}'
    if runtime.exists():
        raise FileExistsError(runtime)
    bundle.rename(runtime)
    (bundle / 'versions').mkdir(parents=True)
    runtime.rename(bundle / 'versions' / runtime_id)
    launcher = bundle / 'handwriting_app.exe'
    shutil.copy2(helper, launcher)
    brand_launcher(bundle / 'versions' / runtime_id / 'handwriting_app.exe', launcher)
    # GUI 子系统没有控制台；显式提供管道供 Dart 自检写入 stdout。
    run(str(launcher), '--self-check', capture_output=True, timeout=30)
    write_json(bundle / 'panache-install.json', {**marker, 'mcp_launcher': True})
    pointer = {'schema': 1, 'product': 'Panache', 'version': version,
               'build_number': build, 'runtime': f'versions/{runtime_id}'}
    write_json(bundle / 'active.json', pointer)
    write_json(bundle / 'last-good.json', pointer)


def stage_desktop_bundle(output, target, version):
    if target == 'macos':
        # Xcode embeds the signed sidecar in the app bundle.
        source = ROOT / 'app/build/macos/Build/Products/Release/Panache.app'
        bundle = output / source.name
        shutil.copytree(source, bundle, symlinks=True)
        verify_fonts(ROOT / 'assets/font_assets', bundle / 'Contents/Frameworks/App.framework/Resources/flutter_assets')
        return bundle, bundle / 'Contents/Resources/backend'

    if target == 'windows':
        source = ROOT / 'app/build/windows/x64/runner/Release'
    else:
        arch = 'arm64' if platform.machine() in ('arm64', 'aarch64') else 'x64'
        source = ROOT / 'app/build/linux' / arch / 'release/bundle'
    bundle = output / 'Panache'
    # Rebuild backend from release inputs even when the Flutter build is incremental.
    shutil.copytree(source, bundle, symlinks=True,
                    ignore=lambda directory, names: {'backend'} if Path(directory) == source else set())
    backend = bundle / 'backend'
    backend.mkdir()
    binary = 'handwriting-server.exe' if target == 'windows' else 'handwriting-server'
    shutil.copy2(ROOT / 'target/release' / binary, backend / binary)
    verify_fonts(ROOT / 'assets/font_assets', bundle / 'data/flutter_assets')
    (backend / 'VERSION').write_text(f'{version}\n', encoding='utf-8', newline='\n')
    shutil.copy2(ROOT / 'LICENSE', backend / 'LICENSE')
    shutil.copy2(ROOT / 'crates/handwriting-core/NOTICE', backend / 'NOTICE')
    shutil.copytree(ROOT / 'crates/handwriting-core/licenses', backend / 'licenses')
    shutil.copytree(ROOT / 'assets/licenses', backend / 'licenses', dirs_exist_ok=True)
    return bundle, backend


def archive_bundle(bundle, output, target, version):
    if target == 'macos':
        # The Rust executables and updater only support Apple Silicon in this package.
        for relative in ('MacOS/Panache', 'Frameworks/App.framework/App',
                         'Frameworks/FlutterMacOS.framework/FlutterMacOS'):
            binary = bundle / 'Contents' / relative
            archs = subprocess.check_output(['xcrun', 'lipo', '-archs', str(binary)], text=True)
            if archs.split() != ['arm64']:
                raise ValueError(f'Expected arm64 only in {relative}, found {archs.strip()}')
        run('codesign', '--force', '--sign', '-', '--entitlements', str(ROOT / 'app/macos/Runner/Release.entitlements'), str(bundle))
        run('codesign', '--verify', '--deep', '--strict', str(bundle))
        archive = output / f'Panache-{version}-{platform.machine()}.zip'
        run('ditto', '-c', '-k', '--sequesterRsrc', '--keepParent', str(bundle), str(archive))
        return archive
    return shutil.make_archive(str(output / f'Panache-{version}-{platform.machine()}'), 'zip' if target == 'windows' else 'gztar', root_dir=output, base_dir=bundle.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--flutter', default=os.environ.get('FLUTTER', 'flutter'))
    parser.add_argument('--version', default=os.environ.get('HANDWRITING_BUILD_VERSION'))
    parser.add_argument('--build-number', default=os.environ.get('HANDWRITING_BUILD_NUMBER'))
    args = parser.parse_args()
    version = args.version or (ROOT / 'VERSION').read_text().strip()
    if not re.fullmatch(r'(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?', version):
        parser.error('Invalid release version')
    if args.build_number and (not args.build_number.isdecimal() or not 1 <= int(args.build_number) <= 2100000000):
        parser.error('Build number must be between 1 and 2100000000')
    os.environ['HANDWRITING_BUILD_VERSION'] = version
    flutter = os.path.abspath(shutil.which(args.flutter) or args.flutter)
    target = {'Darwin': 'macos', 'Windows': 'windows', 'Linux': 'linux'}[platform.system()]
    packages = ['-p', 'panache-mcp']
    if target != 'macos':
        packages.extend(['-p', 'handwriting-server'])
    run('cargo', 'build', '--locked', '--release', *packages)
    run(sys.executable, str(ROOT / 'scripts/build-text-worker.py'), '--flutter', flutter)
    run(flutter, 'pub', 'get', cwd=ROOT / 'app')
    build = int(args.build_number or 1)
    # Scope Flutter's architecture selection to packaging, leaving local builds alone.
    build_env = os.environ.copy()
    build_name = version
    defines = []
    if target == 'macos':
        build_env['FLUTTER_MACOS_ARM64_ONLY'] = 'true'
        # Apple bundle versions omit the prerelease suffix. Keep it for update checks.
        build_name = version.split('-')[0]
        defines.append(f'--dart-define=PANACHE_APP_VERSION={version}')
    run(flutter, 'build', target, '--release', f'--build-name={build_name}', f'--build-number={build}',
        *defines, cwd=ROOT / 'app', env=build_env)
    output = ROOT / 'target/desktop-package' / target
    if output.exists():
        shutil.rmtree(output)
    output.mkdir(parents=True)
    bundle, backend = stage_desktop_bundle(output, target, version)
    mcp = 'panache-mcp.exe' if target == 'windows' else 'panache-mcp'
    shutil.copy2(ROOT / 'target/release' / mcp, backend / mcp)
    shutil.copy2(ROOT / 'app/web/prepare-text-worker.js', backend / 'prepare-text-worker.js')
    shutil.copytree(ROOT / 'crates/panache-mcp/licenses', backend / 'licenses', dirs_exist_ok=True)
    if target == 'macos':
        run('codesign', '--force', '--sign', '-', str(backend / mcp))
    bundle_updater(bundle, backend, target, version, build, flutter)
    archive = archive_bundle(bundle, output, target, version)
    print(f'独立客户端：{bundle}\n分发包：{archive}（{Path(archive).stat().st_size:,} 字节）')


if __name__ == '__main__':
    sys.stdout.reconfigure(encoding='utf-8')
    sys.stderr.reconfigure(encoding='utf-8')
    main()
