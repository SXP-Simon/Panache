import 'dart:convert';

typedef HandForm = List<List<List<int>>>;

/// Validated snapshot. Keep only the compact wire representation in settings.
class HandSamples {
  HandSamples._(
    this.encoded,
    this.characters,
    this.forms,
    this.name,
    this.license,
  );
  final String encoded, name, license;
  final int characters, forms;
  static const maxBytes = 512 * 1024;

  static bool isHan(String s) =>
      s.runes.length == 1 &&
      switch (s.runes.first) {
        >= 0x3400 && <= 0x4dbf ||
        >= 0x4e00 && <= 0x9fff ||
        >= 0x20000 && <= 0x323af => true,
        _ => false,
      };

  static HandSamples? parse(Object? source) {
    if (source is! String || utf8.encode(source).length > maxBytes) return null;
    try {
      final obj = jsonDecode(source);
      if (obj is! Map ||
          obj.length != 4 ||
          obj['version'] is! int ||
          obj['version'] != 1) {
        return null;
      }
      for (final key in ['name', 'license']) {
        final s = obj[key];
        if (s is! String ||
            s.trim().isEmpty ||
            s.runes.length > 96 ||
            RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(s)) {
          return null;
        }
      }
      final glyphs = obj['glyphs'];
      if (glyphs is! Map || glyphs.isEmpty || glyphs.length > 300) return null;
      var count = 0, total = 0;
      for (final entry in glyphs.entries) {
        final variants = entry.value;
        if (!isHan(entry.key) ||
            variants is! List ||
            variants.isEmpty ||
            variants.length > 8) {
          return null;
        }
        count += variants.length;
        for (final form in variants) {
          if (form is! List || form.isEmpty || form.length > 40) return null;
          var points = 0, distance = 0;
          for (final stroke in form) {
            if (stroke is! List || stroke.length < 2) return null;
            points += stroke.length;
            total += stroke.length;
            if (points > 512 || total > 32768) return null;
            List? last;
            for (final p in stroke) {
              if (p is! List ||
                  p.length != 2 ||
                  p.any((v) => v is! int || v < 0 || v > 1000)) {
                return null;
              }
              if (last != null) {
                for (var j = 0; j < 2; j++) {
                  distance += ((p[j] as int) - (last[j] as int)).abs();
                }
              }
              last = p;
            }
          }
          if (distance < 60 || distance > 40000) return null;
        }
      }
      return HandSamples._(
        jsonEncode(obj),
        glyphs.length,
        count,
        obj['name'],
        obj['license'],
      );
    } on FormatException {
      return null;
    }
  }

  static HandSamples? add(HandSamples? current, String c, HandForm form) {
    if (!isHan(c) || (current != null && current.license != 'private')) {
      return null;
    }
    final obj = current == null
        ? <String, dynamic>{
            'version': 1,
            'name': 'Panache',
            'license': 'private',
            'glyphs': <String, dynamic>{},
          }
        : jsonDecode(current.encoded) as Map<String, dynamic>;
    final glyphs = obj['glyphs'] as Map;
    (glyphs[c] ??= <dynamic>[]).add(form);
    return parse(jsonEncode(obj));
  }
}
