import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:handwriting_app/theme/handwriting_theme.dart';
import 'package:handwriting_app/widgets/iris_quill.dart';

void main() {
  for (final brightness in Brightness.values) {
    testWidgets('ink and feather recolor independently in ${brightness.name}', (
      tester,
    ) async {
      final theme = handwritingTheme(brightness);
      final colors = theme.colorScheme;
      final key = GlobalKey();

      Future<({int ink, int feather})> sample(ColorScheme palette) async {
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
            return (ink: pixel(49, 163), feather: pixel(126, 40));
          } finally {
            image.dispose();
          }
        }))!;
      }

      final initial = await sample(colors);
      final sameColor = colors.copyWith(primary: colors.secondary);
      final monochrome = await sample(sameColor);
      expect(monochrome.ink, isNot(initial.ink));
      expect(monochrome.feather, initial.feather);
      expect(monochrome.ink, isNot(monochrome.feather));

      final swapped = await sample(
        sameColor.copyWith(secondary: colors.primary),
      );
      expect(swapped.ink, monochrome.ink);
      expect(swapped.feather, isNot(monochrome.feather));
    });
  }
}
