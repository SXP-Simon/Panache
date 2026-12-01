import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/models/ink_page.dart';
import 'package:handwriting_app/utils/fine_raster.dart';
import 'package:handwriting_app/view_models/fine_selection.dart';
import 'package:image/image.dart' as img;

class _PatchCanvas extends TestRecordingCanvas {
  _PatchCanvas(this.background, this.viewport);

  final ui.Image background;
  final ui.Rect viewport;
  final patches = <ui.Rect>[];

  @override
  ui.Rect getLocalClipBounds() => viewport;

  @override
  void drawImage(ui.Image image, ui.Offset offset, ui.Paint paint) {
    if (!identical(image, background)) {
      patches.add(
        offset & ui.Size(image.width.toDouble(), image.height.toDouble()),
      );
    }
  }
}

void main() {
  testWidgets(
    'sparse draft allocates only visible source and destination ink',
    (tester) async {
      await tester.runAsync(() async {
        const width = 1200, height = 1800;
        final glyphs = [
          for (var row = 0; row < 40; row++)
            for (var col = 0; col < 30; col++)
              FineGlyph(
                row * 30 + col,
                10 + col * 40,
                10 + row * 45,
                12,
                12,
                0,
                0,
                0,
                null,
              ),
        ];
        final atlas = img.Image(width: 12, height: 12)
          ..clear(img.ColorRgb8(255, 0, 0));
        final page = InkPage(
          img.encodePng(
            img.Image(width: width, height: height, numChannels: 4),
          ),
          null,
          fine: FinePage('0' * 64, img.encodePng(atlas), glyphs),
        );
        final raster = await FineRaster.decode(page);
        const look = defaultInkLook;
        await raster.prepare(look, {});
        final image = await raster.render({}, look);
        try {
          final edits = FineEdits.fromJson({
            'key': page.fine!.key,
            'glyphs': [
              for (final (id, dx, dy) in [(0, 6, 5), (1199, -600, -890)])
                {
                  'id': id,
                  'dx': dx,
                  'dy': dy,
                  'angle': 0,
                  'scale': 100,
                  'opacity': 100,
                },
            ],
          }).glyphs;
          List<ui.Rect> paint(
            ui.Rect viewport,
            Map<int, FineAdjustment> values,
          ) {
            final canvas = _PatchCanvas(image, viewport);
            raster.paint(
              canvas,
              values,
              look,
              committed: (image: image, edits: {}, look: look),
            );
            return canvas.patches;
          }

          const full = ui.Rect.fromLTWH(0, 0, 1200, 1800);
          final patches = paint(full, edits);
          final pixels = patches.fold(
            0,
            (n, r) => n + (r.width * r.height).toInt(),
          );
          expect(
            pixels,
            lessThan(1500),
            reason: 'temporary paper-resolution pixels: $pixels in $patches',
          );
          expect(patches, hasLength(3));
          expect(
            paint(const ui.Rect.fromLTWH(400, 600, 360, 360), edits),
            hasLength(1),
          );
          expect(
            paint(const ui.Rect.fromLTWH(800, 200, 200, 400), edits),
            isEmpty,
          );
          final dense = paint(full, {
            for (final g in glyphs) g.id: defaultFineAdjustment(g.id),
          });
          expect(dense, hasLength(1));
          expect(full.contains(dense.single.topLeft), isTrue);
          expect(full.contains(dense.single.bottomRight), isTrue);
          final near = paint(full, {0: edits[0]!});
          expect(near, hasLength(1));
          expect(near.single.width * near.single.height, lessThan(500));
          final selection = FineSelection()..select([0, 1199]);
          final drag = selection.move(
            page.fine!,
            {},
            const ui.Offset(6, 5),
            full.size,
            snapToLine: false,
          );
          final distant = paint(full, {for (final edit in drag) edit.id: edit});
          expect(distant, hasLength(2));
          expect(distant.every((r) => r.width * r.height < 500), isTrue);
        } finally {
          image.dispose();
          raster.dispose();
        }
      });
    },
  );
  testWidgets('dense drag keeps one readback across cell boundaries', (
    tester,
  ) async {
    await tester.runAsync(() async {
      const width = 1654, height = 2339;
      final glyphs = [
        for (var id = 0; id < 750; id++)
          FineGlyph(
            id,
            36 + id % 25 * 64,
            36 + id ~/ 25 * 76,
            24,
            24,
            0,
            0,
            0,
            null,
          ),
      ];
      final page = InkPage(
        img.encodePng(img.Image(width: width, height: height)),
        null,
        fine: FinePage(
          '0' * 64,
          img.encodePng(img.Image(width: 24, height: 24)),
          glyphs,
        ),
      );
      final raster = await FineRaster.decode(page);
      try {
        final selection = FineSelection()..select(List.generate(512, (i) => i));
        const viewport = ui.Rect.fromLTWH(0, 0, 1654, 2339);
        // Replay a full period of both the horizontal and vertical drag offsets.
        for (var frame = 0; frame < 19 * 9; frame++) {
          final delta = ui.Offset(2.0 + frame % 19, 4.0 + frame % 9);
          final edits = selection.move(
            page.fine!,
            {},
            delta,
            viewport.size,
            snapToLine: false,
          );
          final canvas = _PatchCanvas(raster.paper, viewport);
          raster.paint(
            canvas,
            {for (final edit in edits) edit.id: edit},
            defaultInkLook,
            committed: (image: raster.paper, edits: {}, look: defaultInkLook),
          );
          expect(
            canvas.patches,
            hasLength(1),
            reason: 'frame $frame, delta $delta',
          );
        }
      } finally {
        raster.dispose();
      }
    });
  });
  testWidgets('filtered patch seams preserve overlap and transparent paper', (
    tester,
  ) async {
    await tester.runAsync(() async {
      const width = 540, height = 36;
      final atlas = img.Image(width: 12, height: 12);
      for (var y = 0; y < atlas.height; y++) {
        for (var x = 0; x < atlas.width; x++) {
          atlas.setPixelRgb(x, y, (x * 27 + y * 11) % 256, 0, 0);
        }
      }
      final page = InkPage(
        img.encodePng(img.Image(width: width, height: height, numChannels: 4)),
        null,
        fine: FinePage('0' * 64, img.encodePng(atlas), const [
          FineGlyph(0, 251, 8, 12, 12, 0, 0, 0, null),
          FineGlyph(1, 240, 9, 12, 12, 0, 0, 0, null),
          FineGlyph(2, 512, 8, 12, 12, 0, 0, 0, null),
          FineGlyph(3, 534, 10, 12, 12, 0, 0, 0, null),
        ]),
      );
      final raster = await FineRaster.decode(page);
      Map<int, FineAdjustment> edits(int delta, int alpha) =>
          FineEdits.fromJson({
            'key': page.fine!.key,
            'glyphs': [
              {
                'id': 0,
                'dx': 0,
                'dy': 0,
                'scale': 100,
                'angle': 0,
                'opacity': 100,
                'color': [190, 64, 20],
              },
              {
                'id': 1,
                'dx': delta,
                'dy': 0,
                'scale': 100,
                'angle': 0,
                'opacity': alpha,
                'color': [0, 110, 160],
              },
              {
                'id': 2,
                'dx': delta,
                'dy': 2,
                'scale': 100,
                'angle': 0,
                'opacity': alpha,
                'warp': [1, 0, .5, 0, 1, 0, 0, 0],
              },
            ],
          }).glyphs;
      final before = edits(-5, 54), after = edits(14, 82);
      const look = defaultInkLook;
      await raster.prepare(look, before);
      final original = await raster.render(before, look);
      await raster.prepare(look, after);
      final committed = await raster.render(after, look);
      try {
        for (final scale in [.6, 1.0, 1.75, 4.0]) {
          for (final left in [0.0, 250.0, 515.0]) {
            Future<Uint8List> pixels(bool draft) async {
              final recorder = ui.PictureRecorder();
              final canvas = ui.Canvas(recorder)
                ..drawColor(const ui.Color(0xffdedede), ui.BlendMode.src)
                ..clipRect(const ui.Rect.fromLTWH(0, 0, 330, 112))
                ..translate(.25 - left * scale, .5)
                ..scale(scale);
              if (draft) {
                raster.paint(
                  canvas,
                  after,
                  look,
                  committed: (image: original, edits: before, look: look),
                );
              } else {
                canvas.drawImage(
                  committed,
                  ui.Offset.zero,
                  ui.Paint()..filterQuality = ui.FilterQuality.low,
                );
              }
              final picture = recorder.endRecording();
              final image = await picture.toImage(330, 112);
              try {
                return (await image.toByteData())!.buffer.asUint8List();
              } finally {
                image.dispose();
                picture.dispose();
              }
            }

            final live = await pixels(true), released = await pixels(false);
            var maxDelta = 0;
            for (var i = 0; i < live.length; i++) {
              final delta = (live[i] - released[i]).abs();
              if (delta > maxDelta) maxDelta = delta;
            }
            expect(
              maxDelta,
              lessThanOrEqualTo(1),
              reason: 'zoom $scale, viewport x=$left',
            );
          }
        }
      } finally {
        original.dispose();
        committed.dispose();
        raster.dispose();
      }
    });
  });
}
