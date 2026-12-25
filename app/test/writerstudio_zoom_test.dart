import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/writerstudio_project.dart';
import 'package:handwriting_app/widgets/writerstudio_preview.dart';

import 'support/writerstudio_sample.dart';

// Measure an intermediate width, then settle on the actual viewport in
// the same layout pass. Two calls to pump would hide this regression.
class _TwoPass extends SingleChildRenderObjectWidget {
  const _TwoPass({required super.child});

  @override
  RenderProxyBox createRenderObject(BuildContext context) => _TwoPassBox();
}

class _TwoPassBox extends RenderProxyBox {
  Size? _last;

  @override
  void performLayout() {
    if (_last != constraints.biggest) {
      _last = constraints.biggest;
      child!.layout(
        BoxConstraints.tight(const Size(390, 720)),
        parentUsesSize: true,
      );
    }
    super.performLayout();
  }
}

Future<void> _open(WidgetTester t, double width, double height) async {
  final sheet = plotSheet(width);
  sheet['page'] = {'width': width, 'height': height, 'margin': 0};
  sheet['objects'][0]['strokes'] = [
    for (final x in [width / 2 - .15, width / 2 + .15])
      {
        'closed': false,
        'pts': [
          [x, height / 2 - 2],
          [x, height / 2 + 2],
        ],
      },
  ];
  final request = (
    widthMm: width,
    penMm: .1,
    compensation: 'off',
    mode: 'centerline',
    page: 1,
  );
  final bytes = utf8.encode(
    jsonEncode({'format': 'writerstudio-project', 'version': 1, 'doc': sheet}),
  );
  final project = await WriterStudioProject.read(bytes, request);
  t.view.devicePixelRatio = 1;
  t.view.physicalSize = const Size(390, 844);
  addTearDown(t.view.resetPhysicalSize);
  addTearDown(t.view.resetDevicePixelRatio);
  await t.pumpWidget(
    MaterialApp(
      locale: const Locale('zh'),
      localizationsDelegates: AppLocalizations.localizationsDelegates,
      supportedLocales: AppLocalizations.supportedLocales,
      home: Scaffold(
        body: WriterStudioPreview(project: project, penMm: request.penMm),
      ),
    ),
  );
  await t.pumpAndSettle();
}

void main() {
  final canvas = find.byKey(const ValueKey('plot-canvas'));
  for (final compare in [false, true]) {
    final action = compare ? 'changing compensation' : 'resizing';
    testWidgets('keep the paper point through two layouts when $action', (
      t,
    ) async {
      t.view.devicePixelRatio = 1;
      t.view.physicalSize = const Size(900, 820);
      addTearDown(t.view.resetPhysicalSize);
      addTearDown(t.view.resetDevicePixelRatio);

      Future<void> show([WriterStudioInspection? inspection]) async {
        final request = (
          widthMm: testPlot.widthMm,
          penMm: testPlot.penMm,
          mode: testPlot.mode,
          compensation: inspection == null ? 'off' : 'light',
          page: testPlot.page,
        );
        final project = await WriterStudioProject.read(
          projectBytes(request),
          request,
        );
        await t.pumpWidget(
          MaterialApp(
            localizationsDelegates: AppLocalizations.localizationsDelegates,
            supportedLocales: AppLocalizations.supportedLocales,
            home: Scaffold(
              body: _TwoPass(
                child: WriterStudioPreview(
                  key: ObjectKey(project),
                  project: project,
                  penMm: request.penMm,
                  inspection: inspection,
                ),
              ),
            ),
          ),
        );
      }

      await show();
      await t.pumpAndSettle();
      await t.tap(find.byKey(const ValueKey('plot-zoom-in')));
      await t.pumpAndSettle();
      await t.drag(canvas, const Offset(-80, 36));
      await t.pumpAndSettle();
      final before = t
          .state<WriterStudioPreviewState>(find.byType(WriterStudioPreview))
          .inspection!;
      expect(before.zoom, closeTo(1.6, .001));
      expect(before.offsetMm.distance, greaterThan(1));

      t.view.physicalSize = const Size(760, 740);
      if (compare) await show(before);
      await t.pumpAndSettle();
      // Check the actual matrix independently of the snapshot used to restore it.
      final controller = t
          .widget<InteractiveViewer>(canvas)
          .transformationController!;
      final size = t.getSize(canvas);
      final center = size.center(Offset.zero);
      final fit = math.min(
        (size.width - 24) / before.paperMm.width,
        (size.height - 24) / before.paperMm.height,
      );
      final point = (controller.toScene(center) - center) / fit;
      expect(controller.value.getMaxScaleOnAxis(), closeTo(before.zoom, .001));
      expect((point - before.offsetMm).distance, lessThan(.01));
    });
  }

  for (final (width, height) in [(210.0, 297.0), (297.0, 420.0)]) {
    testWidgets('usual zoom range on a $width mm sheet', (t) async {
      await _open(t, width, height);
      expect(t.widget<InteractiveViewer>(canvas).maxScale, 12);
    });
  }

  testWidgets('narrow split views have a finite ceiling', (t) async {
    await _open(t, 1000, 10);
    t.view.physicalSize = const Size(225, 800);
    await t.pumpAndSettle();
    expect(t.widget<InteractiveViewer>(canvas).maxScale, 48);
  });

  for (final (width, height) in [(1000.0, 10.0), (10.0, 1000.0)]) {
    testWidgets('inspect thin lines on $width × $height mm paper', (t) async {
      await _open(t, width, height);
      final controller = t
          .widget<InteractiveViewer>(canvas)
          .transformationController!;
      double limit() => t.widget<InteractiveViewer>(canvas).maxScale;
      double zoom() => controller.value.getMaxScaleOnAxis();
      double fit() {
        final size = t.getSize(canvas);
        return math.min((size.width - 24) / width, (size.height - 24) / height);
      }

      Offset spot() {
        final center = t.getSize(canvas).center(Offset.zero);
        return (controller.toScene(center) - center) / fit();
      }

      Future<void> click(String key) async {
        await t.tap(find.byKey(ValueKey(key)));
        await t.pumpAndSettle();
      }

      expect(limit(), inInclusiveRange(12.0, 48.0));
      for (var i = 0; i < 10; i++) {
        await click('plot-zoom-in');
      }
      expect(zoom(), limit());
      expect(fit() * zoom() * .1, greaterThanOrEqualTo(1.2));
      expect(spot().distance, lessThan(.01));
      await click('plot-zoom-out');
      expect(zoom(), closeTo(limit() / 1.6, .001));
      await t.sendEventToBinding(
        PointerScrollEvent(
          kind: PointerDeviceKind.mouse,
          position: t.getCenter(canvas),
          scrollDelta: const Offset(0, -1400),
        ),
      );
      await t.pumpAndSettle();
      expect(zoom(), closeTo(limit(), .001));
      await click('plot-zoom-out');
      {
        final center = t.getCenter(canvas);
        final left = await t.startGesture(center - const Offset(24, 0));
        final right = await t.startGesture(center + const Offset(24, 0));
        for (int i = 0; i < 10; i++) {
          await left.moveBy(const Offset(-10, 0));
          await right.moveBy(const Offset(10, 0));
          await t.pump(const Duration(milliseconds: 32));
        }
        await left.up();
        await right.up();
        await t.pumpAndSettle();

        expect(zoom(), closeTo(limit(), .001));
      }
      await t.drag(
        canvas,
        width > height ? const Offset(-45, 0) : const Offset(0, 45),
      );
      await t.pumpAndSettle();
      final inspected = spot();
      expect(inspected.distance, greaterThan(.1));
      t.view.physicalSize = const Size(1250, 1320);
      await t.pumpAndSettle();
      expect(zoom(), 12);
      expect((spot() - inspected).distance, lessThan(.01));
      await click('plot-fit');
      expect(zoom(), 1);
    });
  }
}
