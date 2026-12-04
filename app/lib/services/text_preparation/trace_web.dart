import 'dart:convert';
import 'dart:developer';

Future<void> tracePreparation(
  String source, {
  String? prepared,
  Object? error,
}) async {
  if (const bool.fromEnvironment('PANACHE_TRACE_TEXT')) {
    log(
      jsonEncode({
        'source': source,
        'prepared': prepared,
        if (error != null) 'error': error.toString(),
      }),
      name: 'text_preparation',
    );
  }
}
