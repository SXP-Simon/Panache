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
}

String _svgMm(double value) {
  final rounded = (value * 10000).roundToDouble() / 10000;
  final clean = rounded == 0 ? 0.0 : rounded;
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
