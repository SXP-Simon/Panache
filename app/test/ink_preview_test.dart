import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:image/image.dart' as img;
import 'package:handwriting_app/l10n/app_localizations.dart';
import 'package:handwriting_app/models/ink_page.dart';
import 'package:handwriting_app/utils/ink_effects.dart'
    show compositeInkPage, decodeInkImage;
import 'package:handwriting_app/widgets/workbench_preview.dart';

Future<Uint8List> png(void Function(Canvas) draw) async {
  final recorder = ui.PictureRecorder();
  draw(Canvas(recorder));
  final picture = recorder.endRecording();
  final image = await picture.toImage(80, 120);
  try {
    return (await image.toByteData(format: ui.ImageByteFormat.png))!.buffer
        .asUint8List();
  } finally {
    image.dispose();
    picture.dispose();
  }
}

void main() {
  test('ordinary transparent copies preserve tint at each coverage', () async {
    TestWidgetsFlutterBinding.ensureInitialized();
    final mask = img.Image(width: 256, height: 1, numChannels: 4);
    for (var x = 0; x < mask.width; x++) {
      mask.setPixelRgba(x, 0, 0, 0, 0, x);
    }
    final paper = img.Image(width: mask.width, height: 1, numChannels: 4);
    final bytes = await compositeInkPage(
      InkPage(img.encodePng(paper), img.encodePng(mask)),
      (opacity: 83, thickness: 0.0, softness: 0.0, color: 0xc5296ac9),
    );
    final copied = img.decodePng(bytes)!;
    for (var x = 0; x < mask.width; x++) {
      final alpha = (x * 83 * 197 + 12750) ~/ 25500;
      expect(
        copied.getPixel(x, 0).toList(),
        alpha == 0 ? [0, 0, 0, 0] : [41, 106, 201, alpha],
      );
    }
  });

  testWidgets('press-and-drag reshapes and recolors only the ink image', (
    tester,
  ) async {
    final paper = (await tester.runAsync(
      () => png((canvas) {
        canvas.drawColor(Colors.white, BlendMode.src);
        canvas.drawRect(
          const Rect.fromLTWH(0, 15, 80, 2),
          Paint()..color = const Color(0xff544635),
        );
      }),
    ))!;
    final ink = (await tester.runAsync(
      () => png((canvas) {
        canvas.drawRect(
          const Rect.fromLTWH(30, 40, 12, 24),
          Paint()..color = Colors.black,
        );
      }),
    ))!;
    final pages = [paper];
    final layers = [InkPage(paper, ink)];
    var look = defaultInkLook;
    Uint8List? copied;
    await tester.pumpWidget(
      MaterialApp(
        localizationsDelegates: AppLocalizations.localizationsDelegates,
        supportedLocales: AppLocalizations.supportedLocales,
        home: Scaffold(
          body: StatefulBuilder(
            builder: (_, update) => WorkbenchPreview(
              pages: pages,
              inkPages: layers,
              inkLook: look,
              onInkChanged: (value) => update(() => look = value),
              page: 0,
              version: '',
              locked: false,
              onPageChanged: (_) {},
              onSaveImage: () {},
              copyImage: (bytes) async => copied = bytes,
            ),
          ),
        ),
      ),
    );

    final overlay = find.byWidgetPredicate(
      (widget) =>
          widget is RawImage && widget.colorBlendMode == BlendMode.srcIn,
    );
    RawImage current() => tester.widget<RawImage>(overlay);
    Future<void> waitForMask([ui.Image? previous]) async {
      for (var i = 0; i < 100; i++) {
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 10)),
        );
        await tester.pump();
        if (overlay.evaluate().isNotEmpty && current().image != previous) {
          return;
        }
      }
      fail('Ink mask did not update while dragging');
    }

    await waitForMask();
    final original = current().image;
    await tester.tap(find.byKey(const ValueKey('preview-ink-effects')));
    await tester.pumpAndSettle();

    Future<TestGesture> drag(String key, double fraction) async {
      final rect = tester.getRect(find.byKey(ValueKey(key)));
      final gesture = await tester.startGesture(rect.center);
      await tester.pump();
      await gesture.moveTo(
        Offset(rect.left + rect.width * fraction, rect.center.dy),
      );
      await tester.pump();
      return gesture;
    }

    final fade = await drag('ink-opacity', .43);
    expect(look.opacity, inInclusiveRange(35, 49));
    expect(current().color!.a, closeTo(look.opacity / 100, .001));
    expect(current().image, same(original));
    await fade.up();

    final thicken = await drag('ink-thickness', .66);
    expect(look.thickness, inInclusiveRange(.5, .9));
    await waitForMask(original);
    final thick = current().image;
    final edgeAlpha = await tester.runAsync(() async {
      final bytes = await thick!.toByteData(format: ui.ImageByteFormat.rawRgba);
      return bytes!.getUint8((50 * 80 + 29) * 4 + 3);
    });
    expect(edgeAlpha, (255 * look.thickness).round());
    await thicken.up();

    final soften = await drag('ink-softness', .22);
    expect(look.softness, inInclusiveRange(.3, .6));
    await waitForMask(thick);
    await soften.up();
    final picker = find.byKey(const ValueKey('preview-ink-color'));
    await tester.tap(picker);
    await tester.pumpAndSettle();
    final area = tester.getRect(find.byKey(const ValueKey('ink-color-area')));
    await tester.tapAt(Offset(area.right - 20, area.top + 20));
    await tester.pumpAndSettle();
    expect(current().color!.r, greaterThan(.75));
    await tester.tap(find.text('Cancel'));
    await tester.pumpAndSettle();
    expect(current().color!.r, 0);
    await tester.tap(picker);
    await tester.pumpAndSettle();
    await tester.enterText(
      find.byKey(const ValueKey('ink-color-hex')),
      '#254587',
    );
    await tester.pump();
    expect(current().color!.r, closeTo(37 / 255, .001));
    await tester.tap(find.byKey(const ValueKey('ink-color-apply')));
    await tester.pumpAndSettle();

    Future<Uint8List> copyPreview() async {
      copied = null;
      await tester.tap(overlay, buttons: kSecondaryMouseButton);
      await tester.pumpAndSettle();
      await tester.tap(find.byKey(const ValueKey('copy-preview-image')));
      for (var i = 0; i < 100 && copied == null; i++) {
        await tester.pump();
        await tester.runAsync(
          () => Future<void>.delayed(const Duration(milliseconds: 10)),
        );
      }
      expect(copied, isNotNull);
      return copied!;
    }

    final normalCopy = await copyPreview();
    final result = (await tester.runAsync(() async {
      final image = await decodeInkImage(normalCopy);
      try {
        return (await image.toByteData(format: ui.ImageByteFormat.rawRgba))!;
      } finally {
        image.dispose();
      }
    }))!;
    expect(result.getUint32((15 * 80 + 5) * 4), 0x544635ff);
    expect(result.getUint32(0), 0xffffffff);
    final inkPixel = (50 * 80 + 35) * 4;
    for (final (index, color) in [37, 69, 135].indexed) {
      final alpha = (255 * look.opacity / 100).round();
      final expected = (255 * (255 - alpha) + color * alpha + 127) ~/ 255;
      expect(result.getUint8(inkPixel + index), closeTo(expected, 2));
    }

    ScaffoldMessenger.of(tester.element(find.byType(WorkbenchPreview)))
        .removeCurrentSnackBar();
    await tester.pumpAndSettle();
    await tester.tap(find.byKey(const ValueKey('expand-preview')));
    await tester.pumpAndSettle();
    final reader = find.byKey(const ValueKey('fullscreen-preview'));
    expect(reader, findsOneWidget);
    await waitForMask();
    final canvas = find.descendant(
      of: reader,
      matching: find.byKey(const ValueKey('reader-canvas')),
    );
    final transform = tester
        .widget<InteractiveViewer>(canvas)
        .transformationController!;
    await tester.tap(find.byKey(const ValueKey('reader-zoom-in')));
    await tester.pumpAndSettle();
    expect(transform.value.getMaxScaleOnAxis(), greaterThan(1));
    await tester.tap(find.byKey(const ValueKey('reader-zoom-out')));
    await tester.pumpAndSettle();
    expect(transform.value.getMaxScaleOnAxis(), closeTo(1, .001));
    expect(await copyPreview(), normalCopy);
  });
}
