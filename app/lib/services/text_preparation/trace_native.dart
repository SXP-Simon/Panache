import 'dart:convert';
import 'dart:io';

import 'package:path_provider/path_provider.dart';

/// The native editor prepares text before handing it to HTTP or FFI.
Future<void> tracePreparation(
  String source, {
  String? prepared,
  Object? error,
}) async {
  if (!const bool.fromEnvironment('PANACHE_TRACE_TEXT') &&
      Platform.environment['PANACHE_TRACE_TEXT'] != '1') {
    return;
  }
  try {
    final dir = await getApplicationSupportDirectory();
    await dir.create(recursive: true);
    final file = File('${dir.path}/text-preparation.jsonl');
    final record = jsonEncode({
      'event': 'text_preparation',
      'time': DateTime.now().toUtc().toIso8601String(),
      'source': source,
      'prepared': prepared,
      if (error != null) 'error': error.toString(),
    });
    await file.writeAsString('$record\n', mode: FileMode.append);
  } catch (_) {
    // A diagnostic write must not interrupt preparation.
  }
}
