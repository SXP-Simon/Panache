// WriterStudio page painter for the offline benchmark. See README.md.
import 'dart:math' as math;

import 'package:flutter/material.dart';

import 'project.dart';

extension on WriterStudioStrokeKind {
  Color get color => switch (this) {
    WriterStudioStrokeKind.native => const Color(0xff00745d),
    WriterStudioStrokeKind.centerline => const Color(0xff2549a0),
    WriterStudioStrokeKind.extra => const Color(0xffbc1d65),
  };
}

class _PagePaths {
  _PagePaths(this.page) {
    for (final line in page.strokes) {
      if (line != page.strokes.first) lifts.lineTo(line[0], line[1]);
      _append(ink, line);
      lifts.moveTo(line[line.length - 2], line.last);
    }
  }
  final WriterStudioPage page;
  final ink = Path();
  final lifts = Path();

  double fit(Size size) => math.min(
    (size.width - 24) / page.widthMm,
    (size.height - 24) / page.heightMm,
  );

  // Materialize the diagnostic layers only when requested, for this page.
  late final byKind = _split();

  static void _append(Path path, List<double> line) {
    path.moveTo(line[0], line[1]);
    for (var i = 2; i < line.length; i += 2) {
      path.lineTo(line[i], line[i + 1]);
    }
  }

  Map<WriterStudioStrokeKind, Path> _split() {
    final kinds = page.strokeKinds!;
    final layers = <WriterStudioStrokeKind, Path>{};
    for (var i = 0; i < kinds.length; i++) {
      _append(layers.putIfAbsent(kinds[i], Path.new), page.strokes[i]);
    }
    return layers;
  }
}

class _PlotPainter extends CustomPainter {
  const _PlotPainter(this.paths, this.penMm, this.travel, this.colored);
  final _PagePaths paths;
  final double penMm;
  final bool travel, colored;

  @override
  void paint(Canvas canvas, Size size) {
    final page = paths.page;
    final scale = paths.fit(size);
    if (scale <= 0) return;
    final paper = Rect.fromCenter(
      center: size.center(Offset.zero),
      width: page.widthMm * scale,
      height: page.heightMm * scale,
    );
    canvas.drawShadow(Path()..addRect(paper), Colors.black38, 4, false);
    canvas.drawRect(paper, Paint()..color = Colors.white);
    canvas.save();
    canvas.clipRect(paper);
    canvas.translate(paper.left, paper.top);
    canvas.scale(scale);
    if (travel) {
      canvas.drawPath(
        paths.lifts,
        Paint()
          ..color = const Color(0x9fce5a1f)
          ..style = PaintingStyle.stroke
          ..strokeWidth = .19,
      );
    }
    final pen = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = penMm
      ..strokeCap = StrokeCap.round
      ..strokeJoin = StrokeJoin.round;
    if (colored) {
      // Show extra passes on top even where they touch a centerline.
      for (final kind in WriterStudioStrokeKind.values) {
        if (paths.byKind[kind] case final path?) {
          canvas.drawPath(path, pen..color = kind.color);
        }
      }
    } else {
      canvas.drawPath(paths.ink, pen..color = const Color(0xff162f45));
    }
    canvas.restore();
  }

  @override
  bool shouldRepaint(_PlotPainter oldDelegate) =>
      oldDelegate.paths != paths ||
      oldDelegate.penMm != penMm ||
      oldDelegate.travel != travel ||
      oldDelegate.colored != colored;
}

CustomPainter Function(bool colors) makePainter(
  WriterStudioPage page,
  double penMm,
) {
  final paths = _PagePaths(page);
  return (colors) => _PlotPainter(paths, penMm, false, colors);
}
