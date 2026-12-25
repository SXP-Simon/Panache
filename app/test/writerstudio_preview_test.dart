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

Future<void> _checkPixels(
  WidgetTester t,
  void Function(Color Function(int x, int y) at) verify,
) async {
  final drawing = find.descendant(
    of: find.byKey(const ValueKey('plot-canvas')),
    matching: find.byType(CustomPaint),
  );
  final painter = t.widget<CustomPaint>(drawing).painter!;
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
}
