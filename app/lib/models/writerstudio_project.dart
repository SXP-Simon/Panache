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
    double? maxSegmentMm,
  }) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    if (maxSegmentMm != null &&
        (!maxSegmentMm.isFinite || maxSegmentMm < 0.1 || maxSegmentMm > 50.0)) {
      throw ArgumentError.value(
        maxSegmentMm,
        'maxSegmentMm',
        'must be between 0.1 and 50.0',
      );
    }
    final budget = [2000000];
    return jsonEncode({
      'format': 'panache-plotter',
      'version': 1,
      'units': 'mm',
      'origin': 'top_left',
      'pen_mm': _roundMm(penMm),
      if (maxSegmentMm != null) 'max_segment_mm': _roundMm(maxSegmentMm),
      'mode': mode,
      'compensation': compensation,
      'pages': [
        for (final page in pages)
          page._toPlotterJson(
            compensation: compensation,
            maxSegmentMm: maxSegmentMm,
            remainingPts: budget,
          ),
      ],
    });
  }

  /// Build a deterministic 4-block pure-vector hardware calibration sheet as
  /// WriterStudio v1 `.wsproj` UTF-8 bytes matching Rust `calibration.rs`.
  static Uint8List calibrationBytes({
    required double widthMm,
    required double heightMm,
    required double penMm,
    String mode = 'hybrid',
    String compensation = 'off',
    int page = 1,
  }) {
    if (!widthMm.isFinite || widthMm < 80 || widthMm > 1000) {
      throw ArgumentError.value(widthMm, 'widthMm', 'must be between 80 and 1000');
    }
    if (!heightMm.isFinite || heightMm < 80 || heightMm > 1000) {
      throw ArgumentError.value(heightMm, 'heightMm', 'must be between 80 and 1000');
    }
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    final w = _roundMm(widthMm);
    final h = _roundMm(heightMm);
    final margin = (math.min(w, h) * 0.08).clamp(8.0, 15.0);
    final usableW = w - 2.0 * margin;
    final usableH = h - 2.0 * margin;
    final top = h - margin;
    final bot = margin;
    final arm = (usableH * 0.025).clamp(2.2, 3.8);
    var totalStrokes = 0;
    var penDownMm = 0.0;

    List<Map<String, dynamic>> makeBlock(void Function(void Function(List<List<double>>) add) build) {
      final list = <Map<String, dynamic>>[];
      void add(List<List<double>> raw) {
        if (raw.length < 2) return;
        final pts = [
          for (final p in raw) [_roundMm(p[0]), _roundMm(p[1])],
        ];
        for (var i = 1; i < pts.length; i++) {
          final dx = pts[i][0] - pts[i - 1][0];
          final dy = pts[i][1] - pts[i - 1][1];
          penDownMm += math.sqrt(dx * dx + dy * dy);
        }
        totalStrokes++;
        list.add({'pts': pts, 'closed': false});
      }
      build(add);
      return list;
    }

    void crosshair(void Function(List<List<double>>) add, double cx, double cy) {
      add([
        [cx - arm, cy],
        [cx + arm, cy],
      ]);
      add([
        [cx, cy - arm],
        [cx, cy + arm],
      ]);
    }

    final blocks = <List<Map<String, dynamic>>>[
      // Block 1: fiducial A + orthogonal 5 / 10 mm scale ruler.
      makeBlock((add) {
        final ax = margin;
        final ay = top;
        crosshair(add, ax, ay);
        final ruleX0 = math.min(ax + arm + 3.0, w - margin - 10.0);
        final ruleX1 = w - margin;
        final ruleY = top - arm * 0.2;
        add([
          [ruleX0, ruleY],
          [ruleX1, ruleY],
        ]);
        final spanX = math.max(0.0, ruleX1 - ruleX0);
        var step = 0.0;
        var tick = 0;
        while (step <= spanX + 1e-6) {
          final tx = ruleX0 + math.min(step, spanX);
          final len = tick.isEven
              ? (usableH * 0.032).clamp(2.5, 5.5)
              : (usableH * 0.018).clamp(1.4, 3.2);
          add([
            [tx, ruleY],
            [tx, ruleY - len],
          ]);
          step += 5.0;
          tick++;
        }
        final vruleY0 = top - arm - 3.0;
        final vruleY1 = math.max(top - usableH * 0.17, vruleY0 - 20.0);
        add([
          [ax, vruleY0],
          [ax, vruleY1],
        ]);
        final spanY = math.max(0.0, vruleY0 - vruleY1);
        var ystep = 0.0;
        var vtick = 0;
        while (ystep <= spanY + 1e-6) {
          final ty = vruleY0 - math.min(ystep, spanY);
          final len = vtick.isEven ? 4.5 : 2.5;
          add([
            [ax, ty],
            [ax + len, ty],
          ]);
          ystep += 5.0;
          vtick++;
        }
      }),
      // Block 2: nib overlap gauge (0.15..0.50 mm parallel H & V pairs).
      makeBlock((add) {
        const gaps = [0.15, 0.20, 0.25, 0.30, 0.35, 0.40, 0.50];
        final b2Top = top - usableH * 0.25;
        final b2Bot = top - usableH * 0.44;
        final b2H = b2Top - b2Bot;
        final hLen = (usableW * 0.40).clamp(14.0, 26.0);
        final hX0 = margin + 4.0;
        for (var i = 0; i < gaps.length; i++) {
          final yc = b2Top - (i / (gaps.length - 1)) * b2H;
          final g = gaps[i] * 0.5;
          add([
            [hX0, yc + g],
            [hX0 + hLen, yc + g],
          ]);
          add([
            [hX0, yc - g],
            [hX0 + hLen, yc - g],
          ]);
        }
        final vX0 = margin + usableW * 0.56;
        final vSpan = usableW * 0.40;
        for (var i = 0; i < gaps.length; i++) {
          final xc = vX0 + (i / (gaps.length - 1)) * vSpan;
          final g = gaps[i] * 0.5;
          add([
            [xc - g, b2Top],
            [xc - g, b2Bot],
          ]);
          add([
            [xc + g, b2Top],
            [xc + g, b2Bot],
          ]);
        }
      }),
      // Block 3: lift timing & dot_dwell_ms ladder (4.0..0.05 mm marks).
      makeBlock((add) {
        const marks = [4.0, 2.0, 1.0, 0.45, 0.20, 0.05];
        const cols = 5;
        final b3Top = top - usableH * 0.51;
        final b3Bot = top - usableH * 0.70;
        final b3H = b3Top - b3Bot;
        final colStep = usableW / cols;
        for (var row = 0; row < marks.length; row++) {
          final y = b3Top - (row / (marks.length - 1)) * b3H;
          final half = marks[row] * 0.5;
          for (var col = 0; col < cols; col++) {
            final xc = margin + (col + 0.5) * colStep;
            add([
              [xc - half, y],
              [xc + half, y],
            ]);
          }
        }
      }),
      // Block 4: CCW 11-o'clock circles, chevrons, 3-stroke `口`, and fiducial B.
      makeBlock((add) {
        final b4Top = top - usableH * 0.78;
        final b4Bot = bot;
        final b4H = b4Top - b4Bot;
        final b4Mid = 0.5 * (b4Top + b4Bot);
        final maxR = math.min(b4H * 0.34, usableW * 0.055).clamp(1.2, 4.0);
        final radii = [
          math.min(1.0, maxR * 0.25),
          math.min(2.0, maxR * 0.55),
          maxR,
        ];
        final circleGap = usableW * 0.025;
        var cx = margin + usableW * 0.02;
        const start = 2.0 * math.pi / 3.0;
        const segs = 24;
        for (final r in radii) {
          cx += r;
          add([
            for (var i = 0; i <= segs; i++)
              [
                cx + r * math.cos(start + 2.0 * math.pi * i / segs),
                b4Mid + r * math.sin(start + 2.0 * math.pi * i / segs),
              ],
          ]);
          cx += r + circleGap;
        }
        final leg = math.min(b4H * 0.62, usableW * 0.075).clamp(3.6, 11.0);
        const angles = [90.0, 60.0, 30.0];
        for (var k = 0; k < angles.length; k++) {
          final apexX = margin + usableW * (0.42 + k * 0.12);
          final apexY = b4Mid - leg * 0.42;
          final half = (angles[k] * 0.5) * math.pi / 180.0;
          add([
            [apexX - leg * math.sin(half), apexY + leg * math.cos(half)],
            [apexX, apexY],
            [apexX + leg * math.sin(half), apexY + leg * math.cos(half)],
          ]);
        }
        final sq = math.min(b4H * 0.45, usableW * 0.09).clamp(3.2, 5.5);
        final sx = margin + usableW * 0.74;
        final sy = b4Mid - sq * 0.5;
        add([
          [sx, sy + sq],
          [sx, sy],
        ]);
        add([
          [sx, sy + sq],
          [sx + sq, sy + sq],
          [sx + sq, sy],
        ]);
        add([
          [sx, sy],
          [sx + sq, sy],
        ]);
        crosshair(add, w - margin, bot);
      }),
    ];

    final pageMap = <String, dynamic>{
      'width': w,
      'height': h,
      'margin': 0,
      'guide': {
        'style': 'none',
        'grid_x': 10.0,
        'grid_y': 10.0,
        'line_spacing': 8.0,
        'double_gap': 2.0,
        'top_margin': 20.0,
        'bottom_margin': 15.0,
        'left_margin': 10.0,
        'right_margin': 10.0,
        'baseline_offset': 0.0,
        'line_width': 1.2,
        'color': '',
        'rotation': 0,
      },
    };
    const presets = [
      ('A0', 841.0, 1189.0),
      ('A1', 594.0, 841.0),
      ('A2', 420.0, 594.0),
      ('A3', 297.0, 420.0),
      ('A4', 210.0, 297.0),
      ('A5', 148.0, 210.0),
      ('A6', 105.0, 148.0),
      ('B0', 1000.0, 1414.0),
      ('B1', 707.0, 1000.0),
      ('B2', 500.0, 707.0),
      ('B3', 353.0, 500.0),
      ('B4', 250.0, 353.0),
      ('B5', 176.0, 250.0),
      ('Letter', 215.9, 279.4),
      ('Legal', 215.9, 355.6),
      ('Tabloid', 279.4, 431.8),
      ('照片 4×6 英寸', 101.6, 152.4),
      ('明信片 100×148', 100.0, 148.0),
      ('正方形 200', 200.0, 200.0),
    ];
    for (final (name, pw, ph) in presets) {
      if (((w - pw).abs() <= 0.15 && (h - ph).abs() <= 0.15) ||
          ((w - ph).abs() <= 0.15 && (h - pw).abs() <= 0.15)) {
        pageMap['preset_name'] = name;
        break;
      }
    }

    final doc = {
      'format': 'writerstudio-project',
      'version': 1,
      'doc': {
        'page': pageMap,
        'objects': [
          for (var i = 0; i < blocks.length; i++)
            {
              'name': 'Panache ${i + 1}',
              'source': {'kind': 'static', 'data': <String, dynamic>{}},
              'strokes': blocks[i],
              'transform': [1, 0, 0, 1, 0, 0],
              'visible': true,
              'locked': false,
            },
        ],
      },
      'metadata': {
        'panache': {
          'pen_mm': _roundMm(penMm),
          'mode': mode,
          'compensation': compensation,
          'pages': [
            {
              'page': page,
              'strokes': totalStrokes,
              'native_strokes': totalStrokes,
              'extra_strokes': 0,
              'pen_down_mm': _roundMm(penDownMm),
              'stroke_kinds': 'N' * totalStrokes,
            },
          ],
        },
      },
    };
    return Uint8List.fromList(utf8.encode(jsonEncode(doc)));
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
      final strokeWidths = <Float64List?>[];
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
          _allow(line, const {'pts', 'closed', 'widths'});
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
          Float64List? widths;
          if (line.containsKey('widths')) {
            if (request.compensation != 'pressure') {
              _invalid();
            }
            final rawW = _list(line['widths']);
            if (rawW.length != raw.length) _invalid();
            widths = Float64List(rawW.length);
            for (var j = 0; j < rawW.length; j++) {
              widths[j] = _number(rawW[j], 1e-4, 20);
            }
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
          strokeWidths.add(widths);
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
            native + extra > strokes.length ||
            ((request.compensation == 'off' ||
                    request.compensation == 'pressure') &&
                extra != 0)) {
          _invalid();
        }
        if (entry.containsKey('stroke_kinds')) {
          kinds = _strokeKinds(
            entry['stroke_kinds'],
            strokes.length,
            native,
            extra,
          );
          for (var k = 0; k < kinds.length; k++) {
            if (kinds[k] != WriterStudioStrokeKind.centerline &&
                strokeWidths[k] != null) {
              _invalid();
            }
          }
        }
      }
      pages.add(
        WriterStudioPage._(
          number: number,
          widthMm: width,
          heightMm: height,
          strokes: strokes,
          strokeWidths: strokeWidths,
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
    this.strokeWidths = const [],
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

  /// Optional per-point ink width (mm) aligned with [strokes], emitted only in
  /// `pressure` mode for WriterStudio's dynamic Z-axis pressure control.
  final List<Float64List?> strokeWidths;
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
  double estimatedSeconds({bool servo = false, double mergeGapMm = 0}) {
    if (!mergeGapMm.isFinite || mergeGapMm < 0 || mergeGapMm > 1.0) {
      throw ArgumentError.value(mergeGapMm, 'mergeGapMm', 'must be between 0 and 1.0');
    }
    const drawFeed = 1800.0;
    const travelFeed = 3000.0;
    const accel = 500.0;
    final liftS = servo ? 2.0 * (0.12 + 0.02) : 2.0 * 3.0 / (600.0 / 60.0);
    var totalS = 0.0;
    var cx = 0.0;
    var cy = 0.0;
    var hasPrev = false;
    for (final line in strokes) {
      if (line.length < 4) continue;
      final count = line.length ~/ 2;
      double xAt(int i) => line[i * 2].clamp(0.0, widthMm);
      double yAt(int i) => (heightMm - line[i * 2 + 1]).clamp(0.0, heightMm);
      final sx = xAt(0);
      final sy = yAt(0);
      final gap = math.sqrt((sx - cx) * (sx - cx) + (sy - cy) * (sy - cy));
      final chained = mergeGapMm > 0 && hasPrev && gap <= mergeGapMm;
      if (chained) {
        totalS += _segDuration(gap, drawFeed, accel);
      } else {
        totalS += _segDuration(gap, travelFeed, accel) + liftS;
      }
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
      hasPrev = true;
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
  String toGcode({
    required double penMm,
    bool servo = false,
    double mergeGapMm = 0,
  }) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    if (!mergeGapMm.isFinite || mergeGapMm < 0 || mergeGapMm > 1.0) {
      throw ArgumentError.value(mergeGapMm, 'mergeGapMm', 'must be between 0 and 1.0');
    }
    const drawFeed = 1800.0;
    final top = inkBboxMm ?? const [0.0, 0.0, 0.0, 0.0];
    final bx0 = top[0].clamp(0.0, widthMm);
    final bx1 = top[2].clamp(0.0, widthMm);
    final by0 = (heightMm - top[3]).clamp(0.0, heightMm);
    final by1 = (heightMm - top[1]).clamp(0.0, heightMm);
    final estSecs = estimatedSeconds(servo: servo, mergeGapMm: mergeGapMm);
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

    final active = [for (final line in strokes) if (line.length >= 4) line];
    double xOf(Float64List line, int i) => line[i * 2].clamp(0.0, widthMm);
    double yOf(Float64List line, int i) => (heightMm - line[i * 2 + 1]).clamp(0.0, heightMm);
    final chainedPrev = List<bool>.generate(active.length, (k) {
      if (mergeGapMm <= 0 || k == 0) return false;
      final prev = active[k - 1];
      final cur = active[k];
      final pi = (prev.length ~/ 2) - 1;
      final dx = xOf(cur, 0) - xOf(prev, pi);
      final dy = yOf(cur, 0) - yOf(prev, pi);
      return math.sqrt(dx * dx + dy * dy) <= mergeGapMm;
    });

    writePenUp();
    double? lastFeed;
    double? prevEndX;
    double? prevEndY;
    for (var k = 0; k < active.length; k++) {
      final line = active[k];
      final count = line.length ~/ 2;
      final fromPrev = chainedPrev[k];
      final toNext = k + 1 < active.length && chainedPrev[k + 1];
      double xAt(int i) => xOf(line, i);
      double yAt(int i) => yOf(line, i);
      var total = 0.0;
      for (var i = 1; i < count; i++) {
        final dx = xAt(i) - xAt(i - 1);
        final dy = yAt(i) - yAt(i - 1);
        total += math.sqrt(dx * dx + dy * dy);
      }
      if (fromPrev && prevEndX != null && prevEndY != null) {
        final gap = math.sqrt(
          (xAt(0) - prevEndX) * (xAt(0) - prevEndX) +
              (yAt(0) - prevEndY) * (yAt(0) - prevEndY),
        );
        final x = _gcodeMm(xAt(0));
        final y = _gcodeMm(yAt(0));
        if (gap > 1e-6 && (x != _gcodeMm(prevEndX) || y != _gcodeMm(prevEndY))) {
          if (lastFeed == null || (lastFeed - drawFeed).abs() >= 1.0) {
            out.writeln('G1 X$x Y$y F${_gcodeMm(drawFeed)}');
            lastFeed = drawFeed;
          } else {
            out.writeln('G1 X$x Y$y');
          }
        }
      } else {
        out.writeln('G0 X${_gcodeMm(xAt(0))} Y${_gcodeMm(yAt(0))}');
        writePenDown();
        if (!servo) lastFeed = null;
      }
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
      prevEndX = xAt(count - 1);
      prevEndY = yAt(count - 1);
      if (!toNext) writePenUp();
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
  String toHpgl({
    required double penMm,
    bool topLeft = false,
    double mergeGapMm = 0,
  }) {
    if (!penMm.isFinite || penMm < 0.1 || penMm > 2.0) {
      throw ArgumentError.value(penMm, 'penMm', 'must be between 0.1 and 2.0');
    }
    if (!mergeGapMm.isFinite || mergeGapMm < 0 || mergeGapMm > 1.0) {
      throw ArgumentError.value(mergeGapMm, 'mergeGapMm', 'must be between 0 and 1.0');
    }
    const unitsPerMm = 40.0;
    const maxLineLen = 71;
    int toUnits(double mm) {
      final u = (mm * unitsPerMm).round();
      return u == 0 ? 0 : u;
    }

    (double, double) ptAt(Float64List line, int i) {
      final x = line[i * 2].clamp(0.0, widthMm);
      final rawY = line[i * 2 + 1];
      final y = (topLeft ? rawY : heightMm - rawY).clamp(0.0, heightMm);
      return (x, y);
    }

    String pairOf((double, double) p) => '${toUnits(p.$1)},${toUnits(p.$2)}';

    final out = StringBuffer()
      ..writeln('IN;')
      ..writeln('SP1;');
    var buf = '';
    void pushPair(String pair) {
      if (buf.isEmpty) {
        buf = 'PD$pair';
      } else if (buf.length + 1 + pair.length + 1 <= maxLineLen) {
        buf = '$buf,$pair';
      } else {
        out.writeln('$buf;');
        buf = 'PD$pair';
      }
    }

    void flushBuf() {
      if (buf.isNotEmpty) {
        out.writeln('$buf;');
        buf = '';
      }
    }

    (double, double)? prevEnd;
    String? prevEndPair;
    for (final line in strokes) {
      if (line.length < 4) continue;
      final count = line.length ~/ 2;
      final start = ptAt(line, 0);
      final startPair = pairOf(start);
      final chained = mergeGapMm > 0 &&
          prevEnd != null &&
          math.sqrt(
                (start.$1 - prevEnd.$1) * (start.$1 - prevEnd.$1) +
                    (start.$2 - prevEnd.$2) * (start.$2 - prevEnd.$2),
              ) <=
              mergeGapMm;
      if (chained) {
        if (prevEndPair != startPair) pushPair(startPair);
      } else {
        flushBuf();
        out.writeln('PU$startPair;');
      }
      var lastPt = start;
      var lastPair = startPair;
      for (var i = 1; i < count; i++) {
        lastPt = ptAt(line, i);
        lastPair = pairOf(lastPt);
        pushPair(lastPair);
      }
      prevEnd = lastPt;
      prevEndPair = lastPair;
    }
    flushBuf();
    out
      ..writeln('PU0,0;')
      ..writeln('SP0;');
    return out.toString();
  }

  Map<String, dynamic> _toPlotterJson({
    required String compensation,
    double? maxSegmentMm,
    required List<int> remainingPts,
  }) {
    final groups = objectStrokeCounts.isEmpty
        ? [strokes.length]
        : objectStrokeCounts;
    final single = groups.length == 1;
    final blocks = <Map<String, dynamic>>[];
    const defaultColor = '#162f45';
    final useWidths = compensation == 'pressure';
    final allWidths = <double>[];
    if (useWidths) {
      for (var i = 0; i < strokes.length; i++) {
        final kind = strokeKinds?[i];
        if (kind == WriterStudioStrokeKind.native ||
            kind == WriterStudioStrokeKind.extra ||
            strokes[i].length < 4) {
          continue;
        }
        final ws = i < strokeWidths.length ? strokeWidths[i] : null;
        if (ws == null || ws.length * 2 != strokes[i].length) continue;
        for (final w in ws) {
          if (w.isFinite && w > 0) allWidths.add(_roundMm(w.clamp(0.05, 10.0)));
        }
      }
    }
    double? wLo;
    double? wHi;
    if (allWidths.isNotEmpty) {
      allWidths.sort();
      wLo = _quantileSorted(allWidths, 0.05);
      wHi = _quantileSorted(allWidths, 0.95);
    }
    var totalStrokesOut = 0;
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
        final rawPts = <List<double>>[];
        for (var j = 0; j < line.length; j += 2) {
          final x = _roundMm(line[j]);
          final y = _roundMm(line[j + 1]);
          if (x < minX) minX = x;
          if (y < minY) minY = y;
          if (x > maxX) maxX = x;
          if (y > maxY) maxY = y;
          rawPts.add([x, y]);
        }
        final closed = rawPts.length >= 4 &&
            rawPts.first[0] == rawPts.last[0] &&
            rawPts.first[1] == rawPts.last[1];
        final kind = switch (strokeKinds?[i]) {
          WriterStudioStrokeKind.native => 'native',
          WriterStudioStrokeKind.extra => 'extra',
          _ => 'centerline',
        };
        final ws = (useWidths &&
                kind == 'centerline' &&
                rawPts.length >= 2 &&
                i < strokeWidths.length)
            ? strokeWidths[i]
            : null;
        final rawWidths = (ws != null && ws.length == rawPts.length)
            ? [
                for (final w in ws)
                  w.isFinite ? _roundMm(w.clamp(0.05, 10.0)) : 0.05,
              ]
            : null;
        final rawPress = (rawWidths != null && wLo != null && wHi != null)
            ? [
                for (final w in rawWidths)
                  _roundPressure(
                    0.35 +
                        0.65 *
                            math.pow(
                              (wHi - wLo) < 1e-6
                                  ? 0.5
                                  : ((w - wLo) / (wHi - wLo)).clamp(0.0, 1.0),
                              0.85,
                            ),
                  ),
              ]
            : _arcLengthPressure(rawPts, closed: closed);
        final (pts, pressure, widthsMm) = maxSegmentMm == null
            ? (rawPts, rawPress, rawWidths)
            : _subdivideStroke(
                rawPts,
                rawPress,
                rawWidths,
                maxSegmentMm,
                remainingPts,
              );
        if (maxSegmentMm == null) {
          if (pts.length > remainingPts[0]) {
            throw StateError('笔路顶点数超过安全上限');
          }
          remainingPts[0] -= pts.length;
        }
        totalStrokesOut++;
        blockStrokes.add({
          'kind': kind,
          'color': defaultColor,
          'pen_index': 1,
          'pts': pts,
          'pressure': pressure,
          'widths_mm': ?widthsMm,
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
      'pens': totalStrokesOut == 0
          ? const <Map<String, dynamic>>[]
          : [
              {'index': 1, 'color': defaultColor, 'strokes': totalStrokesOut},
            ],
      'blocks': blocks,
    };
  }
}

double _quantileSorted(List<double> sorted, double q) {
  if (sorted.isEmpty) return 0.0;
  final pos = (sorted.length - 1) * q.clamp(0.0, 1.0);
  final lo = pos.floor();
  final hi = math.min(sorted.length - 1, lo + 1);
  final frac = pos - lo;
  return sorted[lo] + (sorted[hi] - sorted[lo]) * frac;
}

double _roundPressure(double v) => (v * 1000.0).roundToDouble() / 1000.0;

List<double> _arcLengthPressure(List<List<double>> pts, {required bool closed}) {
  final n = pts.length;
  if (n == 0) return const <double>[];
  if (closed) return List<double>.filled(n, 0.9);
  final cum = List<double>.filled(n, 0.0);
  for (var i = 1; i < n; i++) {
    final dx = pts[i][0] - pts[i - 1][0];
    final dy = pts[i][1] - pts[i - 1][1];
    cum[i] = cum[i - 1] + math.sqrt(dx * dx + dy * dy);
  }
  final total = cum[n - 1];
  if (n == 1 || !total.isFinite || total < 0.35) {
    return List<double>.filled(n, 0.86);
  }
  if (n == 2) {
    return total < 1.5 ? [0.9, 0.88] : [0.88, 0.82];
  }
  final entryMm = math.min(1.2, 0.28 * total);
  final exitMm = math.min(1.6, 0.34 * total);
  final pMid = total < 1.5 ? 0.88 + 0.07 * (total / 1.5) : 0.95;
  double smooth(double t) {
    final u = t.clamp(0.0, 1.0);
    return u * u * (3.0 - 2.0 * u);
  }

  return [
    for (final s in cum)
      _roundPressure(
        s < entryMm && entryMm > 1e-6
            ? 0.68 + (pMid - 0.68) * smooth(s / entryMm)
            : (total - s < exitMm && exitMm > 1e-6
                ? 0.58 + (pMid - 0.58) * smooth((total - s) / exitMm)
                : pMid),
      ),
  ];
}

(List<List<double>>, List<double>, List<double>?) _subdivideStroke(
  List<List<double>> rawPts,
  List<double> rawPress,
  List<double>? rawWidths,
  double step,
  List<int> remainingPts,
) {
  if (rawPts.length < 2) {
    if (rawPts.length > remainingPts[0]) {
      throw StateError('笔路顶点数超过安全上限');
    }
    remainingPts[0] -= rawPts.length;
    return (rawPts, rawPress, rawWidths);
  }
  if (remainingPts[0] < 1) {
    throw StateError('细分后笔路顶点数超过安全上限，请增大 maxSegmentMm');
  }
  final pts = <List<double>>[rawPts.first];
  final press = <double>[rawPress.first];
  final widths = rawWidths != null ? <double>[rawWidths.first] : null;
  remainingPts[0] -= 1;
  for (var i = 0; i < rawPts.length - 1; i++) {
    final a = rawPts[i];
    final b = rawPts[i + 1];
    final pa = rawPress[i];
    final pb = rawPress[i + 1];
    final dx = b[0] - a[0];
    final dy = b[1] - a[1];
    final dist = math.sqrt(dx * dx + dy * dy);
    if (!dist.isFinite) {
      throw StateError('笔路坐标包含非有限值，无法细分');
    }
    if (dist > step) {
      final nF = dist / step;
      if (!nF.isFinite || nF > remainingPts[0]) {
        throw StateError('细分后笔路顶点数超过安全上限，请增大 maxSegmentMm');
      }
      final n = nF.ceil();
      if (n > remainingPts[0]) {
        throw StateError('细分后笔路顶点数超过安全上限，请增大 maxSegmentMm');
      }
      for (var k = 1; k < n; k++) {
        final t = k / n;
        pts.add([_roundMm(a[0] + dx * t), _roundMm(a[1] + dy * t)]);
        press.add(_roundPressure(pa + (pb - pa) * t));
        if (widths != null && rawWidths != null) {
          final wa = rawWidths[i];
          final wb = rawWidths[i + 1];
          widths.add(_roundMm((wa + (wb - wa) * t).clamp(0.05, 10.0)));
        }
      }
      remainingPts[0] -= n - 1;
    }
    if (remainingPts[0] < 1) {
      throw StateError('细分后笔路顶点数超过安全上限，请增大 maxSegmentMm');
    }
    pts.add(b);
    press.add(pb);
    if (widths != null && rawWidths != null) {
      widths.add(rawWidths[i + 1]);
    }
    remainingPts[0] -= 1;
  }
  return (pts, press, widths);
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
