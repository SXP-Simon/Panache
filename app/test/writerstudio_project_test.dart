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

  test('decodes optional preset_name and canonical guide metadata', () async {
    const guide = {
      'style': 'lines',
      'grid_x': 10.0,
      'grid_y': 10.0,
      'line_spacing': 12.0,
      'double_gap': 2.0,
      'top_margin': 30.0,
      'bottom_margin': 20.0,
      'left_margin': 15.0,
      'right_margin': 15.0,
      'baseline_offset': 0.0,
      'line_width': 1.2,
      'color': '',
      'rotation': 0,
    };
    final valid = projectBytes(
      testPlot,
      change: (p) {
        p['doc']['page']['preset_name'] = 'A4';
        p['doc']['page']['guide'] = guide;
      },
    );
    final page = (await WriterStudioProject.read(valid, testPlot)).pages.single;
    expect(page.presetName, 'A4');
    expect(page.guide?.style, 'lines');
    expect(page.guide?.lineSpacing, 12.0);
    for (final edit in <void Function(dynamic)>[
      (p) => p['doc']['page']['preset_name'] = 123,
      (p) => p['doc']['page']['guide'] = {...guide, 'style': 'invalid'},
      (p) => p['doc']['page']['guide'] = {...guide, 'line_spacing': 1.5},
      (p) => p['doc']['page']['guide'] = {...guide, 'rotation': 45},
      (p) => p['doc']['page']['guide'] = {...guide, 'color': 'red'},
      (p) => p['doc']['page']['guide'] = {...guide, 'unknown': 1},
    ]) {
      await expectLater(
        WriterStudioProject.read(
          projectBytes(testPlot, change: edit),
          testPlot,
        ),
        throwsFormatException,
      );
    }
  });

  test(
    'decodes multiple objects with double precision and exports 1:1 mm SVG',
    () async {
      final bytes = projectBytes(
        testPlot,
        change: (p) {
          p['doc']['objects'] = [
            {
              'name': 'Panache 1',
              'source': {'kind': 'static', 'data': {}},
              'visible': true,
              'locked': false,
              'transform': [1, 0, 0, 1, 0, 0],
              'strokes': [
                {
                  'closed': false,
                  'pts': [
                    [12.3456, 287.6544],
                    [15.3456, 283.6544],
                  ],
                },
              ],
            },
            {
              'name': 'Panache 2',
              'source': {'kind': 'static', 'data': {}},
              'visible': true,
              'locked': false,
              'transform': [1, 0, 0, 1, 0, 0],
              'strokes': [
                {
                  'closed': false,
                  'pts': [
                    [13, 270],
                    [20, 270],
                  ],
                },
              ],
            },
          ];
        },
      );
      final page = (await WriterStudioProject.read(
        bytes,
        testPlot,
      )).pages.single;
      expect(page.objectStrokeCounts, [1, 1]);
      final svg = page.toSvg(penMm: 0.35);
      expect(svg, contains('width="210mm" height="297mm" viewBox="0 0 210 297"'));
      expect(svg, contains('stroke-width="0.35"'));
      expect(svg, contains('<path id="panache-1" d="M12.3456 9.3456L15.3456 13.3456"/>'));
      expect(svg, contains('<path id="panache-2" d="M13 27L20 27"/>'));
      expect(() => page.toSvg(penMm: 0), throwsArgumentError);
    },
  );
}
