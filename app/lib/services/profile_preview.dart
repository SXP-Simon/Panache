import 'dart:async';
import 'dart:typed_data';

import '../models/handwriting_profile.dart';
import '../models/settings.dart';
import 'engine_gateway.dart';

/// Isolated from the draft, using the engine's actual glyph and sample renderer.
/// No background, camera metadata, draft text or font files leave the device.
Future<Uint8List?> renderProfilePreview(
  EngineGateway engine,
  HandwritingProfile profile,
  Settings draft,
  String text,
  bool Function() current,
) async {
  final settings = Settings()
    ..font = draft.font
    ..fill = draft.fill
    ..writingRhythm = draft.writingRhythm
    ..opticalSpacing = draft.opticalSpacing
    ..mathPenDynamics = draft.mathPenDynamics;
  for (final p in HandwritingProfile.fields) {
    settings.values[p.key] = draft.values[p.key]!;
  }
  profile.apply(settings);
  final size = int.parse(settings.values['font_size']!).clamp(16, 180);
  final line = int.parse(settings.values['line_spacing']!)
      .clamp(size, 3 * size);
  settings.values.addAll({
    'font_size': '$size',
    'line_spacing': '$line',
    'width': '${size * 15}',
    'height': '${line * 2 + size}',
    'left_margin': '${size ~/ 2}',
    'right_margin': '${size ~/ 2}',
    'top_margin': '${size ~/ 2}',
    'bottom_margin': '${size ~/ 2}',
  });
  final fields = settings.form(
    text,
    preview: true,
    pdf: false,
    supportsPngBlur: false,
  )..addAll({'ink_layers': 'false', 'seed': '0'});
  final id = await engine.submit(GenerationRequest(fields, {}));
  bool done = false;
  try {
    for (var i = 0; i < 60 && current(); i++) {
      final task = await engine.status(id);
      if (task.phase.terminal) {
        done = true;
        if (!current()) return null;
        if (task.phase != TaskPhase.completed) {
          throw StateError(task.phase.name);
        }
        return (await engine.preview(id)).first;
      }
      await Future<void>.delayed(const Duration(milliseconds: 180));
    }
    if (current()) throw TimeoutException('Preview');
    return null;
  } finally {
    if (!done && engine.supportsCancel) await engine.cancel(id);
  }
}
