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

  test('exports offline GRBL G-code for Z-axis and SG90 servo lift', () async {
    final file = await WriterStudioProject.read(projectBytes(testPlot), testPlot);
    final page = file.pages.single;
    final zGcode = page.toGcode(penMm: 0.35);
    expect(zGcode, contains('; Bounds: '));
    expect(zGcode, contains('; Est. time: '));
    expect(zGcode, contains('G21\nG90\nG0 Z3\n'));
    expect(zGcode, contains('G0 X10 Y277\nG1 Z0 F600\n'));
    expect(zGcode, contains('G1 X13 Y273 F1800\n'));
    expect(zGcode, endsWith('G0 Z3\nG0 X0 Y0\nM2\n'));
    expect(zGcode, isNot(contains('-0')));
    expect(zGcode.split('\n').every((line) => line.length < 72), isTrue);

    final frameGcode = page.toFramingGcode(penMm: 0.35);
    expect(frameGcode, contains('; Pen-up dry-run framing rectangle'));
    expect(frameGcode, isNot(contains('G1 Z')));
    expect(frameGcode.split('\n').every((line) => line.length < 72), isTrue);
    expect(page.estimatedSeconds(), greaterThan(0));
    expect(page.inkBboxMm, isNotNull);

    final servoGcode = page.toGcode(penMm: 0.35, servo: true);
    expect(servoGcode, contains('M3 S30\nG4 P0.12\n'));
    expect(servoGcode, contains('M3 S90\nG4 P0.12\n'));
    expect(servoGcode, endsWith('M3 S30\nG4 P0.12\nG0 X0 Y0\nM5\nM2\n'));
    expect(servoGcode.split('\n').every((line) => line.length < 72), isTrue);
    expect(() => page.toGcode(penMm: 2.5), throwsArgumentError);

    final hpgl = page.toHpgl(penMm: 0.35);
    expect(hpgl, startsWith('IN;\nSP1;\n'));
    expect(hpgl, endsWith('PU0,0;\nSP0;\n'));
    expect(hpgl, contains('PU400,11080;\nPD520,10920;\n'));
    expect(hpgl, isNot(contains('-0')));
    expect(
      hpgl.split('\n').where((l) => l.isNotEmpty).every((l) => l.length < 72 && l.endsWith(';')),
      isTrue,
    );
    expect(() => page.toHpgl(penMm: 0.05), throwsArgumentError);
  });

  test('exports vendor-neutral panache-plotter v1 JSON in top-left mm', () async {
    const spec = (
      widthMm: 148.0,
      penMm: 0.35,
      mode: 'hybrid',
      compensation: 'light',
      page: null,
    );
    final file = await WriterStudioProject.read(projectBytes(spec), spec);
    final decoded = jsonDecode(
      file.toPlotterJson(penMm: 0.35, mode: 'hybrid', compensation: 'light'),
    ) as Map<String, dynamic>;
    expect(decoded['format'], 'panache-plotter');
    expect(decoded['version'], 1);
    expect(decoded['units'], 'mm');
    expect(decoded['origin'], 'top_left');
    final pages = decoded['pages'] as List;
    expect(pages, hasLength(2));
    final first = pages.first as Map<String, dynamic>;
    expect(first['stats']['strokes'], 2);
    expect(first['stats']['air_travel_mm'], 3);
    expect(first['stats']['ink_bbox_mm'], [10, 20, 20, 27]);
    expect(first['stats']['estimated_seconds'], greaterThan(0));
    expect(first['guide']['reference_only'], isTrue);
    expect(first['pens'], [
      {'index': 1, 'color': '#162f45', 'strokes': 2},
    ]);
    final block = (first['blocks'] as List).single as Map<String, dynamic>;
    expect(block['bbox_mm'], [10, 20, 20, 27]);
    final stroke = (block['strokes'] as List).first as Map<String, dynamic>;
    expect(stroke['color'], '#162f45');
    expect(stroke['pen_index'], 1);
    expect(stroke['pts'].first, [10, 20]);
    expect(stroke['pressure'], [0.88, 0.82]);

    final subdivided = jsonDecode(
      file.toPlotterJson(
        penMm: 0.35,
        mode: 'hybrid',
        compensation: 'light',
        maxSegmentMm: 1.0,
      ),
    ) as Map<String, dynamic>;
    expect(subdivided['max_segment_mm'], 1);
    final subStroke =
        (((subdivided['pages'] as List).first['blocks'] as List).single['strokes'] as List).first
            as Map<String, dynamic>;
    final subPts = subStroke['pts'] as List;
    final subPress = (subStroke['pressure'] as List).cast<num>();
    expect(subPts.length, greaterThan(4));
    expect(subPress.length, subPts.length);
    expect(subPress.first, closeTo(0.88, 1e-3));
    expect(subPress.last, closeTo(0.82, 1e-3));
    expect(subPress[1], lessThan(subPress.first));
    for (final bad in [0.05, 51.0, double.nan, double.infinity]) {
      expect(
        () => file.toPlotterJson(
          penMm: 0.35,
          mode: 'hybrid',
          compensation: 'light',
          maxSegmentMm: bad,
        ),
        throwsArgumentError,
      );
    }

    const singleSpec = (
      widthMm: 148.0,
      penMm: 0.35,
      mode: 'hybrid',
      compensation: 'off',
      page: 1,
    );
    await expectLater(
      WriterStudioProject.read(
        projectBytes(
          singleSpec,
          change: (p) {
            p['doc']['objects'] = <dynamic>[];
            p.remove('metadata');
          },
        ),
        singleSpec,
      ),
      throwsFormatException,
    );

    final curveFile = await WriterStudioProject.read(
      projectBytes(
        singleSpec,
        change: (p) {
          p['doc']['objects'][0]['strokes'] = [
            {
              'closed': false,
              'pts': [
                [10, 10],
                [12, 10],
                [14, 10],
                [16, 10],
                [18, 10],
                [20, 10],
              ],
            },
            {
              'closed': false,
              'pts': [
                [30, 10],
                [35, 10],
                [35, 15],
                [30, 15],
                [30, 10],
              ],
            },
          ];
          p.remove('metadata');
        },
      ),
      singleSpec,
    );
    final curveJson = jsonDecode(
      curveFile.toPlotterJson(penMm: 0.35, mode: 'hybrid', compensation: 'off'),
    ) as Map<String, dynamic>;
    final curveStrokes =
        (((curveJson['pages'] as List).first['blocks'] as List).single['strokes'] as List);
    final openPress = (curveStrokes[0]['pressure'] as List).cast<num>();
    expect(openPress.first, closeTo(0.68, 1e-3));
    expect(openPress[2], greaterThan(0.9));
    expect(openPress.last, closeTo(0.58, 1e-3));
    final closedPress = (curveStrokes[1]['pressure'] as List).cast<num>();
    expect(closedPress.every((v) => v == 0.9), isTrue);
  });

  test('builds 4-block calibrationBytes matching Rust invariants across sizes', () async {
    for (final (w, h, preset) in [
      (148.0, 210.0, 'A5'),
      (80.0, 80.0, null),
      (100.0, 148.0, '明信片 100×148'),
    ]) {
      final bytes = WriterStudioProject.calibrationBytes(
        widthMm: w,
        heightMm: h,
        penMm: 0.35,
      );
      final req = (
        widthMm: w,
        penMm: 0.35,
        mode: 'hybrid',
        compensation: 'off',
        page: 1,
      );
      final proj = await WriterStudioProject.read(bytes, req);
      final page = proj.pages.single;
      expect(page.objectStrokeCounts, hasLength(4));
      expect(page.nativeStrokes, page.strokes.length);
      expect(page.presetName, preset);
      expect(page.guide?.style, 'none');

      var offset = 0;
      final bands = <(double, double)>[];
      for (final count in page.objectStrokeCounts) {
        var minY = double.infinity;
        var maxY = double.negativeInfinity;
        for (final line in page.strokes.sublist(offset, offset + count)) {
          for (var i = 0; i + 1 < line.length; i += 2) {
            expect(line[i], inInclusiveRange(0.0, w));
            expect(line[i + 1], inInclusiveRange(0.0, h));
            if (line[i + 1] < minY) minY = line[i + 1];
            if (line[i + 1] > maxY) maxY = line[i + 1];
          }
        }
        bands.add((minY, maxY));
        offset += count;
      }
      // Top-left Y increases downward across the 4 strictly disjoint bands.
      for (var i = 1; i < bands.length; i++) {
        expect(bands[i - 1].$2, lessThan(bands[i].$1));
      }
    }
    expect(
      () => WriterStudioProject.calibrationBytes(widthMm: 50, heightMm: 100, penMm: 0.35),
      throwsArgumentError,
    );
  });

  test('mergeGapMm chains micro-gaps in Dart G-code and HP-GL while keeping 0 byte-identical', () async {
    final bytes = projectBytes(
      testPlot,
      change: (root) {
        final obj = (root['doc']['objects'] as List).single as Map<String, dynamic>;
        obj['strokes'] = [
          {
            'closed': false,
            'pts': [
              [10, 20],
              [20, 20],
            ],
          },
          {
            'closed': false,
            'pts': [
              [20.15, 20],
              [20.15, 10],
            ],
          },
        ];
        root['metadata']['panache']['pages'] = [
          <String, dynamic>{
            'page': 1,
            'strokes': 2,
            'native_strokes': 0,
            'extra_strokes': 0,
            'pen_down_mm': 20.0,
            'stroke_kinds': 'CC',
          },
        ];
      },
    );
    final page = (await WriterStudioProject.read(bytes, testPlot)).pages.single;
    final baseG = page.toGcode(penMm: 0.35);
    expect(page.toGcode(penMm: 0.35, mergeGapMm: 0), baseG);
    final mergedG = page.toGcode(penMm: 0.35, mergeGapMm: 0.2);
    expect('G0 Z3\n'.allMatches(mergedG).length, lessThan('G0 Z3\n'.allMatches(baseG).length));
    expect(page.estimatedSeconds(mergeGapMm: 0.2), lessThan(page.estimatedSeconds()));
    expect(mergedG.split('\n').every((l) => l.length < 72), isTrue);

    final baseH = page.toHpgl(penMm: 0.35);
    final mergedH = page.toHpgl(penMm: 0.35, mergeGapMm: 0.2);
    expect('PU'.allMatches(mergedH).length, lessThan('PU'.allMatches(baseH).length));
    expect(
      mergedH.split('\n').where((l) => l.isNotEmpty).every((l) => l.length < 72 && l.endsWith(';')),
      isTrue,
    );
    expect(() => page.toGcode(penMm: 0.35, mergeGapMm: 1.5), throwsArgumentError);
    expect(() => page.toHpgl(penMm: 0.35, mergeGapMm: -0.1), throwsArgumentError);
  });

  test('decodes optional per-point widths only in pressure mode', () async {
    const pressureReq = (
      widthMm: 210.0,
      penMm: 0.35,
      mode: 'hybrid',
      compensation: 'pressure',
      page: 1,
    );
    final valid = projectBytes(
      pressureReq,
      change: (p) {
        p['doc']['objects'][0]['strokes'][0]['widths'] = [0.22, 0.85];
      },
    );
    final page = (await WriterStudioProject.read(
      valid,
      pressureReq,
    )).pages.single;
    expect(page.strokeWidths[0], [0.22, 0.85]);
    expect(page.strokeWidths[1], isNull);

    // 非 pressure 模式不得携带 widths，pressure 模式不得有 extra_strokes。
    await expectLater(
      WriterStudioProject.read(
        projectBytes(
          testPlot,
          change: (p) {
            p['doc']['objects'][0]['strokes'][0]['widths'] = [0.22, 0.85];
          },
        ),
        testPlot,
      ),
      throwsFormatException,
    );
    // 无 metadata 时仍须按 request.compensation 拒绝非 pressure 模式携带 widths。
    await expectLater(
      WriterStudioProject.read(
        projectBytes(
          testPlot,
          change: (p) {
            p.remove('metadata');
            p['doc']['objects'][0]['strokes'][0]['widths'] = [0.22, 0.85];
          },
        ),
        testPlot,
      ),
      throwsFormatException,
    );
    // pressure 模式下非中心线笔画（'N'）不得携带 widths。
    await expectLater(
      WriterStudioProject.read(
        projectBytes(
          pressureReq,
          change: (p) {
            p['doc']['objects'][0]['strokes'][1]['widths'] = [0.35, 0.35];
            p['metadata']['panache']['pages'][0]['stroke_kinds'] = 'CN';
          },
        ),
        pressureReq,
      ),
      throwsFormatException,
    );
    await expectLater(
      WriterStudioProject.read(
        projectBytes(
          pressureReq,
          change: (p) {
            p['metadata']['panache']['pages'][0]['extra_strokes'] = 1;
          },
        ),
        pressureReq,
      ),
      throwsFormatException,
    );
    for (final badW in <Object?>[
      [0.3],
      [0.3, 0.0],
      [0.3, -0.1],
      [0.3, 21.0],
      [0.3, 'wide'],
      '0.3',
    ]) {
      await expectLater(
        WriterStudioProject.read(
          projectBytes(
            pressureReq,
            change: (p) {
              p['doc']['objects'][0]['strokes'][0]['widths'] = badW;
            },
          ),
          pressureReq,
        ),
        throwsFormatException,
      );
    }
  });

  test('exports widths_mm in toPlotterJson and interpolates on maxSegmentMm', () async {
    const pressureReq = (
      widthMm: 210.0,
      penMm: 0.35,
      mode: 'hybrid',
      compensation: 'pressure',
      page: 1,
    );
    final raw = projectBytes(
      pressureReq,
      change: (p) {
        p['doc']['objects'][0]['strokes'][0]['widths'] = [0.2, 0.9];
        p['doc']['objects'][0]['strokes'][1]['pts'] = [
          [10.0, 20.0],
          [14.0, 20.0],
        ];
        p['metadata']['panache']['pages'][0]['stroke_kinds'] = 'CN';
        p['metadata']['panache']['pages'][0]['pen_down_mm'] = 9.0;
      },
    );
    final proj = await WriterStudioProject.read(raw, pressureReq);
    final doc = jsonDecode(
      proj.toPlotterJson(penMm: 0.35, mode: 'hybrid', compensation: 'pressure'),
    ) as Map<String, dynamic>;
    final strokes = (doc['pages'][0]['blocks'][0]['strokes'] as List).cast<Map<String, dynamic>>();
    expect(strokes[0]['kind'], 'centerline');
    expect(strokes[0]['widths_mm'], [0.2, 0.9]);
    expect(strokes[1]['kind'], 'native');
    expect(strokes[1].containsKey('widths_mm'), isFalse);

    final subDoc = jsonDecode(
      proj.toPlotterJson(
        penMm: 0.35,
        mode: 'hybrid',
        compensation: 'pressure',
        maxSegmentMm: 0.5,
      ),
    ) as Map<String, dynamic>;
    final sub0 = subDoc['pages'][0]['blocks'][0]['strokes'][0] as Map<String, dynamic>;
    final pts = sub0['pts'] as List;
    final ws = sub0['widths_mm'] as List;
    expect(ws.length, pts.length);
    expect(ws.length, greaterThan(2));
    expect(ws.first, 0.2);
    expect(ws.last, 0.9);

    final offDoc = jsonDecode(
      proj.toPlotterJson(penMm: 0.35, mode: 'hybrid', compensation: 'off'),
    ) as Map<String, dynamic>;
    final off0 = offDoc['pages'][0]['blocks'][0]['strokes'][0] as Map<String, dynamic>;
    expect(off0.containsKey('widths_mm'), isFalse);
  });
}
