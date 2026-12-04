@TestOn('vm')
library;

import 'dart:convert';
import 'dart:io';

import 'package:flutter/services.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/services/text_preparation/trace_native.dart';

void main() {
  final binding = TestWidgetsFlutterBinding.ensureInitialized();
  test(
    'local preparation trace round-trips the input and result when enabled',
    () async {
      final dir = await Directory.systemTemp.createTemp('panache-trace-');
      const channel = MethodChannel('plugins.flutter.io/path_provider');
      binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, (
        call,
      ) async {
        expect(call.method, 'getApplicationSupportDirectory');
        return dir.path;
      });
      addTearDown(() async {
        binding.defaultBinaryMessenger.setMockMethodCallHandler(channel, null);
        await dir.delete(recursive: true);
      });

      const source =
          '设\n'
          r'\\[ \int x\\,dx \\]';
      const output = '设\n∫x dx';
      await tracePreparation(source, prepared: output);
      final file = File('${dir.path}/text-preparation.jsonl');
      if (const bool.fromEnvironment('PANACHE_TRACE_TEXT') ||
          Platform.environment['PANACHE_TRACE_TEXT'] == '1') {
        final json = jsonDecode((await file.readAsLines()).single) as Map;
        expect(json['source'], source);
        expect(json['prepared'], output);
      } else {
        expect(await file.exists(), isFalse);
      }
    },
  );
}
