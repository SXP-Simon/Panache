import 'package:flutter/material.dart';

import '../theme/nouveau_ornament.dart';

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
          size: _QuillPainter.artboard,
          painter: _QuillPainter(Theme.of(context).colorScheme),
        ),
      ),
    ),
  );
}

class _QuillPainter extends CustomPainter {
  const _QuillPainter(this.colors);
  static const artboard = Size(224, 208);
  final ColorScheme colors;

  @override
  void paint(Canvas canvas, Size size) {
    final dark = colors.brightness == Brightness.dark;
    final base = colors.surfaceContainerLow;
    final shade = dark ? NouveauColors.night : colors.onSurface;
    final primary = colors.primary;
    final secondary = colors.secondary;
    Color blend(Color a, Color b, double t) => Color.lerp(a, b, t)!;
    final ink = blend(primary, shade, dark ? .68 : .43);
    final edge = blend(primary, colors.onSurface, .24);
    final glass = blend(base, primary, dark ? .55 : .37);
    final paper = blend(NouveauColors.ivory, base, dark ? .27 : .08);
    final glint = blend(NouveauColors.softIvory, base, dark ? .09 : 0);
    final shadow = colors.shadow.withValues(alpha: dark ? .22 : .1);
    final fill = Paint();
    final pen = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    void wash(Path path, Color color) =>
        canvas.drawPath(path, fill..color = color);
    void line(Path path, Color color, [double width = 1]) => canvas.drawPath(
      path,
      pen
        ..color = color
        ..strokeWidth = width,
    );
    void shape(Path path, Color color, Color outline) {
      wash(path, color);
      line(path, outline);
    }

    canvas.save();
    canvas.scale(size.width / artboard.width, size.height / artboard.height);

    // The letter lies beneath the inkwell, with its far corner tucked under.
    final paperEdge = dark ? ink : edge;
    wash(_letterShadow, shadow);
    shape(_letter, paper, paperEdge);
    shape(_curl, blend(paper, ink, .27), paperEdge);
    line(_signature, ink);
    wash(_writing, ink);

    // The glass shows a short length of shaft down to the ink line.
    canvas.drawOval(const Rect.fromLTWH(23, 179, 74, 11), fill..color = shadow);
    wash(_bottle, glass);
    wash(_inkSides, blend(primary, shade, dark ? .31 : .1));
    wash(_inkFace, ink);
    wash(_facets, ink.withValues(alpha: .49));
    canvas.drawOval(
      const Rect.fromLTWH(39, 149.5, 42, 5.5),
      fill..color = blend(ink, shade, .38),
    );
    wash(_dippedShaft, blend(paper, glass, .2));
    line(_bevel, blend(glass, glint, .28), .65);
    line(_bottle, edge);
    wash(_reflections, glint);
    wash(_iris, glint);
    line(_foot, glint, .8);

    // The quill passes through the opening, behind the near lip.
    shape(_rim, glint, edge);
    canvas.drawOval(const Rect.fromLTWH(44, 125, 32, 8), fill..color = ink);
    final contour = blend(secondary, colors.onSurface, .22);
    final vane = blend(dark ? base : paper, secondary, dark ? .60 : .31);
    wash(_feather, vane);
    canvas.save();
    canvas.clipPath(_feather);
    wash(_lowerVane, blend(vane, dark ? base : secondary, .22));
    wash(_barbs, blend(vane, contour, .72));
    canvas.restore();
    line(_feather, contour);
    wash(_shaft, glint);
    line(_shaft, blend(secondary, shade, dark ? .6 : .38), .65);
    shape(_collar, blend(paper, NouveauColors.gold, .5), edge);
    line(_collarGlint, glint, 1.55);
    canvas.restore();
  }

  @override
  bool shouldRepaint(_QuillPainter oldDelegate) => oldDelegate.colors != colors;

  // All paths use artboard coordinates and are reused when the palette changes.
  static final _letter = Path()
    ..moveTo(60, 191)
    ..lineTo(118, 155)
    ..cubicTo(154, 160, 179, 151, 185, 151)
    ..cubicTo(192, 151, 196, 158, 194, 164)
    ..quadraticBezierTo(185, 165, 178, 170)
    ..quadraticBezierTo(167, 188, 148, 199)
    ..close();
  static final _letterShadow = _letter.shift(const Offset(2, 1.8));
  static final _curl = Path()
    ..moveTo(178, 170)
    ..cubicTo(182, 162, 184, 151, 190, 152.5)
    ..quadraticBezierTo(196, 156, 194, 164)
    ..quadraticBezierTo(185, 165, 178, 170);
  static final _signature = Path()
    ..moveTo(116, 171)
    ..cubicTo(104, 172, 119, 161, 132, 165)
    ..cubicTo(143, 169, 122, 177, 121, 174)
    ..cubicTo(120, 171, 143, 161, 143, 165)
    ..cubicTo(143, 167, 137, 171, 136, 173)
    ..cubicTo(141, 172, 145, 166, 146, 169)
    ..cubicTo(147, 175, 159, 163, 168, 164);
  static final _writing = Path()
    ..moveTo(105, 180)
    ..cubicTo(120, 175, 140, 184, 159, 177)
    ..cubicTo(142, 186, 121, 177, 105, 180)
    ..moveTo(99, 186)
    ..cubicTo(114, 181, 129, 189, 143, 185)
    ..cubicTo(130, 191, 114, 183, 99, 186);

  static final _bottle = Path()
    ..moveTo(43, 130)
    ..lineTo(77, 130)
    ..cubicTo(76, 144, 80, 143, 90, 148)
    ..quadraticBezierTo(97, 155, 100, 162)
    ..quadraticBezierTo(97, 173, 90, 181)
    ..cubicTo(79, 189, 40, 189, 30, 181)
    ..quadraticBezierTo(23, 173, 20, 162)
    ..quadraticBezierTo(23, 155, 30, 148)
    ..cubicTo(40, 143, 44, 144, 43, 130);
  static final _inkSides = Path()
    ..moveTo(21, 162)
    ..lineTo(39, 152)
    ..lineTo(81, 152)
    ..lineTo(99, 162)
    ..lineTo(89, 180)
    ..quadraticBezierTo(60, 188, 31, 180)
    ..close();
  static final _inkFace = Path()
    ..moveTo(39, 152)
    ..quadraticBezierTo(60, 147, 81, 152)
    ..lineTo(88, 167)
    ..lineTo(76, 182)
    ..quadraticBezierTo(60, 183, 44, 182)
    ..lineTo(32, 167)
    ..close();
  static final _facets = Path()
    ..moveTo(20, 162)
    ..lineTo(32, 167)
    ..lineTo(44, 182)
    ..lineTo(30, 181)
    ..moveTo(100, 162)
    ..lineTo(88, 167)
    ..lineTo(76, 182)
    ..lineTo(90, 181);
  static final _dippedShaft = Path()
    ..moveTo(58, 136)
    ..lineTo(62, 136)
    ..lineTo(55, 155)
    ..lineTo(51, 155);
  static final _bevel = Path()
    ..moveTo(31, 149)
    ..cubicTo(43, 157, 77, 157, 89, 149)
    ..moveTo(20, 162)
    ..lineTo(32, 167)
    ..lineTo(44, 182)
    ..quadraticBezierTo(60, 184, 76, 182)
    ..lineTo(88, 167)
    ..lineTo(100, 162);
  static final _reflections = Path()
    ..moveTo(24, 161)
    ..quadraticBezierTo(29, 151, 38, 147)
    ..lineTo(41, 148)
    ..quadraticBezierTo(30, 158, 24, 161)
    ..moveTo(47, 137)
    ..lineTo(50, 137)
    ..quadraticBezierTo(50, 145, 44, 145)
    ..quadraticBezierTo(47, 143, 47, 137)
    ..moveTo(87, 150)
    ..quadraticBezierTo(93, 154, 97, 160)
    ..quadraticBezierTo(90, 158, 87, 150)
    ..moveTo(70, 137)
    ..lineTo(73, 137)
    ..quadraticBezierTo(72, 142, 77, 145)
    ..quadraticBezierTo(70, 145, 70, 137);
  static final _foot = Path()
    ..moveTo(47, 184)
    ..quadraticBezierTo(54, 185, 66, 184.5);
  static final _iris = Path()
    ..moveTo(60, 169)
    ..cubicTo(60, 165, 53, 164, 60, 159)
    ..cubicTo(67, 164, 60, 165, 60, 169)
    ..moveTo(60, 178)
    ..cubicTo(59, 166, 54, 166, 49, 171)
    ..cubicTo(51, 163, 59, 163, 60, 172)
    ..cubicTo(61, 163, 69, 163, 71, 171)
    ..cubicTo(66, 166, 61, 166, 60, 178)
    ..moveTo(60, 179)
    ..quadraticBezierTo(59, 174, 55, 172)
    ..quadraticBezierTo(59, 172, 60, 176)
    ..quadraticBezierTo(61, 172, 65, 172)
    ..quadraticBezierTo(61, 174, 60, 179);

  static final _rim = Path()..addOval(const Rect.fromLTWH(40, 123, 40, 12));
  static final _collar = Path()
    ..moveTo(40, 129)
    ..cubicTo(40, 137, 80, 137, 80, 129)
    ..lineTo(80, 132)
    ..cubicTo(80, 140, 40, 140, 40, 132)
    ..close();
  static final _collarGlint = Path()
    ..moveTo(47, 135)
    ..lineTo(54, 136);
  static final _shaft = Path()
    ..moveTo(59, 133)
    ..cubicTo(81, 74, 130, 42, 177, 37)
    ..cubicTo(199, 35, 205, 20, 199, 10)
    ..cubicTo(208, 22, 198, 36, 178, 38)
    ..cubicTo(132, 43, 85, 76, 63, 133)
    ..close();
  static final _lowerVane = Path()
    ..moveTo(66, 119)
    ..cubicTo(92, 65, 134, 42, 178, 37)
    ..quadraticBezierTo(206, 33, 200, 10)
    ..lineTo(214, 120)
    ..close();

  // Split vanes taper into the arched tip. Keep the gaps open to the surface.
  static final _feather = Path()
    ..moveTo(67, 119)
    ..quadraticBezierTo(68, 109, 65, 104)
    ..lineTo(68, 108)
    ..quadraticBezierTo(65, 98, 67, 91)
    ..lineTo(70, 101)
    ..cubicTo(69, 87, 73, 71, 88, 62)
    ..quadraticBezierTo(81, 71, 84, 84)
    ..cubicTo(87, 65, 90, 55, 104, 44)
    ..quadraticBezierTo(98, 52, 100, 62)
    ..cubicTo(103, 45, 110, 34, 125, 30)
    ..quadraticBezierTo(114, 36, 111, 53)
    ..cubicTo(121, 29, 137, 20, 162, 24)
    ..quadraticBezierTo(150, 25, 140, 36)
    ..cubicTo(163, 15, 178, 38, 194, 28)
    ..cubicTo(201, 24, 204, 15, 199, 10)
    ..cubicTo(211, 17, 206, 42, 183, 47)
    ..quadraticBezierTo(192, 49, 199, 43)
    ..cubicTo(192, 55, 177, 63, 153, 59)
    ..quadraticBezierTo(164, 70, 176, 60)
    ..cubicTo(159, 89, 131, 58, 111, 74)
    ..quadraticBezierTo(135, 69, 141, 86)
    ..cubicTo(133, 75, 117, 78, 107, 82)
    ..quadraticBezierTo(124, 80, 131, 90)
    ..cubicTo(118, 81, 107, 95, 98, 98)
    ..quadraticBezierTo(107, 96, 111, 91)
    ..cubicTo(101, 108, 84, 99, 72, 115)
    ..quadraticBezierTo(79, 109, 85, 110)
    ..quadraticBezierTo(76, 111, 68, 122)
    ..close();

  static final _barbs = Path()
    ..moveTo(74, 101)
    ..quadraticBezierTo(76, 93, 75, 84)
    ..quadraticBezierTo(78, 93, 74, 101)
    ..moveTo(90, 80)
    ..quadraticBezierTo(94, 74, 94, 64)
    ..quadraticBezierTo(96, 74, 90, 80)
    ..moveTo(115, 59)
    ..quadraticBezierTo(125, 51, 131, 43)
    ..quadraticBezierTo(127, 52, 115, 59)
    ..moveTo(144, 44)
    ..quadraticBezierTo(153, 36, 164, 34)
    ..quadraticBezierTo(153, 37, 144, 44)
    ..moveTo(76, 106)
    ..quadraticBezierTo(82, 95, 95, 94)
    ..quadraticBezierTo(85, 96, 76, 106)
    ..moveTo(87, 92)
    ..quadraticBezierTo(107, 69, 131, 72)
    ..quadraticBezierTo(107, 71, 87, 92)
    ..moveTo(113, 64)
    ..quadraticBezierTo(130, 52, 157, 60)
    ..quadraticBezierTo(132, 54, 113, 64)
    ..moveTo(141, 62)
    ..quadraticBezierTo(163, 72, 170, 66)
    ..quadraticBezierTo(163, 75, 141, 62)
    ..moveTo(154, 47)
    ..quadraticBezierTo(182, 57, 192, 50)
    ..quadraticBezierTo(182, 59, 154, 47);
}
