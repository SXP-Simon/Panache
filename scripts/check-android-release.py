"""Verify the native libraries in a universal or per-ABI Panache release APK."""
import sys
import zipfile


def check_native_libraries(path, abis):
    with zipfile.ZipFile(path) as apk:
        libraries = [e for e in apk.infolist() if e.filename.startswith('lib/') and e.filename.endswith('.so')]
        native = {e.filename.split('/')[1] for e in libraries}
        if native != set(abis):
            raise ValueError(f'Expected APK ABIs {abis}, got {native}')
        for abi in abis:
            for library in ('flutter', 'app', 'handwriting_bridge', 'super_native_extensions'):
                apk.getinfo(f'lib/{abi}/lib{library}.so')
        for entry in libraries:
            if entry.compress_type != zipfile.ZIP_DEFLATED or not entry.file_size:
                raise ValueError(f'Expected a compressed native library: {entry.filename}')


if __name__ == '__main__':
    check_native_libraries(sys.argv[1], sys.argv[2:])
