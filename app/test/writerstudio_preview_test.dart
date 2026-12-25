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
    final drawing = find.descendant(
      of: find.byKey(const ValueKey('plot-canvas')),
      matching: find.byType(CustomPaint),
    );
    Future<void> checkInk({required bool showTravel}) async {
      final painter = t.widget<CustomPaint>(drawing).painter!;
      // A real Flutter paint at 10 px/mm, with a 12 px paper inset on each side.
      await t.runAsync(() async {
        final recording = ui.PictureRecorder();
        painter.paint(Canvas(recording), const Size(2124, 2994));
        final picture = recording.endRecording();
        final image = await picture.toImage(2124, 2994);
        final pixels = (await image.toByteData())!;
        Color at(int x, int y) {
          final offset = ((y + 12) * image.width + x + 12) * 4;
          return Color.fromARGB(
            pixels.getUint8(offset + 3),
            pixels.getUint8(offset),
            pixels.getUint8(offset + 1),
            pixels.getUint8(offset + 2),
          );
        }

        try {
          // A 3-4-5 stroke, a 3 mm lift, then 7 mm of ink.
          expect(at(115, 220), const Color(0xff162f45));
          expect(at(162, 270), const Color(0xff162f45));
          expect(at(115, 2750), Colors.white); // Correct vertical origin.
          final gap = at(130, 255);
          if (showTravel) {
            expect(gap.r, greaterThan(gap.b));
          } else {
            expect(gap, Colors.white);
          }
        } finally {
          image.dispose();
          picture.dispose();
        }
      });
    }

    await checkInk(showTravel: false);
    await t.tap(find.byKey(const ValueKey('plot-travel')));
    await t.pumpAndSettle();
    await checkInk(showTravel: true);
    expect(project.pages.single.penDownMm, 12);
    expect(project.pages.single.penUpMm, 3);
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
}
