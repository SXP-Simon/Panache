import 'dart:convert';
import 'dart:io';
import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter/rendering.dart';
import 'package:flutter_test/flutter_test.dart';

import 'package:zoom_probe/project.dart';
import 'package:zoom_probe/plain.dart' as plain;
import 'package:zoom_probe/g16.dart' as g16;
import 'package:zoom_probe/g32.dart' as g32;
import 'package:zoom_probe/g64.dart' as g64;

const size = Size(320, 376);
const dpr = 2.0;
const names = ['plain', '16', '32', '64'];
const dx = [0.0, -24.0, 24.0, -48.0, 48.0, 72.0];
final output = Platform.environment['BATCH_OUTPUT']!;
final raw = StringBuffer(
  'sheet,view,zoom,round,dx,position,group,readback_ms\n',
);
final pixels = StringBuffer(
  'sheet,view,zoom,group,area_px,changed_px,over8_px,over32_px,peak_ch,mae_percent,red_delta_per_ink_percent\n',
);

void compare(
  String prefix,
  WriterStudioPage page,
  double zoom,
  Uint8List ref,
  Uint8List now,
) {
  // Only count pixels on the sheet, excluding the background around long paper.
  final fit = math.min(
    (size.width - 24) / page.widthMm,
    (size.height - 24) / page.heightMm,
  );
  final width = (size.width * dpr).round(),
      height = (size.height * dpr).round();
  final x0 = math.max(
    0,
    ((size.width - page.widthMm * fit * zoom) * dpr / 2).ceil() + 1,
  );
  final y0 = math.max(
    0,
    ((size.height - page.heightMm * fit * zoom) * dpr / 2).ceil() + 1,
  );
  int ae = 0, over8 = 0, over32 = 0, peak = 0, total = 0, delta = 0, signal = 0;
  final a = ref.buffer.asUint32List(ref.offsetInBytes);
  final b = now.buffer.asUint32List(now.offsetInBytes);
  for (int y = y0; y < height - y0; y++) {
    for (int x = x0; x < width - x0; x++) {
      final i = y * width + x;
      final j = 4 * i;
      signal += 255 - ref[j];
      if (a[i] == b[i]) continue;
      final dr = (ref[j] - now[j]).abs();
      final dg = (ref[j + 1] - now[j + 1]).abs();
      final db = (ref[j + 2] - now[j + 2]).abs();
      final diff = math.max(dr, math.max(dg, db));
      ae++;
      if (diff > 8) over8++;
      if (diff > 32) over32++;
      peak = math.max(peak, diff);
      total += dr + dg + db;
      delta += dr;
    }
  }
  if (signal == 0) throw StateError('No ink visible at $prefix');
  final area = (width - 2 * x0) * (height - 2 * y0);
  final mae = 100 * total / (area * 3 * 255);
  pixels.writeln(
    '$prefix,$area,$ae,$over8,$over32,$peak,${mae.toStringAsFixed(6)},${(100 * delta / signal).toStringAsFixed(6)}',
  );
}

Future<void> crop(ui.Image image, String name) async {
  // Copy native pixel centers 1:1. No scaling or smoothing.
  const w = 320, h = 172;
  final recorder = ui.PictureRecorder();
  final canvas = Canvas(recorder);
  canvas.drawImage(
    image,
    Offset((w - image.width) / 2, (h - image.height) / 2),
    Paint()..filterQuality = FilterQuality.none,
  );
  final picture = recorder.endRecording();
  final clipped = await picture.toImage(w, h);
  final bytes = (await clipped.toByteData(format: ui.ImageByteFormat.png))!;
  File('$output/$name.png').writeAsBytesSync(
    bytes.buffer.asUint8List(bytes.offsetInBytes, bytes.lengthInBytes),
  );
  clipped.dispose();
  picture.dispose();
}

void main() {
  testWidgets('compare four WriterStudio painters on the same canvas', (
    t,
  ) async {
    t.view.devicePixelRatio = 1;
    t.view.physicalSize = size;
    addTearDown(t.view.resetDevicePixelRatio);
    addTearDown(t.view.resetPhysicalSize);
    // All 24 permutations. Every renderer occupies each position six times.
    final order = jsonDecode(File('order.json').readAsStringSync()) as List;
    final inputs = jsonDecode(File('cases.json').readAsStringSync()) as List;
    for (final spec in inputs) {
      final name = spec['name'] as String;
      final bytes = File('$name.wsproj').readAsBytesSync();
      final pen = (spec['pen'] as num).toDouble();
      final project = (await t.runAsync(
        () => WriterStudioProject.read(bytes, (
          widthMm: (spec['width'] as num).toDouble(),
          penMm: pen,
          compensation: 'light',
          mode: 'hybrid',
          page: 1,
        )),
      ))!;
      final page = project.pages.single;
      expect(page.strokes.length, spec['paths']);
      final keys = List.generate(names.length, (_) => GlobalKey());
      final controllers = List.generate(
        names.length,
        (_) => TransformationController(),
      );
      final builders = [
        plain.makePainter(page, pen),
        g16.makePainter(page, pen),
        g32.makePainter(page, pen),
        g64.makePainter(page, pen),
      ];
      for (final colors in [false, true]) {
        final mode = colors ? 'colors' : 'ink';
        await t.pumpWidget(
          Directionality(
            textDirection: TextDirection.ltr,
            child: Stack(
              fit: StackFit.expand,
              children: [
                for (int id = 0; id < names.length; id++)
                  RepaintBoundary(
                    key: keys[id],
                    child: ColoredBox(
                      color: const Color(0xffeeeef2),
                      child: InteractiveViewer(
                        transformationController: controllers[id],
                        maxScale: 48,
                        child: CustomPaint(
                          size: size,
                          painter: builders[id](colors),
                        ),
                      ),
                    ),
                  ),
              ],
            ),
          ),
        );
        await t.pumpAndSettle();
        for (final mag in [1, 4, 12, if (!name.startsWith('a4')) 41]) {
          final zoom = mag.toDouble();
          for (int pass = -1; pass < order.length; pass++) {
            final delta = Offset(
              pass < 0 || zoom == 1 ? 0 : dx[pass % dx.length],
              0,
            );
            final offset = size.center(Offset.zero) * (1 - zoom) + delta;
            for (final ctrl in controllers) {
              ctrl.value = Matrix4.identity()
                ..translateByDouble(offset.dx, offset.dy, 0, 1)
                ..scaleByDouble(zoom, zoom, zoom, 1);
            }
            await t.pumpAndSettle();
            await t.runAsync(() async {
              Uint8List? reference;
              for (int position = 0; position < names.length; position++) {
                final id = pass < 0 ? position : order[pass][position] as int;
                final node =
                    keys[id].currentContext!.findRenderObject()!
                        as RenderRepaintBoundary;
                final watch = Stopwatch()..start();
                final image = await node.toImage(pixelRatio: dpr);
                final buffer = (await image.toByteData(
                  format: ui.ImageByteFormat.rawRgba,
                ))!;
                watch.stop();
                final data = buffer.buffer.asUint8List(
                  buffer.offsetInBytes,
                  buffer.lengthInBytes,
                );
                if (pass < 0) {
                  if (id == 0) {
                    reference = data;
                  } else {
                    compare(
                      '$name,$mode,$mag,${names[id]}',
                      page,
                      zoom,
                      reference!,
                      data,
                    );
                  }
                  if ((name == 'a4' && mag == 1 && !colors) ||
                      (name == 'a4' && mag == 12 && colors) ||
                      (name == 'notes' && mag == 41 && colors) ||
                      (name == 'limit' && mag == 41 && !colors)) {
                    await crop(image, '$name-$mode-$mag-${names[id]}');
                  }
                } else {
                  raw.writeln(
                    '$name,$mode,$mag,$pass,${delta.dx},$position,${names[id]},${watch.elapsedMicroseconds / 1000}',
                  );
                }
                image.dispose();
              }
            });
          }
          print('completed $name $mode ${mag}x');
          File('$output/readbacks.csv').writeAsStringSync(raw.toString());
          File('$output/pixels.csv').writeAsStringSync(pixels.toString());
        }
      }
      await t.pumpWidget(const SizedBox.shrink());
      for (final ctrl in controllers) {
        ctrl.dispose();
      }
    }
  }, timeout: const Timeout(Duration(minutes: 8)));
}
