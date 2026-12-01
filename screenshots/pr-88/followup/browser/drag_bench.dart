import 'dart:convert';
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/scheduler.dart';
import 'package:image/image.dart' as img;

import 'models/fine_edit.dart';
import 'models/ink_page.dart';
import 'utils/fine_raster.dart';
import 'widgets/fine_preview_painter.dart';
import 'bench_hooks_native.dart'
    if (dart.library.js_interop) 'bench_hooks_web.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  const cols = 25, rows = 30, w = 24;
  final paper = img.Image(width: 1654, height: 2339, numChannels: 4);
  img.fill(paper, color: img.ColorRgba8(252, 250, 248, 255));
  final atlas = img.Image(width: w * cols, height: w * rows, numChannels: 4);
  final glyphs = <FineGlyph>[];
  for (var row = 0; row < rows; row++) {
    for (var col = 0; col < cols; col++) {
      final id = row * cols + col,
          ax = col * w,
          ay = row * w,
          x = 36 + col * 64,
          y = 36 + row * 76;
      glyphs.add(FineGlyph(id, x, y, w, w, ax, ay, y + w, null));
      for (var dy = 0; dy < w; dy++) {
        for (var dx = 0; dx < w; dx++) {
          final a = (dx - dy).abs() <= 1 || dx == w ~/ 2
              ? 255
              : (dx - dy).abs() == 2
              ? 90
              : 0;
          atlas.setPixelRgba(ax + dx, ay + dy, a, 0, 0, 255);
        }
      }
    }
  }
  final raster = await FineRaster.decode(
    InkPage(
      Uint8List.fromList(img.encodePng(paper)),
      null,
      fine: FinePage(
        '0' * 64,
        Uint8List.fromList(img.encodePng(atlas)),
        glyphs,
      ),
    ),
  );
  await raster.prepare(defaultInkLook, {});
  final committed = await raster.render({}, defaultInkLook);
  runApp(
    DragBench(raster, (
      image: committed,
      edits: const <int, FineAdjustment>{},
      look: defaultInkLook,
    )),
  );
}

class DragBench extends StatefulWidget {
  const DragBench(this.raster, this.frame, {super.key});
  final FineRaster raster;
  final FineFrame frame;
  @override
  State<DragBench> createState() => _DragState();
}

class _DragState extends State<DragBench> {
  final intervals = <double>[];
  int frame = 0;
  Duration? last;
  final mode = benchMode;

  @override
  void initState() {
    super.initState();
    SchedulerBinding.instance.scheduleFrameCallback(tick);
  }

  void tick(Duration now) {
    if (frame == 20) benchStart();
    if (frame > 20) intervals.add((now - last!).inMicroseconds / 1000);
    last = now;
    if (frame == 110) {
      benchFinish(jsonEncode({'mode': mode, 'interval_ms': intervals}));
      return;
    }
    setState(() => frame++);
    SchedulerBinding.instance.scheduleFrameCallback(tick);
  }

  @override
  Widget build(BuildContext context) {
    final edits = <int, FineAdjustment>{};
    final ids = mode == 'far'
        ? [0, 749]
        : mode == 'dense'
        ? List.generate(512, (i) => i)
        : [0, 1];
    final outlines = <Rect>{};
    for (final id in ids) {
      final edit = (
        id: id,
        dx: 2 + frame % 19,
        dy: 4 + frame % 9,
        scale: 100,
        angle: 0,
        opacity: 100,
        opacityRamp: null,
        color: null,
        thickness: 0,
        softness: 0,
        warp: null,
      );
      edits[id] = edit;
      outlines.add(FinePose(widget.raster.page.glyphs[id], edit).bounds);
    }
    return ColoredBox(
      color: const Color(0xff888888),
      child: Center(
        child: SizedBox(
          width: 662,
          height: 936,
          child: CustomPaint(
            painter: FinePreviewPainter(
              widget.raster,
              widget.frame,
              defaultInkLook,
              edits,
              draft: true,
              outlines: outlines,
              corners: null,
              handleScale: 1,
              box: null,
              lasso: const [],
              color: const Color(0xff336699),
            ),
          ),
        ),
      ),
    );
  }
}
