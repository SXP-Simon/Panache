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
      ink.add(line);
      lifts.moveTo(line[line.length - 2], line.last);
    }
  }
  final WriterStudioPage page;
  late final ink = _inkLayer();
  _InkLayer _inkLayer() => _InkLayer(page.strokes.length > 1024);
  final lifts = Path();

  double fit(Size size) => math.min(
    (size.width - 24) / page.widthMm,
    (size.height - 24) / page.heightMm,
  );

  // Materialize the diagnostic layers only when requested, for this page.
  late final byKind = _split();

  Map<WriterStudioStrokeKind, _InkLayer> _split() {
    final kinds = page.strokeKinds!;
    final layers = <WriterStudioStrokeKind, _InkLayer>{};
    for (var i = 0; i < kinds.length; i++) {
      layers.putIfAbsent(kinds[i], _inkLayer).add(page.strokes[i]);
    }
    return layers;
  }
}

// Consecutive strokes tend to be near each other after routing. Keeping
// small groups lets the rasterizer reject whole off-screen paths at high zoom.
class _InkLayer {
  _InkLayer(this.batch);
  final bool batch;
  final paths = <Path>[];
  int _count = 0;

  void add(List<double> line) {
    if (paths.isEmpty || (batch && _count == 16)) {
      paths.add(Path());
      _count = 0;
    }
    _count++;
    final path = paths.last;
    path.moveTo(line[0], line[1]);
    for (var i = 2; i < line.length; i += 2) {
      path.lineTo(line[i], line[i + 1]);
    }
  }

  void draw(Canvas canvas, Paint paint) {
    for (final path in paths) {
      canvas.drawPath(path, paint);
    }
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
          path.draw(canvas, pen..color = kind.color);
        }
      }
    } else {
      paths.ink.draw(canvas, pen..color = const Color(0xff162f45));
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
