import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/writerstudio_project.dart';

import 'support/writerstudio_sample.dart';

void main() {
  test(
    'converts bottom-left coordinates and keeps pen lifts out of ink length',
    () async {
      final file = await WriterStudioProject.read(
        projectBytes(testPlot),
        testPlot,
      );
      final page = file.pages.single;
      expect(page.widthMm, 210);
      expect(page.heightMm, 297);
      expect(page.strokes.first, [10, 20, 13, 24]);
      expect(page.strokes.last, [13, 27, 20, 27]);
      expect(page.penDownMm, 12);
      expect(page.penUpMm, 3);
      expect(page.nearEdge, isFalse);
      expect(page.nativeStrokes, 1);
      expect(page.extraStrokes, 0);
      expect(page.strokeKinds, isNull);
    },
  );
  test(
    'honours requested source page and detects nib crossing an edge',
    () async {
      const spec = (
        widthMm: 148.0,
        penMm: .35,
        mode: 'centerline',
        compensation: 'light',
        page: 3,
      );
      final bytes = projectBytes(
        spec,
        change: (p) {
          p['doc']['objects'][0]['strokes'][0]['pts'][0][0] = 0;
          p.remove('metadata');
        },
      );
      final page = (await WriterStudioProject.read(bytes, spec)).pages.single;
      expect(page.number, 3);
      expect(page.nearEdge, isTrue);
      expect(page.nativeStrokes, isNull);
      expect(page.strokeKinds, isNull);
    },
  );
  test('one file may contain several distinct sheets', () async {
    const spec = (
      widthMm: 148.0,
      penMm: .35,
      mode: 'hybrid',
      compensation: 'light',
      page: null,
    );
    final bytes = projectBytes(
      spec,
      change: (p) {
        p['doc']['pages'][1]['page']['height'] = 320;
      },
    );
    final pages = (await WriterStudioProject.read(bytes, spec)).pages;
    expect(pages.map((x) => x.number), [1, 2]);
    expect(pages.last.strokes.first[1], 43);
    await expectLater(
      WriterStudioProject.read(bytes, spec, maxPages: 1),
      throwsFormatException,
    );
    await expectLater(
      WriterStudioProject.read(bytes, testPlot),
      throwsFormatException,
    );
  });
  test(
    'only a complete, ordered ASCII source map matching page totals is valid',
    () async {
      final doc = jsonDecode(utf8.decode(projectBytes(testPlot)));
      final stats = doc['metadata']['panache']['pages'].single;
      Future<WriterStudioProject> read(Object? kinds) {
        stats['stroke_kinds'] = kinds;
        return WriterStudioProject.read(utf8.encode(jsonEncode(doc)), testPlot);
      }

      final page = (await read('CN')).pages.single;
      expect(page.strokeKinds, [
        WriterStudioStrokeKind.centerline,
        WriterStudioStrokeKind.native,
      ]);
      for (final kinds in [
        null,
        false,
        42,
        ['C', 'N'],
        '',
        'C',
        'CNN',
        'CN ',
        'ＣN',
        'CN\n',
        'cN',
        'XN',
        'nc',
        'NN',
        'CC',
        'NE',
        'EC',
      ]) {
        await expectLater(
          read(kinds),
          throwsFormatException,
          reason: 'map: $kinds',
        );
      }
    },
  );

  test('limits individual pages and the overall file before drawing', () async {
    final crowded = projectBytes(
      testPlot,
      change: (p) {
        final strokes =
            p['doc']['objects'][0]['strokes'] as List<Map<String, Object>>;
        strokes.addAll(List.filled(24999, strokes.first));
        p.remove('metadata');
      },
    );
    await expectLater(
      WriterStudioProject.read(crowded, testPlot),
      throwsFormatException,
    );
    await expectLater(
      WriterStudioProject.read(Uint8List(24 * 1024 * 1024 + 1), testPlot),
      throwsFormatException,
    );
  });

  test('rejects an unsupported response before it can be saved', () async {
    for (final edit in <void Function(dynamic)>[
      (p) => p['format'] = 'zip',
      (p) => p['version'] = 2,
      (p) => p['machine'] = {},
      (p) => p['doc']['references'] = ['image.png'],
      (p) => p['doc']['machine'] = {},
      (p) => p['doc']['objects'][0]['source']['data']['file'] = 'ref.svg',
      (p) => p['doc']['objects'][0]['locked'] = true,
      (p) => p['metadata']['panache']['pages'][0]['pen_down_mm'] = 30,
      (p) => p['doc']['page']['width'] = 100,
      (p) => p['doc']['page']['margin'] = 10,
      (p) => p['doc']['objects'][0]['source']['kind'] = 'text',
      (p) => p['doc']['objects'][0]['visible'] = false,
      (p) => p['doc']['objects'][0]['transform'][0] = 2,
      (p) => p['doc']['objects'][0]['strokes'][0]['pts'][0][0] = 245,
      (p) => p['doc']['objects'][0]['strokes'][0]['pts'][0][1] = -1,
      (p) => p['doc']['objects'][0]['strokes'][0]['pts'].removeAt(1),
      (p) => p['doc']['objects'].clear(),
      (p) => p['metadata']['panache']['pages'][0]['page'] = 2,
      (p) => p['metadata']['panache']['pages'][0]['native_strokes'] = 3,
      (p) => p['metadata']['panache']['mode'] = 'centerline',
      (p) => p['metadata']['panache']['pen_mm'] = .5,
    ]) {
      await expectLater(
        WriterStudioProject.read(
          projectBytes(testPlot, change: edit),
          testPlot,
        ),
        throwsFormatException,
      );
    }
    await expectLater(
      WriterStudioProject.read(Uint8List.fromList([80, 75, 3, 4]), testPlot),
      throwsFormatException,
    );
  });
}
