import 'package:flutter/material.dart';

import 'atelier_ornament.dart';

/// A stationery vignette drawn in the two inks of the current palette.
class IrisQuill extends StatelessWidget {
  const IrisQuill({super.key, required this.height});

  final double height;

  @override
  Widget build(BuildContext context) => ExcludeSemantics(
    child: SizedBox(
      height: height,
      child: FittedBox(
        child: CustomPaint(
          size: const Size(224, 208),
          painter: _QuillPainter(Theme.of(context).colorScheme),
        ),
      ),
    ),
  );
}

class _QuillPainter extends CustomPainter {
  const _QuillPainter(this.colors);
  final ColorScheme colors;

  @override
  void paint(Canvas canvas, Size size) {
    final ink = colors.tertiary;
    final paper = Color.lerp(const Color(0xfff3ead6), colors.secondary, .09)!;
    final fold = Color.lerp(paper, ink, .38)!;
    final brush = Paint();
    final pen = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 1.15
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    void line(Path path, Color color) =>
        canvas.drawPath(path, pen..color = color);
    void shape(Path path, Color fill, Color edge) {
      canvas.drawPath(path, brush..color = fill);
      line(path, edge);
    }

    canvas.save();
    canvas.scale(size.width / 224, size.height / 208);

    // A loose sheet with one curled edge.
    shape(
      Path()
        ..moveTo(81, 144)
        ..cubicTo(111, 138, 134, 151, 170, 137)
        ..quadraticBezierTo(185, 132, 193, 141)
        ..quadraticBezierTo(201, 151, 192, 157)
        ..lineTo(175, 160)
        ..cubicTo(168, 176, 168, 189, 142, 194)
        ..cubicTo(117, 199, 92, 182, 65, 185)
        ..quadraticBezierTo(76, 163, 81, 144)
        ..close(),
      paper,
      ink,
    );
    shape(
      Path()
        ..moveTo(175, 160)
        ..quadraticBezierTo(183, 135, 193, 141)
        ..quadraticBezierTo(181, 146, 192, 157)
        ..close(),
      fold,
      ink,
    );
    const tip = Offset(119, 159);
    const ends = [tip, Offset(154, 166), Offset(140, 173)];
    for (var i = 0; i < ends.length; i++) {
      final end = ends[i];
      final y = end.dy - 3;
      line(
        Path()
          ..moveTo(92 - i * 2, y)
          ..cubicTo(104, y - 1, end.dx - 12, y + 5, end.dx, end.dy),
        ink.withValues(alpha: .52),
      );
    }

    // A round vase with the near rim drawn over the stems.
    shape(
      Path()
        ..moveTo(34, 123)
        ..cubicTo(39, 137, 12, 149, 25, 171)
        ..cubicTo(30, 182, 59, 182, 64, 171)
        ..cubicTo(77, 149, 50, 137, 55, 123)
        ..close(),
      Color.lerp(colors.surfaceContainerLow, colors.primary, .55)!,
      ink,
    );
    line(
      Path()
        ..moveTo(28, 157)
        ..quadraticBezierTo(28, 151, 34, 145)
        ..moveTo(34, 172)
        ..quadraticBezierTo(42, 176, 51, 173),
      paper.withValues(alpha: .7),
    );
    canvas.drawOval(const Rect.fromLTWH(32.5, 120, 24, 6), brush..color = ink);
    canvas.drawOval(
      const Rect.fromLTWH(35, 121.5, 19, 3),
      brush..color = colors.surfaceContainerLow,
    );

    // Reuse the masthead petals with a stem and leaves that fit the vase.
    Color leaf(double amount) =>
        Color.lerp(colors.surfaceContainerLow, colors.secondary, amount)!;
    shape(
      Path()
        ..moveTo(43, 124)
        ..cubicTo(45, 97, 69, 84, 68, 52)
        ..cubicTo(75, 83, 49, 102, 46, 124)
        ..close(),
      leaf(.4),
      ink,
    );
    shape(
      Path()
        ..moveTo(44, 124)
        ..cubicTo(23, 110, 34, 82, 17, 59)
        ..cubicTo(42, 76, 41, 99, 44, 124)
        ..close(),
      leaf(.54),
      ink,
    );
    shape(
      Path()
        ..moveTo(46, 124)
        ..cubicTo(71, 106, 78, 84, 113, 77)
        ..cubicTo(89, 90, 88, 114, 46, 124)
        ..close(),
      leaf(.28),
      ink,
    );
    line(
      Path()
        ..moveTo(44, 122)
        ..quadraticBezierTo(33, 95, 31, 84)
        ..moveTo(50, 122)
        ..quadraticBezierTo(75, 110, 91, 93),
      ink,
    );
    canvas.save();
    canvas.translate(13, 7);
    AtelierIris(
      palette: colors,
      bloomOnly: true,
    ).paint(canvas, const Size(106, 106));
    canvas.restore();
    line(
      Path()
        ..moveTo(33, 123)
        ..cubicTo(34, 127, 55, 127, 56, 123),
      ink,
    );

    // The quill rests at the end of the first line.
    final featherInk = Color.lerp(colors.secondary, colors.primary, .32)!;
    final vane = Path()
      ..moveTo(136, 129)
      ..cubicTo(133, 112, 139, 98, 154, 87)
      ..quadraticBezierTo(150, 94, 150, 97)
      ..cubicTo(162, 72, 188, 70, 204, 42)
      ..cubicTo(205, 62, 196, 79, 179, 92)
      ..quadraticBezierTo(186, 91, 193, 86)
      ..cubicTo(180, 106, 159, 105, 139, 130)
      ..close();
    shape(vane, Color.lerp(paper, featherInk, .23)!, featherInk);
    line(
      Path()
        ..moveTo(142, 115)
        ..quadraticBezierTo(142, 110, 146, 103)
        ..moveTo(162, 93)
        ..quadraticBezierTo(165, 87, 173, 81)
        ..moveTo(155, 110)
        ..quadraticBezierTo(163, 107, 174, 101),
      featherInk.withValues(alpha: .62),
    );
    shape(
      Path()
        ..moveTo(tip.dx, tip.dy)
        ..lineTo(122, 151)
        ..cubicTo(145, 106, 186, 84, 204, 42)
        ..cubicTo(188, 85, 149, 109, 125, 153)
        ..close(),
      paper,
      featherInk,
    );
    canvas.restore();
  }

  @override
  bool shouldRepaint(_QuillPainter oldDelegate) => oldDelegate.colors != colors;
}
