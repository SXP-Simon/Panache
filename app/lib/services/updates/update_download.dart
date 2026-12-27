import 'dart:io';
import 'dart:math';
import 'dart:typed_data';

import 'package:crypto/crypto.dart';

import 'update_model.dart';

/// A package becomes visible only after complete length and digest verification.
Future<String> saveVerifiedUpdate({
  required Stream<List<int>> stream,
  required Directory root,
  required VerifiedPackage package,
  required DownloadCancellation cancellation,
  required void Function(int, int) progress,
}) async {
  cancellation.check();
  package.checkDownload();
  final asset = package.asset;
  final directory = await root.createTemp('download-');
  final partial = File('${directory.path}/${asset.name}.part');
  final destination = File('${directory.path}/${asset.name}');
  RandomAccessFile? sink;
  var success = false;
  try {
    sink = await partial.open(mode: FileMode.write);
    final response = stream.timeout(const Duration(seconds: 30));
    final payload = package.gzip == null
        ? response
        : _decodeApk(response, package, cancellation, progress);
    var written = 0;
    await for (final chunk in payload) {
      cancellation.check();
      written += chunk.length;
      if (written > asset.size) {
        throw const UpdateException(UpdateProblem.verification);
      }
      await sink.writeFrom(chunk);
      if (package.gzip == null) progress(written, asset.size);
    }
    await sink.flush();
    await sink.close();
    sink = null;
    cancellation.check();
    final saved = partial.openRead().map((chunk) {
      cancellation.check();
      return chunk;
    });
    if (written != asset.size ||
        (await sha256.bind(saved).first).toString() != package.sha256) {
      throw const UpdateException(UpdateProblem.verification);
    }
    cancellation.check();
    await partial.rename(destination.path);
    cancellation.check();
    success = true;
    return destination.path;
  } finally {
    try {
      await sink?.close();
    } catch (_) {
      /* Keep the original download/write error. */
    }
    if (!success) {
      try {
        if (await directory.exists()) await directory.delete(recursive: true);
      } on FileSystemException {
        // The private unfinished file is never offered to the installer.
      }
    }
  }
}

/// Inflate directly into the private APK file, with backpressure on every
/// output block. Never buffer the whole APK or save a second copy of it.
Stream<List<int>> _decodeApk(
  Stream<List<int>> response,
  VerifiedPackage package,
  DownloadCancellation cancellation,
  void Function(int, int) progress,
) async* {
  final transfer = package.gzip!;
  final expected = transfer.asset.size;
  final digest = _DigestSink();
  final hash = sha256.startChunkedConversion(digest);
  final filter = RawZLibFilter.inflateFilter(gzip: true);
  var received = 0;
  await for (final chunk in response) {
    cancellation.check();
    if (received + chunk.length > expected) {
      throw const UpdateException(UpdateProblem.verification);
    }
    _checkFrame(chunk, received, expected, package.asset.size);
    hash.add(chunk);
    const blockSize = 32 * 1024;
    for (var start = 0; start < chunk.length; start += blockSize) {
      cancellation.check();
      final end = min(start + blockSize, chunk.length);
      final block = chunk is Uint8List
          ? Uint8List.sublistView(chunk, start, end)
          : Uint8List.fromList(chunk.sublist(start, end));
      for (final bytes in _inflate(filter, block)) {
        yield bytes;
      }
    }
    received += chunk.length;
    progress(received, expected);
  }
  cancellation.check();
  hash.close();
  if (received != expected || digest.value.toString() != transfer.sha256) {
    throw const UpdateException(UpdateProblem.verification);
  }
  for (final bytes in _inflate(filter, null)) {
    yield bytes;
  }
}

// The platform decoder also accepts zlib data and incomplete trailers.
// Check gzip magic, DEFLATE and the little-endian ISIZE across chunk boundaries.
void _checkFrame(List<int> bytes, int offset, int total, int apkSize) {
  for (var i = offset; i < min(3, offset + bytes.length); i++) {
    if (bytes[i - offset] != const [0x1f, 0x8b, 8][i]) {
      throw const UpdateException(UpdateProblem.verification);
    }
  }
  final trailer = total - 4;
  for (var i = max(offset, trailer); i < offset + bytes.length; i++) {
    final expected = (apkSize >> (8 * (i - trailer))) & 0xff;
    if (bytes[i - offset] != expected) {
      throw const UpdateException(UpdateProblem.verification);
    }
  }
}

Iterable<List<int>> _inflate(RawZLibFilter filter, Uint8List? block) sync* {
  try {
    if (block != null) filter.process(block, 0, block.length);
    while (true) {
      final bytes = filter.processed(flush: block == null, end: block == null);
      if (bytes == null) break;
      yield bytes;
    }
  } catch (_) {
    throw const UpdateException(UpdateProblem.verification);
  }
}

class _DigestSink implements Sink<Digest> {
  late final Digest value;
  @override
  void add(Digest data) => value = data;
  @override
  void close() {}
}
