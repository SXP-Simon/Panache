import 'dart:convert';
import 'dart:math' as math;

import 'package:flutter/foundation.dart';

typedef WriterStudioRequest = ({
  double widthMm,
  double penMm,
  String compensation,
  String mode,
  int? page,
});

enum WriterStudioStrokeKind { native, centerline, extra }

/// A read-only preview of Panache's static, millimetre-based project format.
/// Keep the original file for saving. Re-encoding the drawing would lose
/// precision and could discard project metadata.
class WriterStudioProject {
  const WriterStudioProject._(this.pages);

  final List<WriterStudioPage> pages;

  /// Export the full project as open `panache-plotter` v1 JSON with top-left
  /// millimetre coordinates, precomputed ruling guides, and block bounds.
  String toPlotterJson({
    required double penMm,
    required String mode,
    required String compensation,
  }) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    return jsonEncode({
      'format': 'panache-plotter',
      'version': 1,
      'units': 'mm',
      'origin': 'top_left',
      'pen_mm': _roundMm(penMm),
      'mode': mode,
      'compensation': compensation,
      'pages': [for (final page in pages) page._toPlotterJson()],
    });
  }

  /// Decode large projects off the UI thread where isolates are available.
  static Future<WriterStudioProject> read(
    Uint8List bytes,
    WriterStudioRequest request, {
    int maxPages = 200,
  }) async {
    if (bytes.isEmpty || bytes.length > 24 * 1024 * 1024) _invalid();
    final input = (bytes, request, maxPages);
    if (bytes.length < 128 * 1024) return _decode(input);
    return compute(_decode, input);
  }

  static WriterStudioProject _decode(
    (Uint8List, WriterStudioRequest, int) input,
  ) {
    final (bytes, request, maxPages) = input;
    final root = _object(jsonDecode(utf8.decode(bytes)));
    if (root['format'] != 'writerstudio-project' ||
        root['version'] != 1 ||
        root.keys.any(
          (key) =>
              !const {'format', 'version', 'doc', 'metadata'}.contains(key),
        )) {
      _invalid();
    }
    final doc = _object(root['doc']);
    if (doc.containsKey('pages')) {
      _allow(doc, const {'pages', 'current_page_index'});
      if (doc['current_page_index'] != 0) _invalid();
    }
    final sheets = doc.containsKey('pages') ? _list(doc['pages']) : [doc];
    if (sheets.isEmpty ||
        sheets.length > math.min(maxPages, 200) ||
        (doc.containsKey('pages') && sheets.length < 2) ||
        (request.page != null && sheets.length != 1)) {
      _invalid();
    }
    // The original one-page converter predates the optional Panache statistics.
    List? stats;
    if (root.containsKey('metadata')) {
      final info = _object(_object(root['metadata'])['panache']);
      stats = _list(info['pages']);
      final pen = _number(info['pen_mm'], .1, 2);
      if ((pen - request.penMm).abs() > 1e-8 ||
          info['mode'] != request.mode ||
          info['compensation'] != request.compensation ||
          stats.length != sheets.length) {
        _invalid();
      }
    }
    var pointsLeft = 800000;
    var strokesLeft = 60000;
    final pages = <WriterStudioPage>[];
    for (var i = 0; i < sheets.length; i++) {
      final sheet = _object(sheets[i]);
      _allow(sheet, const {'id', 'name', 'page', 'objects', 'references'});
      final size = _object(sheet['page']);
      _allow(size, const {'width', 'height', 'margin', 'preset_name', 'guide'});
      final width = _number(size['width'], 10, 1000);
      final height = _number(size['height'], 10, 1000);
      if ((width - request.widthMm).abs() > .0001 ||
          size['margin'] != 0 ||
          (sheet['references'] != null &&
              _list(sheet['references']).isNotEmpty)) {
        _invalid();
      }
      final presetName = size.containsKey('preset_name')
          ? _presetName(size['preset_name'])
          : null;
      final guide = size.containsKey('guide') ? _guide(size['guide']) : null;
      final strokes = <Float64List>[];
      final objectCounts = <int>[];
      var n = 0;
      var down = 0.0;
      var up = 0.0;
      var clearance = double.infinity;
      double? lastX;
      var lastY = 0.0;
      for (final value in _list(sheet['objects'])) {
        final object = _object(value);
        // Reject anything we cannot display faithfully. A file with an
        // external reference or transformed geometry is not a Panache export.
        _allow(object, const {
          'name',
          'source',
          'visible',
          'locked',
          'strokes',
          'transform',
        });
        final source = _object(object['source']);
        _allow(source, const {'kind', 'data'});
        if (source['kind'] != 'static' ||
            _object(source['data']).isNotEmpty ||
            object['visible'] != true ||
            object['locked'] != false ||
            !listEquals(_list(object['transform']), const [1, 0, 0, 1, 0, 0])) {
          _invalid();
        }
        final objectStrokes = _list(object['strokes']);
        if (objectStrokes.isEmpty) _invalid();
        objectCounts.add(objectStrokes.length);
        for (final stroke in objectStrokes) {
          final line = _object(stroke);
          _allow(line, const {'pts', 'closed'});
          final raw = _list(line['pts']);
          n += raw.length;
          if (line['closed'] != false ||
              raw.length < 2 ||
              n > 500000 ||
              n > pointsLeft ||
              strokes.length >= 25000 ||
              strokes.length >= strokesLeft) {
            _invalid();
          }
          final xy = Float64List(2 * raw.length);
          for (var j = 0; j < raw.length; j++) {
            final pair = _list(raw[j]);
            if (pair.length != 2) _invalid();
            final x = _number(pair[0], 0, width);
            // WriterStudio's origin is the bottom left, Flutter's the top left.
            final y = height - _number(pair[1], 0, height);
            xy[j * 2] = x;
            xy[j * 2 + 1] = y;
            clearance = math.min(
              clearance,
              math.min(math.min(x, width - x), math.min(y, height - y)),
            );
            if (lastX != null) {
              final dx = x - lastX;
              final dy = y - lastY;
              final length = math.sqrt(dx * dx + dy * dy);
              if (j == 0) {
                up += length;
              } else {
                down += length;
              }
            }
            lastX = x;
            lastY = y;
          }
          strokes.add(xy);
        }
      }
      if (strokes.isEmpty || down <= 0) _invalid();
      pointsLeft -= n;
      strokesLeft -= strokes.length;
      final number = request.page ?? i + 1;
      int? native;
      int? extra;
      List<WriterStudioStrokeKind>? kinds;
      if (stats != null) {
        final entry = _object(stats[i]);
        native = _count(entry['native_strokes']);
        extra = _count(entry['extra_strokes']);
        final declared = _number(entry['pen_down_mm'], 0, double.maxFinite);
        if ((declared - down).abs() > .001 ||
            entry['page'] != number ||
            entry['strokes'] != strokes.length ||
            native + extra > strokes.length) {
          _invalid();
        }
        if (entry.containsKey('stroke_kinds')) {
          kinds = _strokeKinds(
            entry['stroke_kinds'],
            strokes.length,
            native,
            extra,
          );
        }
      }
      pages.add(
        WriterStudioPage._(
          number: number,
          widthMm: width,
          heightMm: height,
          strokes: strokes,
          objectStrokeCounts: List.unmodifiable(objectCounts),
          penDownMm: down,
          penUpMm: up,
          nativeStrokes: native,
          extraStrokes: extra,
          strokeKinds: kinds,
          nearEdge: clearance < request.penMm / 2,
          presetName: presetName,
          guide: guide,
        ),
      );
    }
    return WriterStudioProject._(pages);
  }
}

class WriterStudioGuide {
  const WriterStudioGuide({
    required this.style,
    required this.lineSpacing,
    required this.topMargin,
    required this.bottomMargin,
    required this.leftMargin,
    required this.rightMargin,
  });

  final String style;
  final double lineSpacing;
  final double topMargin;
  final double bottomMargin;
  final double leftMargin;
  final double rightMargin;
}

class WriterStudioPage {
  const WriterStudioPage._({
    required this.number,
    required this.widthMm,
    required this.heightMm,
    required this.strokes,
    required this.objectStrokeCounts,
    required this.penDownMm,
    required this.penUpMm,
    required this.nativeStrokes,
    required this.extraStrokes,
    required this.strokeKinds,
    required this.nearEdge,
    this.presetName,
    this.guide,
  });
  final int number;
  final double widthMm, heightMm;

  /// One flat [x, y, ...] array per pen-down path in display coordinates (mm).
  final List<Float64List> strokes;
  final List<int> objectStrokeCounts;
  final double penDownMm, penUpMm;
  final int? nativeStrokes, extraStrokes;

  /// Indexed in final drawing order. Totals in older files cannot recover
  /// that order after routing, so a missing map must remain unknown.
  final List<WriterStudioStrokeKind>? strokeKinds;
  final bool nearEdge;
  final String? presetName;
  final WriterStudioGuide? guide;

  /// Export this sheet as a 1:1 physical-millimetre single-line SVG matching
  /// Rust `Project::write_svg`.
  String toSvg({required double penMm}) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    final w = _svgMm(widthMm);
    final h = _svgMm(heightMm);
    final pen = _svgMm(penMm);
    final out = StringBuffer()
      ..writeln('<?xml version="1.0" encoding="UTF-8"?>')
      ..writeln(
        '<svg xmlns="http://www.w3.org/2000/svg" width="${w}mm" height="${h}mm" viewBox="0 0 $w $h">',
      )
      ..writeln(
        '  <g fill="none" stroke="#162f45" stroke-width="$pen" stroke-linecap="round" stroke-linejoin="round">',
      );
    final groups = objectStrokeCounts.isEmpty
        ? [strokes.length]
        : objectStrokeCounts;
    final single = groups.length == 1;
    var offset = 0;
    for (var k = 0; k < groups.length; k++) {
      final count = groups[k];
      final d = StringBuffer();
      for (var i = offset; i < offset + count; i++) {
        final line = strokes[i];
        d
          ..write('M')
          ..write(_svgMm(line[0]))
          ..write(' ')
          ..write(_svgMm(line[1]));
        for (var j = 2; j < line.length; j += 2) {
          d
            ..write('L')
            ..write(_svgMm(line[j]))
            ..write(' ')
            ..write(_svgMm(line[j + 1]));
        }
      }
      offset += count;
      if (d.isNotEmpty) {
        final id = single ? 'panache' : 'panache-${k + 1}';
        out.writeln('    <path id="$id" d="$d"/>');
      }
    }
    out
      ..writeln('  </g>')
      ..writeln('</svg>');
    return out.toString();
  }

  /// Tight ink bounding box `[minX, minY, maxX, maxY]` in top-left mm coordinates.
  List<double>? get inkBboxMm {
    var minX = double.infinity;
    var minY = double.infinity;
    var maxX = double.negativeInfinity;
    var maxY = double.negativeInfinity;
    for (final line in strokes) {
      for (var i = 0; i + 1 < line.length; i += 2) {
        final x = line[i];
        final y = line[i + 1];
        if (x < minX) minX = x;
        if (y < minY) minY = y;
        if (x > maxX) maxX = x;
        if (y > maxY) maxY = y;
      }
    }
    if (!minX.isFinite) return null;
    return [_roundMm(minX), _roundMm(minY), _roundMm(maxX), _roundMm(maxY)];
  }

  /// Estimate total plotting duration in seconds under a trapezoidal velocity
  /// profile matching Rust `Project::estimate_duration_seconds`.
  double estimatedSeconds({bool servo = false}) {
    const drawFeed = 1800.0;
    const travelFeed = 3000.0;
    const accel = 500.0;
    final liftS = servo ? 2.0 * (0.12 + 0.02) : 2.0 * 3.0 / (600.0 / 60.0);
    var totalS = 0.0;
    var cx = 0.0;
    var cy = 0.0;
    for (final line in strokes) {
      if (line.length < 4) continue;
      final count = line.length ~/ 2;
      double xAt(int i) => line[i * 2].clamp(0.0, widthMm);
      double yAt(int i) => (heightMm - line[i * 2 + 1]).clamp(0.0, heightMm);
      final sx = xAt(0);
      final sy = yAt(0);
      totalS += _segDuration(
        math.sqrt((sx - cx) * (sx - cx) + (sy - cy) * (sy - cy)),
        travelFeed,
        accel,
      ) + liftS;
      var len = 0.0;
      for (var i = 1; i < count; i++) {
        final dx = xAt(i) - xAt(i - 1);
        final dy = yAt(i) - yAt(i - 1);
        len += math.sqrt(dx * dx + dy * dy);
      }
      for (var i = 1; i < count; i++) {
        final dx = xAt(i) - xAt(i - 1);
        final dy = yAt(i) - yAt(i - 1);
        final d = math.sqrt(dx * dx + dy * dy);
        var feed = drawFeed;
        if (len < 1.0) {
          feed *= 0.65;
        } else if (i + 1 < count) {
          final bx = xAt(i + 1) - xAt(i);
          final by = yAt(i + 1) - yAt(i);
          final la = d;
          final lb = math.sqrt(bx * bx + by * by);
          if (la > 1e-5 && lb > 1e-5) {
            final cos = ((dx * bx + dy * by) / (la * lb)).clamp(-1.0, 1.0);
            if (cos < 0.2588) {
              feed *= (0.45 + 0.55 * ((cos + 1.0) / 1.2588)).clamp(0.45, 1.0);
            }
          }
        }
        totalS += _segDuration(d, feed, accel);
      }
      cx = xAt(count - 1);
      cy = yAt(count - 1);
    }
    return totalS + _segDuration(math.sqrt(cx * cx + cy * cy), travelFeed, accel);
  }

  /// Export a pen-up dry-run framing rectangle around this page's ink bounds.
  String toFramingGcode({required double penMm, bool servo = false}) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    final top = inkBboxMm ?? const [0.0, 0.0, 0.0, 0.0];
    final x0 = top[0].clamp(0.0, widthMm);
    final x1 = top[2].clamp(0.0, widthMm);
    final y0 = (heightMm - top[3]).clamp(0.0, heightMm);
    final y1 = (heightMm - top[1]).clamp(0.0, heightMm);
    final frameSecs = _framingSeconds(x0, y0, x1, y1);
    final out = StringBuffer()
      ..writeln('; Panache Offline GRBL G-code')
      ..writeln(
        '; Sheet: ${_gcodeMm(widthMm)} x ${_gcodeMm(heightMm)} mm, pen=${_gcodeMm(penMm)} mm',
      )
      ..writeln(
        '; Lift: ${servo ? 'servo_pwm' : 'z_axis'}, mode=frame, origin=bottom_left',
      )
      ..writeln(
        '; Bounds: ${_gcodeMm(x0)}..${_gcodeMm(x1)}, ${_gcodeMm(y0)}..${_gcodeMm(y1)} mm',
      )
      ..writeln('; Est. time: ${_fmtDuration(frameSecs)}')
      ..writeln('; Offline only: verify origin, pen height & travel.')
      ..writeln('G21')
      ..writeln('G90');
    if (servo) {
      out
        ..writeln('M3 S30')
        ..writeln('G4 P0.12');
    } else {
      out.writeln('G0 Z3');
    }
    out.writeln('; Pen-up dry-run framing rectangle');
    for (final (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)]) {
      out.writeln('G0 X${_gcodeMm(x)} Y${_gcodeMm(y)}');
    }
    out.writeln('G0 X0 Y0');
    if (servo) out.writeln('M5');
    out.writeln('M2');
    return out.toString();
  }

  /// Export this sheet as offline deterministic GRBL 1.1 G-code (bottom-left
  /// origin, Z-axis lift or SG90/MG90S servo PWM, corner slowdown, < 72 chars/line).
  String toGcode({required double penMm, bool servo = false}) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    const drawFeed = 1800.0;
    final top = inkBboxMm ?? const [0.0, 0.0, 0.0, 0.0];
    final bx0 = top[0].clamp(0.0, widthMm);
    final bx1 = top[2].clamp(0.0, widthMm);
    final by0 = (heightMm - top[3]).clamp(0.0, heightMm);
    final by1 = (heightMm - top[1]).clamp(0.0, heightMm);
    final estSecs = estimatedSeconds(servo: servo);
    final out = StringBuffer()
      ..writeln('; Panache Offline GRBL G-code')
      ..writeln(
        '; Page $number: ${_gcodeMm(widthMm)} x ${_gcodeMm(heightMm)} mm, pen=${_gcodeMm(penMm)} mm',
      )
      ..writeln(
        '; Lift: ${servo ? 'servo_pwm' : 'z_axis'}, mode=plot, origin=bottom_left',
      )
      ..writeln(
        '; Bounds: ${_gcodeMm(bx0)}..${_gcodeMm(bx1)}, ${_gcodeMm(by0)}..${_gcodeMm(by1)} mm',
      )
      ..writeln(
        '; Travel: strokes=${strokes.length}, pen_down=${_gcodeMm(penDownMm)} mm',
      )
      ..writeln('; Est. time: ${_fmtDuration(estSecs)}')
      ..writeln('; Offline only: verify origin, pen height & travel.')
      ..writeln('G21')
      ..writeln('G90');
    void writePenUp() {
      if (servo) {
        out
          ..writeln('M3 S30')
          ..writeln('G4 P0.12');
      } else {
        out.writeln('G0 Z3');
      }
    }

    void writePenDown() {
      if (servo) {
        out
          ..writeln('M3 S90')
          ..writeln('G4 P0.12');
      } else {
        out.writeln('G1 Z0 F600');
      }
    }

    writePenUp();
    double? lastFeed;
    for (final line in strokes) {
      if (line.length < 4) continue;
      final count = line.length ~/ 2;
      double xAt(int i) => line[i * 2].clamp(0.0, widthMm);
      double yAt(int i) => (heightMm - line[i * 2 + 1]).clamp(0.0, heightMm);
      var total = 0.0;
      for (var i = 1; i < count; i++) {
        final dx = xAt(i) - xAt(i - 1);
        final dy = yAt(i) - yAt(i - 1);
        total += math.sqrt(dx * dx + dy * dy);
      }
      out.writeln('G0 X${_gcodeMm(xAt(0))} Y${_gcodeMm(yAt(0))}');
      writePenDown();
      if (!servo) lastFeed = null;
      for (var i = 1; i < count; i++) {
        var feed = drawFeed;
        if (total < 1.0) {
          feed *= 0.65;
        } else if (i + 1 < count) {
          final ax = xAt(i) - xAt(i - 1);
          final ay = yAt(i) - yAt(i - 1);
          final bx = xAt(i + 1) - xAt(i);
          final by = yAt(i + 1) - yAt(i);
          final la = math.sqrt(ax * ax + ay * ay);
          final lb = math.sqrt(bx * bx + by * by);
          if (la > 1e-5 && lb > 1e-5) {
            final cos = ((ax * bx + ay * by) / (la * lb)).clamp(-1.0, 1.0);
            if (cos < 0.2588) {
              final factor = (0.45 + 0.55 * ((cos + 1.0) / 1.2588)).clamp(
                0.45,
                1.0,
              );
              feed *= factor;
            }
          }
        }
        final x = _gcodeMm(xAt(i));
        final y = _gcodeMm(yAt(i));
        if (lastFeed == null || (lastFeed - feed).abs() >= 1.0) {
          out.writeln('G1 X$x Y$y F${_gcodeMm(feed)}');
          lastFeed = feed;
        } else {
          out.writeln('G1 X$x Y$y');
        }
      }
      writePenUp();
    }
    out.writeln('G0 X0 Y0');
    if (servo) out.writeln('M5');
    out.writeln('M2');
    return out.toString();
  }

  /// Export this sheet as offline deterministic classic HP-GL (40 integer
  /// units/mm, pure ASCII, `< 72` chars/line, zero `-0`).
  /// Because `.wsproj` v1 omits per-stroke ink color, the preview dialog emits
  /// single-pen `SP1;`; Rust/HTTP/bridge/MCP exports map colors to `SP1..SP8`.
  String toHpgl({required double penMm, bool topLeft = false}) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    const unitsPerMm = 40.0;
    const maxLineLen = 71;
    int toUnits(double mm) {
      final u = (mm * unitsPerMm).round();
      return u == 0 ? 0 : u;
    }

    String pairAt(Float64List line, int i) {
      final x = line[i * 2].clamp(0.0, widthMm);
      final rawY = line[i * 2 + 1];
      final y = (topLeft ? rawY : heightMm - rawY).clamp(0.0, heightMm);
      return '${toUnits(x)},${toUnits(y)}';
    }

    final out = StringBuffer()
      ..writeln('IN;')
      ..writeln('SP1;');
    for (final line in strokes) {
      if (line.length < 4) continue;
      final count = line.length ~/ 2;
      out.writeln('PU${pairAt(line, 0)};');
      var buf = '';
      for (var i = 1; i < count; i++) {
        final pair = pairAt(line, i);
        if (buf.isEmpty) {
          buf = 'PD$pair';
        } else if (buf.length + 1 + pair.length + 1 <= maxLineLen) {
          buf = '$buf,$pair';
        } else {
          out.writeln('$buf;');
          buf = 'PD$pair';
        }
      }
      if (buf.isNotEmpty) out.writeln('$buf;');
    }
    out
      ..writeln('PU0,0;')
      ..writeln('SP0;');
    return out.toString();
  }

  Map<String, dynamic> _toPlotterJson() {
    final groups = objectStrokeCounts.isEmpty
        ? [strokes.length]
        : objectStrokeCounts;
    final single = groups.length == 1;
    final blocks = <Map<String, dynamic>>[];
    var offset = 0;
    for (var k = 0; k < groups.length; k++) {
      final count = groups[k];
      var minX = double.infinity;
      var minY = double.infinity;
      var maxX = double.negativeInfinity;
      var maxY = double.negativeInfinity;
      final blockStrokes = <Map<String, dynamic>>[];
      for (var i = offset; i < offset + count; i++) {
        final line = strokes[i];
        final pts = <List<double>>[];
        for (var j = 0; j < line.length; j += 2) {
          final x = _roundMm(line[j]);
          final y = _roundMm(line[j + 1]);
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
          pts.add([x, y]);
        }
        final kind = switch (strokeKinds?[i]) {
          WriterStudioStrokeKind.native => 'native',
          WriterStudioStrokeKind.extra => 'extra',
          _ => 'centerline',
        };
        blockStrokes.add({
          'kind': kind,
          'pts': pts,
          'pressure': List<double>.filled(pts.length, 0.9),
        });
      }
      offset += count;
      blocks.add({
        'id': single ? 'panache' : 'panache-${k + 1}',
        'name': single ? 'Panache' : 'Panache ${k + 1}',
        'bbox_mm': minX.isFinite ? [minX, minY, maxX, maxY] : [0, 0, 0, 0],
        'strokes': blockStrokes,
      });
    }
    final g = guide;
    final rulingY = <double>[];
    if (g != null && g.style == 'lines' && g.lineSpacing > 0) {
      final maxY = heightMm - g.bottomMargin + 1e-6;
      for (var y = g.topMargin; y <= maxY && rulingY.length < 2000; y += g.lineSpacing) {
        rulingY.add(_roundMm(y));
      }
    }
    final native = nativeStrokes ?? 0;
    final extra = extraStrokes ?? 0;
    final centerline = math.max(0, strokes.length - native - extra);
    return {
      'page': number,
      'width_mm': _roundMm(widthMm),
      'height_mm': _roundMm(heightMm),
      if (presetName != null) 'preset_name': presetName,
      'guide': {
        'style': g?.style ?? 'none',
        'line_spacing_mm': _roundMm(g?.lineSpacing ?? 0),
        'top_margin_mm': _roundMm(g?.topMargin ?? 0),
        'bottom_margin_mm': _roundMm(g?.bottomMargin ?? 0),
        'left_margin_mm': _roundMm(g?.leftMargin ?? 0),
        'right_margin_mm': _roundMm(g?.rightMargin ?? 0),
        'ruling_y_mm': rulingY,
        'reference_only': true,
      },
      'stats': {
        'strokes': strokes.length,
        'native_strokes': native,
        'centerline_strokes': centerline,
        'extra_strokes': extra,
        'pen_down_mm': _roundMm(penDownMm),
        'air_travel_mm': _roundMm(penUpMm),
        'ink_bbox_mm': inkBboxMm ?? [0, 0, 0, 0],
        'estimated_seconds': (estimatedSeconds() * 10).roundToDouble() / 10,
      },
      'blocks': blocks,
    };
  }
}

double _segDuration(double distMm, double feedMmMin, double accelMmS2) {
  if (distMm <= 1e-6) return 0.0;
  final v = math.max(feedMmMin / 60.0, 0.1);
  final a = math.max(accelMmS2, 1.0);
  final rampDist = (v * v) / a;
  if (distMm < rampDist) return 2.0 * math.sqrt(distMm / a);
  return (distMm / v) + (v / a);
}

double _framingSeconds(double x0, double y0, double x1, double y1) {
  const travelFeed = 3000.0;
  const accel = 500.0;
  final corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1), (x0, y0)];
  var secs = _segDuration(
    math.sqrt(corners[0].$1 * corners[0].$1 + corners[0].$2 * corners[0].$2),
    travelFeed,
    accel,
  );
  for (var i = 1; i < corners.length; i++) {
    final dx = corners[i].$1 - corners[i - 1].$1;
    final dy = corners[i].$2 - corners[i - 1].$2;
    secs += _segDuration(math.sqrt(dx * dx + dy * dy), travelFeed, accel);
  }
  return secs +
      _segDuration(
        math.sqrt(corners[4].$1 * corners[4].$1 + corners[4].$2 * corners[4].$2),
        travelFeed,
        accel,
      );
}

String _fmtDuration(double seconds) {
  final rounded = math.max(0.0, seconds).round();
  final mins = rounded ~/ 60;
  final secs = rounded % 60;
  if (mins > 0) {
    return '${mins}m ${secs.toString().padLeft(2, '0')}s (${rounded}s)';
  }
  return '${secs}s';
}

double _roundMm(double value) {
  final rounded = (value * 10000).roundToDouble() / 10000;
  return rounded == 0 ? 0.0 : rounded;
}

String _gcodeMm(double value) {
  final rounded = (value * 1000).roundToDouble() / 1000;
  final clean = rounded == 0 ? 0.0 : rounded;
  if ((clean - clean.roundToDouble()).abs() < 1e-9) {
    return '${clean.round()}';
  }
  return clean.toStringAsFixed(3).replaceFirst(RegExp(r'\.?0+$'), '');
}

String _svgMm(double value) {
  final clean = _roundMm(value);
  if ((clean - clean.roundToDouble()).abs() < 1e-9) {
    return '${clean.round()}';
  }
  return clean.toStringAsFixed(4).replaceFirst(RegExp(r'\.?0+$'), '');
}

const _guideKeys = {
  'style',
  'grid_x',
  'grid_y',
  'line_spacing',
  'double_gap',
  'top_margin',
  'bottom_margin',
  'left_margin',
  'right_margin',
  'baseline_offset',
  'line_width',
  'color',
  'rotation',
};

String? _presetName(Object? value) {
  if (value is! String) _invalid();
  return value.isEmpty ? null : value;
}

WriterStudioGuide _guide(Object? value) {
  final map = _object(value);
  if (map.length != _guideKeys.length) _invalid();
  _allow(map, _guideKeys);
  final style = map['style'];
  if (style is! String ||
      !const {'grid', 'lines', 'double_lines', 'none'}.contains(style)) {
    _invalid();
  }
  _number(map['grid_x'], 1, 500);
  _number(map['grid_y'], 1, 500);
  final spacing = _number(map['line_spacing'], 2, 100);
  _number(map['double_gap'], 0.5, 20);
  final top = _number(map['top_margin'], 0, 200);
  final bottom = _number(map['bottom_margin'], 0, 200);
  final left = _number(map['left_margin'], 0, 200);
  final right = _number(map['right_margin'], 0, 200);
  _number(map['baseline_offset'], -20, 20);
  _number(map['line_width'], 0.5, 6);
  final color = map['color'];
  if (color is! String ||
      (color.isNotEmpty &&
          !RegExp(r'^#([0-9a-fA-F]{3}|[0-9a-fA-F]{6})$').hasMatch(color))) {
    _invalid();
  }
  final rotation = map['rotation'];
  if (rotation is! int || !const {0, 90, 180, 270}.contains(rotation)) {
    _invalid();
  }
  return WriterStudioGuide(
    style: style,
    lineSpacing: spacing,
    topMargin: top,
    bottomMargin: bottom,
    leftMargin: left,
    rightMargin: right,
  );
}

List<WriterStudioStrokeKind> _strokeKinds(
  Object? value,
  int total,
  int native,
  int extra,
) {
  if (value is! String || value.length != total) _invalid();
  final kinds = List<WriterStudioStrokeKind>.generate(total, (i) {
    return switch (value[i]) {
      'N' => WriterStudioStrokeKind.native,
      'C' => WriterStudioStrokeKind.centerline,
      'E' => WriterStudioStrokeKind.extra,
      _ => _invalid(),
    };
  }, growable: false);
  // An exact total plus these two counts also establishes the centerline count.
  if (kinds.where((k) => k == WriterStudioStrokeKind.native).length != native ||
      kinds.where((k) => k == WriterStudioStrokeKind.extra).length != extra) {
    _invalid();
  }
  return kinds;
}

void _allow(Map<String, dynamic> object, Set<String> keys) {
  if (object.keys.any((key) => !keys.contains(key))) _invalid();
}

Never _invalid() => throw const FormatException('Invalid WriterStudio project');
Map<String, dynamic> _object(Object? v) =>
    v is Map<String, dynamic> ? v : _invalid();
List _list(Object? v) => v is List ? v : _invalid();
int _count(Object? v) => v is int && v >= 0 ? v : _invalid();
double _number(Object? v, double min, double max) =>
    v is num && v.isFinite && v >= min && v <= max ? v.toDouble() : _invalid();
