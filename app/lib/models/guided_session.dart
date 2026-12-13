import 'dart:convert';

import 'hand_samples.dart';

/// Each point holds x, y, elapsed milliseconds, and optionally pressure
/// normalized to 0..1000. End time also includes a stationary pen hold.
class WrittenStroke {
  WrittenStroke(this.points, this.end);
  final List<List<int>> points;
  int end;
  List<List<int>> get path => [
    for (final point in points) [point[0], point[1]],
  ];
  Map<String, dynamic> toJson() => {'points': points, 'end': end};
}

typedef WrittenForm = List<WrittenStroke>;

class GuidedSession {
  GuidedSession(this.forms);
  static const letters = '明月山河天地';
  static const repetitions = 4;
  static const count = 6 * repetitions;
  final List<WrittenForm> forms;
  List<WrittenStroke> get strokes => forms.expand((form) => form).toList();
  bool get hasPressure =>
      strokes.any((s) => s.points.any((p) => p.length == 4));
  int get writingMilliseconds =>
      strokes.fold(0, (sum, s) => sum + s.end - s.points.first[2]);
  List<WrittenForm> toJson() => forms;
  static HandForm path(WrittenForm form) => [
    for (final stroke in form) stroke.path,
  ];

  /// The portable pack only contains paths. On recapture remove the previous
  /// guided paths, preserving all extra letters and manually added variants.
  HandSamples? merge(HandSamples? pack, {GuidedSession? replacing}) {
    if (forms.length != count || (pack != null && pack.license != 'private')) {
      return null;
    }
    final data = pack == null
        ? <String, dynamic>{
            'version': 1,
            'name': 'Panache',
            'license': 'private',
            'glyphs': <String, dynamic>{},
          }
        : jsonDecode(pack.encoded) as Map<String, dynamic>;
    final glyphs = data['glyphs'] as Map;
    for (var i = 0; i < count; i++) {
      final variants =
          (glyphs[letters[i % letters.length]] ??= <dynamic>[]) as List;
      if (replacing != null) {
        final old = jsonEncode(path(replacing.forms[i]));
        final index = variants.indexWhere((form) => jsonEncode(form) == old);
        if (index < 0) return null;
        variants.removeAt(index);
      }
      variants.add(path(forms[i]));
    }
    return HandSamples.parse(jsonEncode(data));
  }

  /// This decoder is only used for local storage. Imported profiles never
  /// accept timing or pressure information.
  static GuidedSession? restore(Object? raw, HandSamples? pack) {
    if (raw is! List || raw.length != count || pack == null) return null;
    final forms = <WrittenForm>[];
    for (final form in raw) {
      if (form is! List || form.isEmpty || form.length > 40) return null;
      final strokes = <WrittenStroke>[];
      var count = 0;
      for (final stroke in form) {
        if (stroke is! Map ||
            stroke['points'] is! List ||
            stroke['end'] is! int) {
          return null;
        }
        final points = <List<int>>[];
        var last = 0;
        for (final p in stroke['points']) {
          if (++count > 512 ||
              p is! List ||
              p.length < 3 ||
              p.length > 4 ||
              p.any((v) => v is! int || v < 0) ||
              p[2] < last ||
              (p.length == 4 && p[3] > 1000)) {
            return null;
          }
          last = p[2];
          points.add(List<int>.from(p));
        }
        if (points.length < 2 || stroke['end'] < last) return null;
        strokes.add(WrittenStroke(points, stroke['end']));
      }
      forms.add(strokes);
    }
    final session = GuidedSession(forms);
    return session.merge(pack, replacing: session) == null ? null : session;
  }
}
