// Run from Panache/app. Loads the public sample only. No device is required.
import 'dart:convert';
import 'dart:io';

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/settings.dart';
import 'package:handwriting_app/models/upload.dart';
import 'package:handwriting_app/models/writerstudio_project.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/mobile_api.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/services/workspace_documents.dart';

void main() {
  final folder = Directory(Platform.environment['A5_SAMPLE']!);
  File sample(String name) => File('${folder.path}/$name');
  const base = String.fromEnvironment('LIVE_API_BASE');
  const library = String.fromEnvironment('MOBILE_ENGINE_LIBRARY');
  test(
    'Rebuild all three A5 projects through Panache preset and text imports',
    () async {
      final overrides = HttpOverrides.current;
      addTearDown(() => HttpOverrides.global = overrides);
      HttpOverrides.global = null;
      expect(base.isNotEmpty || library.isNotEmpty, isTrue);
      if (Platform.environment['A5_NEW_PRESET'] == '1') {
        final settings = Settings()
          ..font = '神韵英子楷书.ttf'
          ..latinFont = 'patrick_hand'
          ..latinDigits = true
          ..latinScale = 107
          ..handDrawnTables = true
          ..transparentBackground = true
          ..underlined = false
          ..fullPreview = true;
        settings.values.addAll({
          'width': '1480',
          'height': '2100',
          'font_size': '70',
          'line_spacing': '124',
          'left_margin': '330',
          'right_margin': '155',
          'top_margin': '260',
          'bottom_margin': '160',
          'font_size_sigma': '0',
          'word_spacing_sigma': '1',
          'perturb_x_sigma': '1',
          'perturb_y_sigma': '1',
          'perturb_theta_sigma': '0.009',
          'strikethrough_probability': '0',
        });
        expect(settings.valid, isTrue);
        final out = sample('preset.json')..createSync(exclusive: true);
        out.writeAsStringSync(
          '${const JsonEncoder.withIndent('  ').convert(settings.toJson())}\n',
        );
      }
      Future<void> check(HandwritingApi api, String channel) async {
        final w = Workspace(api: api);
        addTearDown(w.dispose);
        await w.connect();
        expect(w.supportsWriterStudio, isTrue, reason: w.error);
        final documents = WorkspaceDocuments(w);
        Upload read(String name) =>
            Upload(name, sample(name).readAsBytesSync());
        documents.importPreset(read('preset.json'));
        expect(w.settings.valid, isTrue);
        expect(w.settings.font, '神韵英子楷书.ttf');
        expect(w.settings.latinFont, 'patrick_hand');
        expect(w.settings.latinScale, 107);
        expect(w.settings.handDrawnTables, isTrue);
        await documents.importText(read('input.txt'));
        expect(
          w.text.trimRight(),
          sample('input.txt').readAsStringSync().trimRight(),
        );
        for (final compensation in ['off', 'light', 'full']) {
          final bytes = await w.generateWriterStudio(
            widthMm: 148,
            penMm: .35,
            compensation: compensation,
            mode: 'hybrid',
            page: 1,
          );
          expect(bytes, isNotNull, reason: w.error);
          final project = await WriterStudioProject.read(bytes!, (
            widthMm: 148.0,
            penMm: .35,
            compensation: compensation,
            mode: 'hybrid',
            page: 1,
          ));
          expect(project.pages.single.nearEdge, isFalse);
          final same = listEquals(
            bytes,
            sample('$compensation.wsproj').readAsBytesSync(),
          );
          print(
            '$channel $compensation ${bytes.length} bytes, identical: $same',
          );
          expect(same, isTrue, reason: '$channel $compensation');
        }
      }

      if (base.isNotEmpty) await check(HandwritingApi(base), 'HTTP');
      if (library.isNotEmpty) {
        final root = await Directory.systemTemp.createTemp('plotter-a5-');
        addTearDown(() => root.delete(recursive: true));
        await check(
          await MobileHandwritingApi.open(
            dataDirectory: root.path,
            fontDirectory: Directory('../assets/font_assets').absolute.path,
            libraryPath: library,
          ),
          'FFI',
        );
      }
    },
    timeout: const Timeout(Duration(minutes: 10)),
  );
}
