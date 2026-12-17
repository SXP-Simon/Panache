import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:image/image.dart' as img;
import 'package:handwriting_app/main.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/models/ink_page.dart';
import 'package:handwriting_app/services/workspace.dart';
import 'package:handwriting_app/utils/rgba_png.dart';

import 'workspace_test.dart' show ControlledApi;

void main() {
  TestWidgetsFlutterBinding.ensureInitialized();

  test('keeps low-alpha color and clamps padding to the page', () async {
    final page = img.Image(width: 40, height: 60, numChannels: 4)
      ..setPixelRgba(0, 9, 41, 106, 201, 1)
      ..setPixelRgba(14, 59, 128, 0, 20, 255);
    final trimmed = img.decodePng(
      (await trimTransparentPng(img.encodePng(page)))!,
    )!;
    expect((trimmed.width, trimmed.height), (19, 55));
    expect(trimmed.getPixel(0, 4).toList(), [41, 106, 201, 1]);
    expect(trimmed.getPixel(14, 54).toList(), [128, 0, 20, 255]);
    expect(trimmed.getPixel(18, 0).a, 0);
  });

  test('distinguishes a blank page from ink touching all sides', () async {
    final page = img.Image(width: 30, height: 40, numChannels: 4);
    expect(await trimTransparentPng(img.encodePng(page)), isNull);
    page
      ..setPixelRgba(0, 0, 0, 0, 0, 255)
      ..setPixelRgba(29, 39, 0, 0, 0, 255);
    final original = img.encodePng(page);
    expect(await trimTransparentPng(original), orderedEquals(original));
  });

  test('uses moved glyphs without resizing the fine preview', () async {
    final w = Workspace(api: ControlledApi())..initialized = true;
    addTearDown(w.dispose);
    final atlas = img.Image(width: 2, height: 1, numChannels: 4)
      ..setPixelRgba(0, 0, 255, 0, 0, 255)
      ..setPixelRgba(1, 0, 255, 0, 0, 255);
    final fine = FinePage('0' * 64, img.encodePng(atlas), const [
      FineGlyph(1, 8, 8, 1, 1, 0, 0, 9, null),
      FineGlyph(2, 20, 8, 1, 1, 1, 0, 9, null),
    ]);
    final paper = img.encodePng(
      img.Image(width: 48, height: 36, numChannels: 4),
    );
    w.generation
      ..pages = [paper]
      ..inkPages = [InkPage(paper, null, fine: fine)]
      ..previewRevision = w.editRevision;
    w.applyFineEdits(fine, [
      (
        id: 2,
        dx: 6,
        dy: 4,
        scale: 100,
        angle: 0,
        opacity: 100,
        thickness: 0,
        softness: 0,
        color: null,
        opacityRamp: null,
        warp: null,
      ),
    ]);
    final full = await w.currentPreviewImage();
    final trimmed = img.decodePng((await trimTransparentPng(full))!)!;
    expect((trimmed.width, trimmed.height), (27, 13));
    expect(trimmed.getPixel(4, 4).a, greaterThan(0));
    expect(trimmed.getPixel(22, 8).a, greaterThan(0));
    expect(await w.currentPreviewImage(), orderedEquals(full));
    expect(img.decodePng(full)!.width, 48);
  });

  testWidgets('offers trimming only for a fresh transparent preview', (
    tester,
  ) async {
    tester.view.physicalSize = const Size(1100, 850);
    tester.view.devicePixelRatio = 1;
    addTearDown(tester.view.resetPhysicalSize);
    addTearDown(tester.view.resetDevicePixelRatio);
    final w = Workspace(api: ControlledApi())
      ..initialized = true
      ..text = 'A'
      ..fonts = ['test.ttf'];
    addTearDown(w.dispose);
    w.settings.font = w.fonts.single;
    w.generation
      ..pages = [
        img.encodePng(img.Image(width: 30, height: 40, numChannels: 4)),
      ]
      ..previewRevision = w.editRevision;
    await tester.pumpWidget(
      HandwritingApp(locale: const Locale('en'), workspace: w),
    );
    await tester.pump();
    final trim = find.byKey(const ValueKey('save-trimmed-png'));
    expect(trim, findsNothing);
    w.settings.transparentBackground = true;
    w.edit();
    await tester.pump();
    expect(trim, findsNothing);
    w.generation.previewRevision = w.editRevision;
    w.emit();
    await tester.pump();
    expect(trim, findsOneWidget);
    expect(find.text('Save current image'), findsOneWidget);
    w.edit();
    await tester.pump(const Duration(milliseconds: 500));
    expect(trim, findsNothing);
    expect(find.text('Save current image'), findsOneWidget);
  });
}
