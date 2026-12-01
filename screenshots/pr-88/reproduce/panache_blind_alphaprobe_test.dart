import 'dart:ui' as ui;

import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/models/fine_edit.dart';
import 'package:handwriting_app/models/ink_page.dart';
import 'package:handwriting_app/utils/fine_raster.dart';
import 'package:image/image.dart' as img;

void main() {
  testWidgets('Compare fractional motion at user zoom', (tester) async {
    await tester.runAsync(() async {
      final atlas = img.Image(width: 9, height: 9, numChannels: 4);
      for (var y = 0; y < 9; y++) {
        for (var x = 0; x < 9; x++) {
          atlas.setPixelRgba(
            x,
            y,
            (x == 4 && y > 1 && y < 7) ? 255 : 0,
            0,
            0,
            255,
          );
        }
      }
      final page = InkPage(
        img.encodePng(img.Image(width: 20, height: 20, numChannels: 4)),
        null,
        fine: FinePage('0' * 64, img.encodePng(atlas), const [
          FineGlyph(1, 3, 3, 9, 9, 0, 0, 8, null),
        ]),
      );
      final raster = await FineRaster.decode(page);
      final saved = FineEdits.fromJson({
        'key': page.fine!.key,
        'glyphs': [
          {
            'id': 1,
            'dx': 0,
            'dy': 0,
            'scale': 100,
            'angle': 0,
            'opacity': 100,
            'warp': [1, 0, .5, 0, 1, 0, 0, 0],
          },
        ],
      });
      await raster.prepare(defaultInkLook, saved.glyphs);
      final image = await raster.render(saved.glyphs, defaultInkLook);
      for (int q in [1, 2, 4]) {
        final w = 20 * q;
        final r1 = ui.PictureRecorder(), r2 = ui.PictureRecorder();
        final c1 = ui.Canvas(r1)..scale(q.toDouble()),
            c2 = ui.Canvas(r2)..scale(q.toDouble());
        raster.paint(c1, saved.glyphs, defaultInkLook);
        c2.drawImage(
          image,
          ui.Offset.zero,
          ui.Paint()..filterQuality = ui.FilterQuality.low,
        );
        final b1 = (await (await r1.endRecording().toImage(
          w,
          w,
        )).toByteData())!;
        final b2 = (await (await r2.endRecording().toImage(
          w,
          w,
        )).toByteData())!;
        List<int> row(dynamic v) => [
          for (int x = 5 * q; x < 11 * q; x++)
            v.getUint8((7 * q * w + x) * 4 + 3) as int,
        ];
        print('scale=$q live=${row(b1)} committed=${row(b2)}');
      }
    });
  });
}
