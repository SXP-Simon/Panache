import 'dart:convert';
import 'dart:typed_data';

import 'fine_transform.dart';

typedef FineRange = ({int start, int end});

class FineGlyph {
  const FineGlyph(
    this.id,
    this.x,
    this.y,
    this.width,
    this.height,
    this.ax,
    this.ay,
    this.baseline,
    this.source, [
    this.illustrationId,
  ]);

  final int id, x, y, width, height, ax, ay, baseline;
  final FineRange? source;
  final int? illustrationId;

  factory FineGlyph.fromJson(
    Object? data,
    Object? source, [
    Map<int, int> parents = const {},
  ]) {
    if (data is! List || data.length != 8 || data.any((v) => v is! int)) {
      throw const FormatException('Invalid fine edit glyph');
    }
    final v = data.cast<int>();
    if (v[0] < 0 || v[3] <= 0 || v[4] <= 0 || v[5] < 0 || v[6] < 0) {
      throw const FormatException('Invalid fine edit bounds');
    }
    final range =
        source is List &&
            source.length == 2 &&
            source[0] is int &&
            source[1] is int
        ? (start: source[0] as int, end: source[1] as int)
        : null;
    return FineGlyph(
      v[0],
      v[1],
      v[2],
      v[3],
      v[4],
      v[5],
      v[6],
      v[7],
      range,
      parents[v[0]],
    );
  }
}

class FinePage {
  const FinePage(this.key, this.atlas, this.glyphs, {this.rollbackKey});
  final String key;
  final String? rollbackKey;
  final Uint8List atlas;
  final List<FineGlyph> glyphs;

  factory FinePage.fromJson(Map<String, dynamic> json) {
    final items = json['glyphs'] as List;
    final ranges = json['source_ranges'] as List?;
    final key = json['key'] as String;
    if (!_validKey(key) || (ranges != null && ranges.length != items.length)) {
      throw const FormatException('Invalid fine edit page');
    }
    final parents = <int, int>{};
    final groups = json['illustrations'] as Map<String, dynamic>?;
    for (final entry
        in groups?.entries ?? const <MapEntry<String, dynamic>>[]) {
      final id = int.parse(entry.key);
      for (final part in (entry.value as List).cast<int>()) {
        parents[part] = id;
      }
    }
    final glyphs = [
      for (var i = 0; i < items.length; i++)
        FineGlyph.fromJson(items[i], ranges?[i], parents),
    ];
    if (glyphs.map((item) => item.id).toSet().length != glyphs.length) {
      throw const FormatException('Duplicate glyph IDs');
    }
    return FinePage(
      key,
      base64Decode(json['atlas'] as String),
      List.unmodifiable(glyphs),
      rollbackKey: _readRollbackKey(json['rollback_key'], key),
    );
  }
}

typedef FineOpacityRamp = ({int start, int from, int end, int to});

typedef FineAdjustment = ({
  int id,
  int dx,
  int dy,
  int scale,
  int angle,
  int opacity,
  FineOpacityRamp? opacityRamp,
  int? color,
  int thickness,
  int softness,
  FineWarp? warp,
});

FineAdjustment defaultFineAdjustment(int id) => (
  id: id,
  dx: 0,
  dy: 0,
  scale: 100,
  angle: 0,
  opacity: 100,
  opacityRamp: null,
  color: null,
  thickness: 0,
  softness: 0,
  warp: null,
);

bool _validKey(String key) => RegExp(r'^[0-9a-f]{64}$').hasMatch(key);

String? _readRollbackKey(Object? value, String key) =>
    value is String && value != key && _validKey(value) ? value : null;

class FineEdits {
  FineEdits(this.key, Map<int, FineAdjustment> glyphs, {this.rollbackKey})
    : glyphs = Map.unmodifiable(glyphs);
  static const maxGlyphs = 10000;
  final String key;
  final Map<int, FineAdjustment> glyphs;
  final String? rollbackKey;

  factory FineEdits.fromJson(Map<String, dynamic> json) {
    final key = json['key'] as String;
    final data = json['glyphs'] as List;
    if (!_validKey(key) || data.length > maxGlyphs) {
      throw const FormatException('Invalid fine edits');
    }
    final result = <int, FineAdjustment>{};
    for (final row in data) {
      final edit = _readAdjustment(row as Map<String, dynamic>);
      result[edit.id] = edit;
    }
    return FineEdits(key, result);
  }

  Map<String, Object> toJson() => {
    'key': key,
    'glyphs': [
      for (final edit in glyphs.values)
        {
          'id': edit.id,
          'dx': edit.dx,
          'dy': edit.dy,
          'scale': edit.scale,
          'angle': edit.angle,
          'opacity': edit.opacity,
          if (edit.opacityRamp case final r?)
            'opacity_ramp': [
              [r.start, r.from],
              [r.end, r.to],
            ],
          if (edit.thickness != 0) 'thickness': edit.thickness,
          if (edit.softness != 0) 'softness': edit.softness,
          if (edit.warp case final warp?) 'warp': coefficients(warp),
          'color': edit.color == null
              ? null
              : [
                  edit.color! >> 16 & 255,
                  edit.color! >> 8 & 255,
                  edit.color! & 255,
                ],
        },
    ],
  };
}

FineAdjustment _readAdjustment(Map<String, dynamic> value) {
  final color = _readColor(value['color'] as List?);
  final warp = _readWarp(value['warp']);
  final edit = (
    id: value['id'] as int,
    dx: value['dx'] as int,
    dy: value['dy'] as int,
    scale: value['scale'] as int,
    angle: value['angle'] as int,
    opacity: value['opacity'] as int,
    opacityRamp: _readRamp(value['opacity_ramp']),
    thickness: value['thickness'] as int? ?? 0,
    softness: value['softness'] as int? ?? 0,
    warp: warp,
    color: color,
  );
  if (edit.id < 0 ||
      edit.dx.abs() > 65535 ||
      edit.dy.abs() > 65535 ||
      edit.scale < 50 ||
      edit.scale > 200 ||
      edit.angle.abs() > 45 ||
      edit.opacity < 0 ||
      edit.opacity > 100 ||
      edit.thickness.abs() > 20 ||
      edit.softness.abs() > 20) {
    throw const FormatException('Invalid fine adjustment');
  }
  return edit;
}

FineOpacityRamp? _readRamp(Object? value) {
  if (value == null) return null;
  if (value case [[int start, int from], [int end, int to]]
      when start >= 0 &&
          start < end &&
          end <= 100 &&
          from >= 0 &&
          from <= 100 &&
          to >= 0 &&
          to <= 100) {
    return (start: start, from: from, end: end, to: to);
  }
  throw const FormatException('Invalid fine edit opacity ramp');
}

int? _readColor(List? rgb) {
  if (rgb == null) return null;
  if (rgb.length != 3 || rgb.any((c) => c is! int || c < 0 || c > 255)) {
    throw const FormatException('Invalid fine edit color');
  }
  return 0xff000000 +
      (rgb[0] as int) * 65536 +
      (rgb[1] as int) * 256 +
      (rgb[2] as int);
}

FineWarp? _readWarp(Object? value) {
  if (value == null) return null;
  if (value is! List ||
      value.length != 8 ||
      value.any((v) => v is! num || !v.isFinite || v.abs() > 65535)) {
    throw const FormatException('Invalid fine edit transform');
  }
  return readWarp(value.map((v) => (v as num).toDouble()).toList());
}
