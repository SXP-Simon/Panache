import 'dart:async';
import 'dart:convert';
import 'dart:io';
import 'dart:ui' as ui;

import 'package:flutter/scheduler.dart';

String get benchMode =>
    Platform.environment['PANACHE_BENCH_MODE'] ??
    const String.fromEnvironment('BENCH_MODE', defaultValue: 'far');
final _timings = <ui.FrameTiming>[];
int _first = 0;
void benchStart() {
  _first = ui.PlatformDispatcher.instance.frameData.frameNumber;
  SchedulerBinding.instance.addTimingsCallback(_collect);
}

void _collect(List<ui.FrameTiming> batch) => _timings.addAll(batch);

void benchFinish(String report) {
  final last = ui.PlatformDispatcher.instance.frameData.frameNumber;
  Timer(const Duration(seconds: 2), () {
    SchedulerBinding.instance.removeTimingsCallback(_collect);
    final data = jsonDecode(report) as Map<String, dynamic>;
    final frames = _timings.where(
      (f) => f.frameNumber >= _first && f.frameNumber < last,
    );
    data['refresh_hz'] =
        ui.PlatformDispatcher.instance.implicitView?.display.refreshRate;
    data['raster_us'] = [
      for (final f in frames) f.rasterDuration.inMicroseconds,
    ];
    data['build_us'] = [for (final f in frames) f.buildDuration.inMicroseconds];
    final encoded = jsonEncode(data);
    final output = Platform.environment['PANACHE_BENCH_OUTPUT'];
    if (output != null) File(output).writeAsStringSync(encoded);
    print('PANACHE_DRAG ' + encoded);
  });
}
