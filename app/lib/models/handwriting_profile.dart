import 'dart:convert';

import 'hand_samples.dart';
import 'guided_session.dart';
import 'settings.dart';

/// Portable style changes. Draft text, paper, uploads and private measurements
/// are deliberately outside the interchange format.
class HandwritingProfile {
  HandwritingProfile._(this.name, this.changes, this.samples, this.session);
  final GuidedSession? session;

  Map<String, dynamic> localRecord() => {
    'profile': toJson(),
    'session': ?session,
  };

  factory HandwritingProfile.restore(Object? entry) {
    if (entry is! Map || !entry.containsKey('profile')) {
      return HandwritingProfile.parse(jsonEncode(entry));
    }
    final p = HandwritingProfile.parse(jsonEncode(entry['profile']));
    return HandwritingProfile._(
      p.name,
      p.changes,
      p.samples,
      GuidedSession.restore(entry['session'], p.samples),
    );
  }
  final String name;
  final Map<String, dynamic> changes;
  final HandSamples? samples;
  String? get font => changes['font'];
  String? get ink => changes['ink'];
  static const maxBytes = 640 * 1024;
  static const limits = <String, num>{
    'font_size': 2048,
    'line_spacing': 10000,
    'word_spacing': 10000,
    'font_size_sigma': 100,
    'word_spacing_sigma': 100,
    'line_spacing_sigma': 100,
    'perturb_x_sigma': 100,
    'perturb_y_sigma': 100,
    'perturb_theta_sigma': 3.14,
    'ink_depth_sigma': 255,
    'ink_thickness': 2,
    'ink_opacity': 100,
    'ink_softness': 2,
  };
  static final fields = [
    ...parameters,
    ...inkParameters,
  ].where((p) => limits.containsKey(p.key)).toList();
  static bool validName(String s) =>
      s.trim().isNotEmpty &&
      s.runes.length <= 48 &&
      !RegExp(r'[\x00-\x1f\x7f-\x9f]').hasMatch(s);

  factory HandwritingProfile.fromSettings(String name, Settings s) {
    final rgb = (s.inkLook.color & 0xffffff).toRadixString(16).padLeft(6, '0');
    return HandwritingProfile.create(name, {
      'font': ?s.font,
      'ink': '#$rgb',
      'writing_rhythm': s.writingRhythm,
      'optical_spacing': s.opticalSpacing,
      'math_pen_dynamics': s.mathPenDynamics,
      for (final p in fields) p.key: num.parse(s.values[p.key]!),
      if (s.handSamples != null)
        'hand_samples': jsonDecode(s.handSamples!.encoded),
    });
  }

  factory HandwritingProfile.create(
    String name,
    Map<String, dynamic> changes, {
    GuidedSession? session,
  }) {
    if (!validName(name) || changes.isEmpty) throw const FormatException();
    HandSamples? samples;
    for (final MapEntry(:key, :value) in changes.entries) {
      if (key == 'hand_samples') {
        samples = HandSamples.parse(jsonEncode(value));
        if (samples == null) throw const FormatException();
      } else if (key == 'writing_rhythm' || key == 'optical_spacing') {
        if (value is! int || value < 0 || value > 100) {
          throw const FormatException();
        }
      } else if (key == 'math_pen_dynamics') {
        if (value is! bool) throw const FormatException();
      } else if (key == 'ink') {
        if (value is! String || !RegExp(r'^#[a-fA-F0-9]{6}$').hasMatch(value)) {
          throw const FormatException();
        }
      } else if (key == 'font') {
        if (value is! String ||
            !RegExp(
              r'^[^/\\:\x00-\x1f]+\.(?:ttf|otf)$',
              caseSensitive: false,
            ).hasMatch(value)) {
          throw const FormatException();
        }
      } else {
        final max = limits[key];
        if (max == null || value is! num || !value.isFinite || value > max) {
          throw const FormatException();
        }
        final p = fields.firstWhere((p) => p.key == key);
        if (value < p.minimum ||
            (p.fractionalInk && !p.accepts('$value')) ||
            (key == 'ink_opacity' && value != value.round())) {
          throw const FormatException();
        }
      }
    }
    return HandwritingProfile._(
      name.trim(),
      Map.unmodifiable(changes),
      samples,
      session,
    );
  }

  factory HandwritingProfile.parse(String source) {
    if (utf8.encode(source).length > maxBytes) throw const FormatException();
    final obj = jsonDecode(source);
    if (obj is! Map ||
        obj.length != 3 ||
        obj['version'] is! int ||
        obj['version'] != 1 ||
        obj['name'] is! String ||
        obj['changes'] is! Map<String, dynamic>) {
      throw const FormatException();
    }
    return HandwritingProfile.create(obj['name'], obj['changes']);
  }
  Map<String, dynamic> toJson() => {
    'version': 1,
    'name': name,
    'changes': changes,
  };

  void apply(Settings s) {
    s.handSamples = samples;
    if (changes['writing_rhythm'] case final int v) s.writingRhythm = v;
    if (changes['optical_spacing'] case final int v) s.opticalSpacing = v;
    if (changes['math_pen_dynamics'] case final bool v) s.mathPenDynamics = v;
    if (font != null) s.font = font;
    if (ink case final color?) {
      final rgb = [
        for (final i in [1, 3, 5])
          int.parse(color.substring(i, i + 2), radix: 16),
      ];
      s.fill = '(${rgb.join(', ')}, 255)';
    }
    for (final p in fields) {
      if (changes[p.key] case final num v) {
        s.values[p.key] = p.integer ? '${v.round()}' : '$v';
      }
    }
  }
}
