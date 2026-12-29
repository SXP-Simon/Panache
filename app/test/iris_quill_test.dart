import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/iris_quill.dart';

void main() {
  for (final brightness in Brightness.values) {
    testWidgets('preview keeps both theme inks in ${brightness.name}', (
      tester,
    ) async {
      final theme = handwritingTheme(brightness);
      final colors = theme.colorScheme;
      final key = GlobalKey();

      Future<({int bloom, int vase, int leaf, int paper, int quill})> sample(
        ColorScheme palette,
      ) async {
        await tester.pumpWidget(
          Theme(
            data: theme.copyWith(colorScheme: palette),
            child: Center(
              child: RepaintBoundary(
                key: key,
                child: const IrisQuill(height: 208),
              ),
            ),
          ),
        );
        final boundary = tester.renderObject<RenderRepaintBoundary>(
          find.byKey(key),
        );
        return (await tester.runAsync(() async {
          final image = await boundary.toImage();
          try {
            final rgba = (await image.toByteData())!;
            int pixel(int x, int y) =>
                rgba.getUint32(4 * (y * image.width + x));
            // Sample inside each fill, away from highlights and antialiased edges.
            return (
              bloom: pixel(75, 30),
              vase: pixel(49, 163),
              leaf: pixel(37, 92),
              paper: pixel(115, 180),
              quill: pixel(151, 98),
            );
          } finally {
            image.dispose();
          }
        }))!;
      }

      final initial = await sample(colors);
      final sameColor = colors.copyWith(primary: colors.secondary);
      final monochrome = await sample(sameColor);
      expect(monochrome.bloom, isNot(initial.bloom));
      expect(monochrome.vase, isNot(initial.vase));
      expect(monochrome.leaf, initial.leaf);
      expect(monochrome.paper, initial.paper);
      expect(monochrome.bloom, isNot(monochrome.leaf));

      final swapped = await sample(
        sameColor.copyWith(secondary: colors.primary),
      );
      expect(swapped.bloom, monochrome.bloom);
      expect(swapped.vase, monochrome.vase);
      expect(swapped.leaf, isNot(monochrome.leaf));
      expect(swapped.paper, isNot(monochrome.paper));

      // Only the outline takes the theme inks, even in dark mode.
      expect(initial.quill, 0xffffffff);
      expect(monochrome.quill, initial.quill);
      expect(swapped.quill, initial.quill);
    });
  }
}
