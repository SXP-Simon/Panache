import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/handwriting_profile.dart';
import 'package:handwriting_app/screens/handwriting/measurement_page.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/handwriting_measurement.dart';
import 'package:handwriting_app/services/workspace.dart';

import 'workspace_test.dart' show MemoryStorage;

class SampleApi extends HandwritingApi {
  SampleApi() : super('https://server.invalid');
  final requests = <Map<String, String>>[], previews = <Map<String, String>>[];
  final cancelled = <String>[];
  Completer<Map<String, dynamic>>? pending;
  Map<String, dynamic> reportData = {
    'version': 1,
    'mode': 'sheet',
    'measurements': {
      for (final k in [
        'aspect',
        'ink_fraction',
        'stroke_px',
        'vertical_tilt_deg',
        'horizontal_rise_deg',
        'baseline_sigma_px',
        'size_sigma_px',
        'pitch_y_px',
        'gap_px',
      ])
        k: 0.52,
    },
    'candidates': [
      for (final font in ['A.ttf', 'B.ttf'])
        {
          'font': font,
          'changes': <String, dynamic>{'font': font, 'ink': '#204060'},
        },
    ],
  };
  List<String> get fonts => [
    for (final item in reportData['candidates']) item['font'],
  ];
  @override
  Future<dynamic> getJson(String path) async => path == '/api/fonts_info'
      ? fonts
      : {
          'version': 'test',
          'capabilities': {'measure_handwriting': true},
        };
  @override
  Future<Map<String, dynamic>> measureHandwriting(
    Upload file,
    Map<String, String> fields,
  ) async {
    requests.add(fields);
    return pending?.future ?? reportData;
  }

  @override
  Future<void> cancelMeasurement(String id) async {
    cancelled.add(id);
  }

  @override
  Future<String> submit(
    Map<String, String> fields,
    Map<String, Upload> files, {
    String? taskId,
  }) async {
    expect(files, isEmpty);
    previews.add(fields);
    return fields['font_option']!;
  }

  @override
  Future<Map<String, dynamic>> status(String id) async => {
    'status': 'completed',
  };
  @override
  Future<List<Uint8List>> preview(String id) async => [
    base64Decode(
      'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk+A8AAQUBAScY42YAAAAASUVORK5CYII=',
    ),
  ];
}

void main() {
  late SampleApi api;
  Future<Workspace> open(WidgetTester tester, {required bool local}) async {
    api = SampleApi();
    final w = Workspace(
      api: api,
      managedBackend: local,
      storage: MemoryStorage(),
    )..text = 'private';
    w.settings.camera['camera_make'] = 'private';
    await w.initialize();
    addTearDown(w.dispose);
    tester.view.physicalSize = const Size(350, 830);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.reset);
    await tester.pumpWidget(
      MaterialApp(
        locale: const Locale('zh'),
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: MeasurementPage(
          workspace: w,
          pickImage: ({required camera}) async => Uint8List(4),
        ),
      ),
    );
    await tester.pumpAndSettle();
    return w;
  }

  test('both offline sheets follow the documented A4 grid', () {
    final reference = File('../docs/hand-profile.html')
        .readAsStringSync()
        .replaceAll('\r\n', '\n');
    final zh = File('assets/hand-profile.html')
        .readAsStringSync()
        .replaceAll('\r\n', '\n');
    final en = File('assets/hand-profile-en.html')
        .readAsStringSync()
        .replaceAll('\r\n', '\n');
    expect(zh, reference);
    for (final tag in ['style', 'table']) {
      String geometry(String sheet) => sheet
          .split('<$tag')
          .last
          .split('>')
          .skip(1)
          .join('>')
          .split('</$tag>')
          .first;
      expect(geometry(en), geometry(zh));
    }
  });

  testWidgets(
    'remote consent precedes analysis and preview, cancelling never uploads',
    (tester) async {
      await open(tester, local: false);
      await tester.tap(find.text('选择图片'));
      await tester.pumpAndSettle();
      expect(api.requests, isEmpty);
      await tester.tap(find.text('取消'));
      await tester.pumpAndSettle();
      expect(api.requests, isEmpty);
      expect(api.previews, isEmpty);
    },
  );

  testWidgets('cancelled notes cannot replace a later sample', (tester) async {
    await open(tester, local: true);
    expect(find.textContaining('A4'), findsOneWidget);
    api.pending = Completer();
    await tester.tap(find.text('日常笔记'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('选择图片'));
    await tester.pump();
    expect(find.textContaining('A4'), findsNothing);
    expect(api.requests.single['mode'], 'notes');
    await tester.tap(find.text('取消'));
    await tester.pump();
    expect(api.cancelled.single, api.requests.single['request_id']);
    api.pending!.complete(api.reportData);
    await tester.pumpAndSettle();
    expect(find.text('候选字体'), findsNothing);
    expect(api.previews, isEmpty);
  });

  testWidgets('switching candidates refreshes the isolated preview', (
    tester,
  ) async {
    final w = await open(tester, local: true);
    await tester.tap(find.text('选择图片'));
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(api.previews.single['font_option'], 'A.ttf');
    expect(api.previews.single.values, isNot(contains('private')));
    await tester.tap(find.byType(ChoiceChip).last);
    await tester.pump();
    await tester.pump(const Duration(milliseconds: 400));
    expect(api.previews.last['font_option'], 'B.ttf');
    expect(w.settings.font, 'A.ttf');
    expect(w.text, 'private');
    expect(w.profiles, isEmpty);
    await tester.pumpWidget(const SizedBox.shrink());
  });

  test('reject unknown fonts or replacement samples from a server', () {
    final api = SampleApi();
    final previous = HandwritingProfile.create('test', {'ink_opacity': 70});
    HandwritingMeasurement parse() => HandwritingMeasurement.parse(
      api.reportData,
      SampleSource.sheet,
      ['A.ttf', 'B.ttf'],
      'test',
      previous: previous,
    );
    expect(parse().candidates.first.changes['ink_opacity'], 70);
    api.reportData['candidates'][0]['changes'] = {
      'font': 'A.ttf',
      'hand_samples': {},
    };
    expect(parse, throwsFormatException);
  });
}
