import 'dart:io';

import 'package:crypto/crypto.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/services/updates/update_download.dart';
import 'package:handwriting_app/services/updates/update_model.dart';

void main() {
  late Directory directory;
  final bytes = List.generate(65536, (index) => index % 256);
  VerifiedPackage package({
    int? size,
    String? hash,
    String name = 'Flutter-Panache-1.7.0-windows-x64.zip',
  }) => VerifiedPackage(
    ReleaseAsset(
      name,
      Uri.parse(
        'https://github.com/SXP-Simon/Panache/releases/download/v1.7.0/$name',
      ),
      size ?? bytes.length,
    ),
    hash ?? sha256.convert(bytes).toString(),
    1007000,
  );
  const apkName = 'Flutter-Panache-1.7.0-android-arm64-v8a.apk';
  final compressed = gzip.encode(bytes);
  VerifiedPackage apk({
    List<int>? transport,
    String? hash,
    String? gzipHash,
    int? size,
    int? gzipSize,
    Uri? url,
    String name = apkName,
  }) {
    final raw = package(name: name, hash: hash, size: size);
    final data = transport ?? compressed;
    return VerifiedPackage(
      raw.asset,
      raw.sha256,
      1009000,
      gzip: (
        asset: ReleaseAsset(
          '$name.gz',
          url ?? raw.asset.url.resolve('$name.gz'),
          gzipSize ?? data.length,
        ),
        sha256: gzipHash ?? sha256.convert(data).toString(),
      ),
    );
  }

  Future<String> saveApk(
    VerifiedPackage value, {
    Stream<List<int>>? input,
    DownloadCancellation? cancellation,
    void Function(int, int)? progress,
  }) => saveVerifiedUpdate(
    stream: input ?? Stream.value(compressed),
    root: directory,
    package: value,
    cancellation: cancellation ?? DownloadCancellation(),
    progress: progress ?? (_, _) {},
  );

  setUp(
    () async => directory = await Directory.systemTemp.createTemp(
      'panache-update-test-',
    ),
  );
  tearDown(() async {
    if (await directory.exists()) await directory.delete(recursive: true);
  });

  test(
    'gzip progress tracks network bytes and only the verified APK remains',
    () async {
      var received = 0;
      final path = await saveApk(
        apk(),
        input: Stream.fromIterable(compressed.map((byte) => [byte])),
        progress: (done, total) {
          expect(total, compressed.length);
          expect(done, ++received);
        },
      );
      expect(received, compressed.length);
      expect(File(path).uri.pathSegments.last, apkName);
      expect(await File(path).readAsBytes(), bytes);
      expect(await File(path).parent.list().length, 1);
    },
  );

  test(
    'gzip checks both sizes and hashes and only accepts the sibling APK asset',
    () async {
      for (final value in [
        apk(gzipSize: compressed.length + 1),
        apk(gzipSize: compressed.length - 1),
        apk(gzipHash: '0' * 64),
        apk(hash: '0' * 64),
        apk(size: bytes.length - 1),
        apk(size: bytes.length + 1),
        apk(url: Uri.parse('https://evil.example/$apkName.gz')),
        apk(url: apk().asset.url.resolve('../v1.8.0/$apkName.gz')),
        apk(name: 'Flutter-Panache-1.7.0-linux-x64.tar.gz'),
      ]) {
        await expectLater(
          saveApk(value),
          throwsA(_problem(UpdateProblem.verification)),
        );
        expect(await directory.list().length, 0);
      }
    },
  );

  test(
    'even checksummed broken gzip, zlib and oversized output fail closed',
    () async {
      final corrupt = compressed.toList();
      corrupt[corrupt.length - 8] ^= 0xff;
      final oversized = gzip.encode(List.filled(4 * 1024 * 1024, 0));
      // Forge the expected ISIZE to exercise the output bound during inflation.
      oversized.setRange(oversized.length - 4, oversized.length, [0, 0, 1, 0]);
      for (final data in [
        zlib.encode(bytes),
        compressed.sublist(0, compressed.length - 8),
        corrupt,
        oversized,
      ]) {
        await expectLater(
          saveApk(apk(transport: data), input: Stream.value(data)),
          throwsA(_problem(UpdateProblem.verification)),
        );
        expect(await directory.list().length, 0);
      }
    },
  );

  test('cancelling gzip in flight removes the partial APK', () async {
    final cancellation = DownloadCancellation();
    await expectLater(
      saveApk(
        apk(),
        input: Stream.fromIterable([
          compressed.sublist(0, 300),
          compressed.sublist(300),
        ]),
        cancellation: cancellation,
        progress: (_, _) => cancellation.cancel(),
      ),
      throwsA(_problem(UpdateProblem.cancelled)),
    );
    expect(await directory.list().length, 0);
  });
  test(
    'writes complete package atomically and reports real streamed progress',
    () async {
      final progress = <int>[];
      final result = await saveVerifiedUpdate(
        stream: Stream.fromIterable([
          bytes.sublist(0, 32000),
          bytes.sublist(32000),
        ]),
        root: directory,
        package: package(),
        cancellation: DownloadCancellation(),
        progress: (done, total) {
          progress.add(done);
          expect(total, bytes.length);
        },
      );
      expect(await File(result).readAsBytes(), bytes);
      expect(progress, [32000, bytes.length]);
      expect(
        await directory
            .list(recursive: true)
            .where((item) => item.path.endsWith('.part'))
            .length,
        0,
      );
    },
  );
  test('truncated oversized corrupted empty and unsafe packages leave no partial files', () async {
    for (final value in [
      package(size: bytes.length + 1),
      package(size: bytes.length - 1),
      package(hash: List.filled(64, '0').join()),
      package(size: 0),
      package(name: '../../other.zip'),
    ]) {
      await expectLater(
        saveVerifiedUpdate(
          stream: Stream.value(bytes),
          root: directory,
          package: value,
          cancellation: DownloadCancellation(),
          progress: (_, _) {},
        ),
        throwsA(
          isA<UpdateException>().having(
            (e) => e.problem,
            'problem',
            UpdateProblem.verification,
          ),
        ),
      );
      expect(await directory.list().length, 0);
    }
  });
  test('cancelled stream and network failures leave no installable or partial package', () async {
    final cancellation = DownloadCancellation();
    Stream<List<int>> chunks() async* {
      yield bytes.sublist(0, 100);
      cancellation.cancel();
      yield bytes.sublist(100);
    }

    await expectLater(
      saveVerifiedUpdate(
        stream: chunks(),
        root: directory,
        package: package(),
        cancellation: cancellation,
        progress: (_, _) {},
      ),
      throwsA(isA<UpdateException>()),
    );
    expect(await directory.list().length, 0);
    await expectLater(
      saveVerifiedUpdate(
        stream: Stream.error(const SocketException('offline')),
        root: directory,
        package: package(),
        cancellation: DownloadCancellation(),
        progress: (_, _) {},
      ),
      throwsA(isA<SocketException>()),
    );
    expect(await directory.list().length, 0);
  });
  test('cancelling at the final byte cannot publish a ready package', () async {
    final cancellation = DownloadCancellation();
    await expectLater(
      saveVerifiedUpdate(
        stream: Stream.value(bytes),
        root: directory,
        package: package(),
        cancellation: cancellation,
        progress: (_, _) => cancellation.cancel(),
      ),
      throwsA(isA<UpdateException>()),
    );
    expect(await directory.list().length, 0);
  });
  test(
    'concurrent downloads use separate private staging directories',
    () async {
      final paths = await Future.wait(
        List.generate(
          2,
          (_) => saveVerifiedUpdate(
            stream: Stream.value(bytes),
            root: directory,
            package: package(),
            cancellation: DownloadCancellation(),
            progress: (_, _) {},
          ),
        ),
      );
      expect(paths[0], isNot(paths[1]));
      expect(await File(paths[0]).readAsBytes(), bytes);
      expect(await File(paths[1]).readAsBytes(), bytes);
    },
  );
}

Matcher _problem(UpdateProblem problem) =>
    isA<UpdateException>().having((e) => e.problem, 'problem', problem);
