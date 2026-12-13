import 'dart:ui' as ui;

import 'package:flutter/gestures.dart';
import 'package:flutter/material.dart';

import '../models/guided_session.dart';

/// One input pointer at a time. Relative event time survives pauses and edits.
class HandwritingInput {
  WrittenForm strokes = [];
  int? _pointer, _start;
  bool invalid = false;
  bool get drawing => _pointer != null;
  int get length => strokes.fold(0, (n, s) => n + s.points.length);
  void undo() {
    if (!drawing && strokes.isNotEmpty) strokes.removeLast();
    invalid = false;
  }

  void replace(WrittenForm form) {
    if (drawing) return;
    strokes = form;
    invalid = false;
  }

  void record(PointerEvent e, double width) {
    if (e is PointerDownEvent) {
      if (drawing) return;
      if (strokes.length >= 40 || length >= 512) {
        invalid = true;
        return;
      }
      _pointer = e.pointer;
      strokes.add(WrittenStroke([], 0));
    }
    if (_pointer != e.pointer) return;
    if (e is PointerCancelEvent) {
      _pointer = null;
      undo();
      return;
    }
    final now = e.timeStamp.inMilliseconds;
    _start ??= now;
    final elapsed = (now - _start!).clamp(0, 0x7fffffff);
    final stroke = strokes.last;
    stroke.end = elapsed;
    final path = stroke.points;
    final x = (e.localPosition.dx * 1000 / width).round().clamp(0, 1000);
    final y = (e.localPosition.dy * 1000 / width).round().clamp(0, 1000);
    final pressureRange = e.pressureMax - e.pressureMin;
    // The default touch/mouse pressure is always 1. Do not invent samples.
    final reportsPressure =
        (e.kind == PointerDeviceKind.stylus ||
            e.kind == PointerDeviceKind.touch) &&
        pressureRange.isFinite &&
        pressureRange > 0 &&
        e.pressure.isFinite &&
        (e.pressure != 1 || e.pressureMax != 1 || e.pressureMin != 0);
    if (path.isEmpty ||
        (path.last[0] - x).abs() + (path.last[1] - y).abs() >= 10) {
      if (length < 512) {
        path.add([
          x,
          y,
          elapsed,
          if (reportsPressure)
            ((e.pressure - e.pressureMin) * 1000 / pressureRange).round().clamp(
              0,
              1000,
            ),
        ]);
      } else {
        invalid = true;
      }
    }
    if (e is PointerUpEvent) {
      _pointer = null;
      if (path.length < 2) undo();
    }
  }
}

class HandwritingPad extends StatelessWidget {
  const HandwritingPad({
    super.key,
    required this.input,
    required this.onChanged,
  });
  final HandwritingInput input;
  final VoidCallback onChanged;
  @override
  Widget build(BuildContext context) => AspectRatio(
    aspectRatio: 1,
    child: Builder(
      builder: (context) {
        void event(PointerEvent e) {
          input.record(e, context.size!.width);
          onChanged();
        }

        return Listener(
          key: const ValueKey('hand-pad'),
          behavior: HitTestBehavior.opaque,
          onPointerDown: event,
          onPointerMove: event,
          onPointerCancel: event,
          onPointerUp: event,
          child: RawGestureDetector(
            gestures: {
              EagerGestureRecognizer:
                  GestureRecognizerFactoryWithHandlers<EagerGestureRecognizer>(
                    EagerGestureRecognizer.new,
                    (_) {},
                  ),
            },
            child: CustomPaint(
              painter: _Pad(input.strokes, Theme.of(context).colorScheme),
            ),
          ),
        );
      },
    ),
  );
}

class _Pad extends CustomPainter {
  _Pad(this.strokes, this.colors);
  final WrittenForm strokes;
  final ColorScheme colors;
  @override
  void paint(Canvas canvas, Size size) {
    final guide = Paint()
      ..style = PaintingStyle.stroke
      ..color = colors.outlineVariant;
    canvas.drawRect(Offset.zero & size, guide);
    canvas.drawLine(
      Offset(size.width / 2, 0),
      Offset(size.width / 2, size.height),
      guide,
    );
    canvas.drawLine(
      Offset(0, size.height / 2),
      Offset(size.width, size.height / 2),
      guide,
    );
    canvas.scale(size.width / 1000);
    drawForm(canvas, strokes, colors.onSurface);
  }

  @override
  bool shouldRepaint(_Pad oldDelegate) => true;
}

void drawForm(Canvas canvas, WrittenForm form, Color color) {
  final pen = Paint()
    ..color = color
    ..strokeWidth = 28
    ..strokeCap = StrokeCap.round;
  Offset at(List<int> p) => Offset(p[0].toDouble(), p[1].toDouble());
  for (final stroke in form) {
    for (var i = 1; i < stroke.points.length; i++) {
      canvas.drawLine(at(stroke.points[i - 1]), at(stroke.points[i]), pen);
    }
  }
}

/// Produce a clean alpha sheet without guides or dynamic pen information.
Future<ui.Image> renderGuidedSheet(GuidedSession session) async {
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder);
  for (final (i, form) in session.forms.indexed) {
    canvas.save();
    canvas.translate((i % 6) * 200.0 + 14, (i ~/ 6) * 200.0 + 14);
    canvas.scale(.172);
    drawForm(canvas, form, const Color(0xff202833));
    canvas.restore();
  }
  final picture = recorder.endRecording();
  try {
    return await picture.toImage(1200, 800);
  } finally {
    picture.dispose();
  }
}
