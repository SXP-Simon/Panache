import 'dart:convert';
import 'dart:io';
import 'dart:typed_data';

import 'package:flutter/foundation.dart' show listEquals;
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/models/writerstudio_project.dart';
import 'package:handwriting_app/services/api.dart';
import 'package:handwriting_app/services/mobile_api.dart';
import 'package:handwriting_app/services/workspace.dart';

typedef _Projects = ({Uint8List whole, Uint8List page2, Uint8List moved});

void main() {
  const base = String.fromEnvironment('LIVE_API_BASE');
  const library = String.fromEnvironment('MOBILE_ENGINE_LIBRARY');
  test(
    'WriterStudio exports keep the same pages and fine positions over HTTP and FFI',
    () async {
      final overrides = HttpOverrides.current;
      addTearDown(() => HttpOverrides.global = overrides);
      HttpOverrides.global = null;
      _Projects? http;
      if (base.isNotEmpty) {
        http = await _exercise(HandwritingApi(base));
      }
      if (library.isNotEmpty) {
        final root = await Directory.systemTemp.createTemp('plotter-ffi-');
        addTearDown(() => root.delete(recursive: true));
        final mobile = await MobileHandwritingApi.open(
          dataDirectory: root.path,
          fontDirectory: Directory('../assets/font_assets').absolute.path,
          libraryPath: library,
        );
        final ffi = await _exercise(mobile);
        if (http != null) {
          expect(
            listEquals(ffi.whole, http.whole),
            isTrue,
            reason: 'whole document',
          );
          expect(listEquals(ffi.page2, http.page2), isTrue, reason: 'page 2');
          expect(
            listEquals(ffi.moved, http.moved),
            isTrue,
            reason: 'fine-tuned page 1',
          );
        }
      }
    },
    timeout: const Timeout(Duration(minutes: 5)),
    skip: base.isEmpty && library.isEmpty
        ? '设置 LIVE_API_BASE 或 MOBILE_ENGINE_LIBRARY 启用'
        : false,
  );
}

Future<_Projects> _exercise(HandwritingApi api) async {
  final w = Workspace(api: api);
  addTearDown(w.dispose);
  await w.connect();
  expect(w.supportsWriterStudio, isTrue, reason: w.error);
  w.text = '甲\n---\n实验记录 Lab 01\nR=(U)/(I)\n\n⟦ 甲 | 乙 ; ── ; 1 | 2 ⟧';
  w.settings
    ..font = '霞鹜文楷.ttf'
    ..fullPreview = true
    ..handDrawnTables = true
    ..latinFont = 'kalam'
    ..latinDigits = true
    ..hanThickness = -0.6
    ..latinThickness = -0.3
    ..digitThickness = 0.4;
  w.settings.values.addAll({
    'width': '740',
    'height': '1050',
    'font_size': '44',
    'line_spacing': '78',
    'left_margin': '82',
    'right_margin': '60',
    'top_margin': '80',
    'bottom_margin': '60',
    'strikethrough_probability': '0',
  });
  expect(await w.enterFineEdit(), isTrue, reason: w.error);
  expect(w.pages, hasLength(2));
  final paper = w.pages.first;
  final preview = w.previewTaskId;
  Future<Uint8List> export([int? page]) async {
    final bytes = await w.generateWriterStudio(
      widthMm: 148,
      penMm: .35,
      compensation: 'light',
      mode: 'hybrid',
      page: page,
    );
    expect(bytes, isNotNull, reason: w.error);
    expect(w.previewTaskId, preview);
    expect(w.pages.first, same(paper));
    expect(w.exportBytes, isNull);
    final previewFile = await WriterStudioProject.read(bytes!, (
      widthMm: 148.0,
      penMm: .35,
      compensation: 'light',
      mode: 'hybrid',
      page: page,
    ));
    expect(
      previewFile.pages.map((page) => page.number),
      page == null ? [1, 2] : [page],
    );
    for (final parsed in previewFile.pages) {
      expect(parsed.penDownMm, greaterThan(0));
      expect(parsed.nearEdge, isFalse);
    }
    return bytes;
  }

  final whole = await export();
  final project = jsonDecode(utf8.decode(whole));
  expect(project['format'], 'writerstudio-project');
  final pages = project['doc']['pages'] as List;
  expect(pages, hasLength(2));
  final stats = project['metadata']['panache'];
  expect(stats['mode'], 'hybrid');
  // Six grid lines and the fraction bar originate in Panache.
  expect(stats['pages'][1]['native_strokes'], greaterThanOrEqualTo(7));
  Iterable<dynamic> strokesOf(Map page) sync* {
    for (final object in page['objects'] as List) {
      yield* object['strokes'] as List;
    }
  }

  final strokes = strokesOf(pages[1]).toList();
  expect(strokes.map(jsonEncode).toSet(), hasLength(strokes.length));
  final page2 = await export(2);
  final second = jsonDecode(utf8.decode(page2));
  expect(second['doc']['objects'], pages[1]['objects']);
  expect(second['metadata']['panache']['pages'][0]['page'], 2);
  final fine = w.inkPages.first!.fine!;
  final shift = FineEdits.fromJson({
    'key': fine.key,
    'glyphs': [
      {
        'id': fine.glyphs.single.id,
        'dx': 50,
        'dy': 20,
        'scale': 100,
        'angle': 0,
        'opacity': 100,
      },
    ],
  });
  w.applyFineEdits(fine, shift.glyphs.values.toList());
  final movedBytes = await export(1);
  final moved = jsonDecode(utf8.decode(movedBytes));
  List<List<num>> points(Map page) => [
    for (final line in strokesOf(page))
      for (final point in line['pts'] as List) (point as List).cast<num>(),
  ];

  // 740 px span 148 mm. WriterStudio measures y from the bottom of the sheet.
  final before = points(pages[0]), after = points(moved['doc']);
  expect(before, isNotEmpty);
  expect(after, hasLength(before.length));
  for (var i = 0; i < before.length; i++) {
    expect(after[i][0] - before[i][0], closeTo(10, .01));
    expect(after[i][1] - before[i][1], closeTo(-4, .01));
  }
  return (whole: whole, page2: page2, moved: movedBytes);
}
