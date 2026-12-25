import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:zoom_probe/project.dart';
import 'package:zoom_probe/plain.dart' as plain;
import 'package:zoom_probe/g16.dart' as g16;
import 'package:zoom_probe/g32.dart' as g32;
import 'package:zoom_probe/g64.dart' as g64;

import 'probe_test.dart' show names, output, size;

// Count the actual paths sent to drawPath, ignoring the paper and its shadow.
class _Capture implements Canvas {
  final paths = <Path>[];

  @override
  void drawPath(Path path, Paint paint) => paths.add(path);

  @override
  dynamic noSuchMethod(Invocation invocation) {}
}

int checkReuse(CustomPainter painter) {
  final first = _Capture(), second = _Capture();
  painter.paint(first, size);
  painter.paint(second, size * 2);
  expect(first.paths, isNotEmpty);
  expect(second.paths.length, first.paths.length);
  for (var i = 0; i < first.paths.length; i++) {
    if (!identical(first.paths[i], second.paths[i])) {
      fail('Rebuilt a path while changing the scale');
    }
  }
  // Release this throwaway trial's geometry after all timing and assertions.
  // Do not hold a hundred copies of the 500,000-point sheet waiting for GC.
  for (final path in first.paths) {
    path.reset();
  }
  return first.paths.length;
}

(int, int) record(CustomPainter painter) {
  final timer = Stopwatch()..start();
  final recording = ui.PictureRecorder();
  painter.paint(Canvas(recording), size);
  final picture = recording.endRecording();
  timer.stop();
  final bytes = picture.approximateBytesUsed;
  picture.dispose();
  return (timer.elapsedMicroseconds, bytes);
}

void main() {
  testWidgets(
    'measure fresh page paths, the first color split and display list',
    (t) async {
      final order = jsonDecode(File('order.json').readAsStringSync()) as List;
      final inputs = jsonDecode(File('cases.json').readAsStringSync()) as List;
      final raw = StringBuffer(
        'sheet,round,position,group,build_us,ink_record_us,first_colors_us,next_colors_us,ink_paths,color_paths,ink_picture_bytes,color_picture_bytes\n',
      );
      const factories = [
        plain.makePainter,
        g16.makePainter,
        g32.makePainter,
        g64.makePainter,
      ];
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
        for (int pass = -1; pass < order.length; pass++) {
          for (int position = 0; position < names.length; position++) {
            final id = pass < 0 ? position : order[pass][position] as int;
            // Let the engine release native resources from the previous sample.
            await t.runAsync(() => Future<void>.delayed(Duration.zero));
            final timer = Stopwatch()..start();
            final build = factories[id](page, pen);
            timer.stop();
            final ink = build(false);
            final colors = build(true);
            final (inkRecord, inkBytes) = record(ink);
            final (split, colorBytes) = record(colors);
            final (again, _) = record(colors);
            final numInk = checkReuse(ink);
            final numColors = checkReuse(colors);
            if (pass < 0) continue;
            raw.writeln(
              '$name,$pass,$position,${names[id]},${timer.elapsedMicroseconds},$inkRecord,$split,$again,$numInk,$numColors,$inkBytes,$colorBytes',
            );
          }
        }
        File('$output/build.csv').writeAsStringSync(raw.toString());
        print('completed $name path reuse');
      }
    },
    timeout: const Timeout(Duration(minutes: 8)),
  );
}
