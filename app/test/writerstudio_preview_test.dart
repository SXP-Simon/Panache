import 'dart:convert';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/writerstudio_project.dart';
import 'package:handwriting_app/widgets/writerstudio_preview.dart';

import 'support/writerstudio_sample.dart';

Widget view(WriterStudioProject project) => MaterialApp(
  locale: const Locale('zh'),
  localizationsDelegates: AppLocalizations.localizationsDelegates,
  supportedLocales: AppLocalizations.supportedLocales,
  home: Scaffold(
    body: WriterStudioPreview(project: project, penMm: testPlot.penMm),
  ),
);

CustomPainter _currentPainter(WidgetTester t) {
  final drawing = find.descendant(
    of: find.byKey(const ValueKey('plot-canvas')),
    matching: find.byType(CustomPaint),
  );
  return t.widget<CustomPaint>(drawing).painter!;
}

Future<void> _checkPixels(
  WidgetTester t,
  void Function(Color Function(int x, int y) at) verify,
) async {
  final painter = _currentPainter(t);
  await t.runAsync(() async {
    final recording = ui.PictureRecorder();
    // Paint at 10 px/mm with a 12 px paper inset, then read the left strip.
    painter.paint(Canvas(recording), const Size(2124, 2994));
    final picture = recording.endRecording();
    final image = await picture.toImage(240, 2994);
    try {
      final pixels = (await image.toByteData())!;
      verify((x, y) {
        final offset = ((y + 12) * image.width + x + 12) * 4;
        return Color.fromARGB(
          pixels.getUint8(offset + 3),
          pixels.getUint8(offset),
          pixels.getUint8(offset + 1),
          pixels.getUint8(offset + 2),
        );
      });
    } finally {
      image.dispose();
      picture.dispose();
    }
  });
}

// First page deliberately interleaves the three path types. Page two has
// only traced strokes. The last page has the older, totals-only metadata.
Future<WriterStudioProject> _threeSheets() async {
  const request = (
    widthMm: 210.0,
    penMm: .35,
    compensation: 'light',
    mode: 'hybrid',
    page: null,
  );
  final doc = jsonDecode(utf8.decode(projectBytes(request)));
  final sheets = doc['doc']['pages'] as List;
  final stats = doc['metadata']['panache']['pages'] as List;
  sheets.add(plotSheet(request.widthMm));
  stats.add({...stats.first as Map, 'page': 3});
  sheets[0]['objects'][0]['strokes'].add({
    'closed': false,
    'pts': [
      [10, 266],
      [20, 266],
    ],
  });
  stats[0].addAll({
    'strokes': 3,
    'extra_strokes': 1,
    'pen_down_mm': 22,
    'stroke_kinds': 'ENC',
  });
  stats[1].addAll({'native_strokes': 0, 'stroke_kinds': 'CC'});
  return WriterStudioProject.read(utf8.encode(jsonEncode(doc)), request);
}

void main() {
  testWidgets('ink and pen-up travel occupy different parts of the canvas', (
    t,
  ) async {
    final project = await WriterStudioProject.read(
      projectBytes(testPlot),
      testPlot,
    );
    await t.pumpWidget(view(project));
    await t.pumpAndSettle();
    Future<void> checkInk({required bool showTravel}) => _checkPixels(t, (at) {
      // A 3-4-5 stroke, a 3 mm lift, then 7 mm of ink.
      expect(at(115, 220), const Color(0xff162f45));
      expect(at(162, 270), const Color(0xff162f45));
      expect(at(115, 2750), Colors.white);
      final gap = at(130, 255);
      if (showTravel) {
        expect(gap.r, greaterThan(gap.b));
      } else {
        expect(gap, Colors.white);
      }
    });

    await checkInk(showTravel: false);
    await t.tap(find.byKey(const ValueKey('plot-travel')));
    await t.pumpAndSettle();
    await checkInk(showTravel: true);
    expect(project.pages.single.penDownMm, 12);
    expect(project.pages.single.penUpMm, 3);
  });

  testWidgets(
    'source colors follow routed strokes and can coexist with travel',
    (t) async {
      final project = await _threeSheets();
      await t.pumpWidget(view(project));
      await t.pumpAndSettle();
      Future<void> tap(String key) async {
        await t.tap(find.byKey(ValueKey(key)));
        await t.pumpAndSettle();
      }

      final kinds = find.byKey(const ValueKey('plot-kinds'));
      final legend = find.byKey(const ValueKey('plot-legend'));
      expect(t.widget<FilterChip>(kinds).selected, isFalse);
      expect(legend, findsNothing);
      const ink = Color(0xff162f45);
      await _checkPixels(t, (at) {
        expect(at(115, 220), ink);
        expect(at(162, 270), ink);
        expect(at(162, 310), ink);
      });
      await tap('plot-kinds');
      expect(legend, findsOneWidget);
      expect(find.text('原生 1'), findsOneWidget);
      expect(find.text('中心线 1'), findsOneWidget);
      expect(find.text('补线 1'), findsOneWidget);
      await _checkPixels(t, (at) {
        expect(at(115, 220), const Color(0xffbc1d65));
        expect(at(162, 270), const Color(0xff00745d));
        expect(at(162, 310), const Color(0xff2549a0));
        expect(at(130, 255), Colors.white);
      });
      await tap('plot-travel');
      await _checkPixels(t, (at) {
        expect(at(162, 270), const Color(0xff00745d));
        final gap = at(130, 255);
        expect(gap.r, greaterThan(gap.b));
      });
      for (var i = 0; i < 2; i++) {
        await tap('plot-next');
        expect(kinds, findsNothing);
        expect(legend, findsNothing);
        await _checkPixels(t, (at) => expect(at(162, 270), ink));
      }
      await tap('plot-previous');
      await tap('plot-previous');
      expect(t.widget<FilterChip>(kinds).selected, isTrue);
      await tap('plot-kinds');
      expect(legend, findsNothing);
      await _checkPixels(t, (at) => expect(at(162, 270), ink));
      await tap('plot-kinds');
      await t.pumpWidget(view(await _threeSheets()));
      await t.pumpAndSettle();
      expect(t.widget<FilterChip>(kinds).selected, isFalse);
    },
  );

  testWidgets('a dense page keeps the first and last strokes in each layer', (
    t,
  ) async {
    final file = jsonDecode(utf8.decode(projectBytes(testPlot)));
    final lines = file['doc']['objects'][0]['strokes'] as List;
    // Keep 1,022 one-millimetre strokes outside the sampled strip, then
    // add two visible strokes to the final, partially filled groups.
    lines.addAll([
      for (var i = 0; i < 1022; i++)
        {
          'closed': false,
          'pts': [
            [40, 10 + i / 4],
            [41, 10 + i / 4],
          ],
        },
      for (final y in [245, 240])
        {
          'closed': false,
          'pts': [
            [10, y],
            [20, y],
          ],
        },
    ]);
    file['metadata']['panache']['pages'][0].addAll({
      'strokes': 1026,
      'native_strokes': 513,
      'pen_down_mm': 1054,
      'stroke_kinds': 'CN' * 513,
    });
    final bytes = utf8.encode(jsonEncode(file));
    final project = (await t.runAsync(
      () => WriterStudioProject.read(bytes, testPlot),
    ))!;
    await t.pumpWidget(view(project));
    await t.pumpAndSettle();
    await _checkPixels(t, (at) {
      expect(at(115, 220), const Color(0xff162f45));
      expect(at(162, 270), const Color(0xff162f45));
      expect(at(145, 520), const Color(0xff162f45));
      expect(at(145, 570), const Color(0xff162f45));
      expect(at(130, 255), Colors.white);
    });
    await t.tap(find.byKey(const ValueKey('plot-kinds')));
    await t.pumpAndSettle();
    await _checkPixels(t, (at) {
      expect(at(115, 220), const Color(0xff2549a0));
      expect(at(162, 270), const Color(0xff00745d));
      expect(at(145, 520), const Color(0xff2549a0));
      expect(at(145, 570), const Color(0xff00745d));
      expect(at(130, 255), Colors.white);
    });
    // InteractiveViewer can transform the existing display list on zoom.
    final before = _currentPainter(t);
    await t.tap(find.byKey(const ValueKey('plot-zoom-in')));
    await t.pumpAndSettle();
    expect(find.text('160%'), findsOneWidget);
    expect(_currentPainter(t).shouldRepaint(before), isFalse);
  });

  testWidgets(
    'replacing a multi-page preview reloads the paths and resets the zoom',
    (t) async {
      const all = (
        widthMm: 210.0,
        penMm: .35,
        compensation: 'off',
        mode: 'hybrid',
        page: null,
      );
      final both = await WriterStudioProject.read(projectBytes(all), all);
      final single = await WriterStudioProject.read(
        projectBytes(testPlot),
        testPlot,
      );
      await t.pumpWidget(view(both));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const ValueKey('plot-next')));
      await t.pumpAndSettle();
      await t.tap(find.byKey(const ValueKey('plot-zoom-in')));
      await t.pumpAndSettle();
      expect(find.text('160%'), findsOneWidget);
      await t.pumpWidget(view(single));
      await t.pumpAndSettle();
      expect(find.byKey(const ValueKey('plot-next')), findsNothing);
      expect(find.text('100%'), findsOneWidget);
      expect(t.takeException(), isNull);
    },
  );

  testWidgets('displays preset name and draws non-printing ruled guide lines', (
    t,
  ) async {
    const guide = {
      'style': 'lines',
      'grid_x': 10.0,
      'grid_y': 10.0,
      'line_spacing': 20.0,
      'double_gap': 2.0,
      'top_margin': 40.0,
      'bottom_margin': 200.0,
      'left_margin': 10.0,
      'right_margin': 10.0,
      'baseline_offset': 0.0,
      'line_width': 1.2,
      'color': '',
      'rotation': 0,
    };
    final ruled = await WriterStudioProject.read(
      projectBytes(
        testPlot,
        change: (p) {
          p['doc']['page']['preset_name'] = 'A4';
          p['doc']['page']['guide'] = guide;
        },
      ),
      testPlot,
    );
    await t.pumpWidget(view(ruled));
    await t.pumpAndSettle();
    expect(find.textContaining('A4 ·'), findsOneWidget);
    await _checkPixels(t, (at) {
      // First line is at top_margin = 40 mm -> y = 400 px at 10 px/mm.
      final line = at(150, 400);
      expect(line.b, greaterThan(line.r));
      expect(at(150, 450), Colors.white);
    });
  });

  testWidgets('pressure mode draws variable-width ink on centerline strokes', (
    t,
  ) async {
    const req = (
      widthMm: 210.0,
      penMm: 0.35,
      compensation: 'pressure',
      mode: 'hybrid',
      page: 1,
    );
    final project = await WriterStudioProject.read(
      projectBytes(
        req,
        change: (p) {
          p['doc']['objects'][0]['strokes'][0] = {
            'closed': false,
            'pts': [
              [10, 277],
              [20, 277],
            ],
            'widths': [0.2, 1.4],
          };
          p['metadata']['panache']['pages'][0]['pen_down_mm'] = 17;
        },
      ),
      req,
    );
    await t.pumpWidget(view(project));
    await t.pumpAndSettle();
    await _checkPixels(t, (at) {
      // 中点 (15, 20) 处平均宽度 0.8 mm（8 px，±4 px 都有墨），而原生线 (16.5, 27) 处仍为标称 0.35 mm（3.5 px，±3 px 为白）。
      const ink = Color(0xff162f45);
      expect(at(150, 200), ink);
      expect(at(150, 203), ink);
      expect(at(165, 270), ink);
      expect(at(165, 274), Colors.white);
    });
  });
}
